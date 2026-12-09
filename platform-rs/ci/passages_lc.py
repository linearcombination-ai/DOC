"""L-C comparison for Passages: the same requests answered by the Rust stack and by DOC's own FastAPI + Celery stack, side by side.

    python ci/passages_lc.py --rs-api http://localhost:5005 --rs-files http://localhost:8089 \
                             --py-api http://localhost:15005 --py-files http://localhost:18089 --out OUT_DIR

Posts the 18 requests of `fixtures/stet-passages/passages_oracle.json.gz` (`requests[i]["request"]`) to `POST /passages/document_docx` on both stacks,
polls `GET /passages/task_status/{id}`, fetches the finished document from each file server, and compares:

* the status code and the shape of the POST answer (`{"task_id": ...}`), and the final state of the task (SUCCESS, or FAILURE for the three requests the oracle
  recorded as errors: DOC's Python fails them and so must the Rust job; a failed task answers the same state on both sides);
* the document, part by part, with `ci/passages_docx_compare.py` (the look differences are its explicit allow-list; the footer's clock, which is the time of
  each run, is rewritten to one fixed value in both copies first);
* the read routes: `GET /passages/stet_verse_list/{lang}` and the five survey routes of the Reviewer's Guide, JSON equal for the languages given;
* the 422 envelope of a malformed request (the status and the `status_code` field; the message wording is not compared).

Two ways to run it. The default compares **Python's text**: the Rust stack is started with `DOC_PASSAGES_MODE=as_built` (and the bridge flag off), because the product's default is
the corrected text set (the captain's call: no source text dropped, reordered, glued together or inserted) and every difference not in the lists above must fail. With
`--product-default` the Rust stack runs with the product's default and the differences of the corrected flags are **named allowances** (`ci/text_allowances.py`, each with its
reason and its count of cells; the verse list's numeric order is `verse-list-numeric-order`, counted in lists): anything else still fails.

Writes `OUT_DIR/rs/<name>.docx`, `OUT_DIR/py/<name>.docx` and `OUT_DIR/lc.json` (every request: both statuses, states, and the verdict). Exit 1 on any
difference that is not allowed. CI only (Python is the reference here); standard library only.
"""

from __future__ import annotations

import argparse
import gzip
import io
import json
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
FIXTURE = HERE.parent / "fixtures" / "stet-passages" / "passages_oracle.json.gz"
CLOCK = re.compile(rb"\d{4}-\d\d-\d\d \d\d:\d\d:\d\d")
FIXED_CLOCK = b"2000-01-01 00:00:00"

JsonValue = None | bool | int | float | str | list["JsonValue"] | dict[str, "JsonValue"]

# What is expected to differ, with the reason; anything else that differs fails the run.
EXPECTED_DIFFERENT = {
    "f8_unequal": (
        "SUCCESS",
        "FAILURE",
        "one reference for language 1 against two for language 0: Python asserts equal lengths and fails (as built); the Rust job pairs the passages by the identity "
        "of the reference (register P1, the captain's decision for both modes) and makes the document",
    ),
}

# The documents that are expected to differ from Python's: name -> (the reason, the pattern every printed difference must match, None for any).
EXPECTED_DOC_DIFFERENT: dict[str, tuple[str, str | None]] = {
    "f8_unsorted_equal": (
        "the two languages' passages are listed in different orders; Python pairs them by position (as built), the Rust job by the identity of the reference (register P1)",
        None,
    ),
    "f8_rtl": (
        "the request has a right-to-left language: the Rust document writes the right-to-left markup (`w:bidiVisual` on the table when the first column reads right to left, `w:bidi` on the paragraphs of a "
        "right-to-left column, B3); Python's has none. Only that markup may differ (every other property of the document is compared as for the others)",
        r"<bidi(Visual)?/>",
    ),
    "f7_nt_survey": (
        "the verse text is cut into paragraphs elsewhere than html4docx does it in some cells (the verse-corpus job measures it: the text is equal, 8 of 175 cells cut elsewhere), "
        "and a row's keep-together flag follows its paragraphs; only a keepLines against keepNext difference is accepted here (and, by passages_docx_compare.py's "
        "`keep-together-page`, the planner's own two properties, which it estimates on the real A4 columns: stage 5)",
        r"<keep(Lines|Next)> against <keep(Lines|Next)>$",
    ),
}

SURVEY_ROUTES = (
    "/nt_survey_rg_passages/{lang}",
    "/ot_survey_rg1_passages/{lang}",
    "/ot_survey_rg2_passages/{lang}",
    "/ot_survey_rg3_passages/{lang}",
    "/ot_survey_rg4_passages/{lang}",
    "/passages/stet_verse_list/{lang}",
    "/book_codes_for_lang_from_usfm_only/{lang}",
)


def call(method: str, url: str, body: bytes | None = None) -> tuple[int, bytes]:
    req = urllib.request.Request(url, data=body, method=method, headers={"content-type": "application/json"} if body is not None else {})
    try:
        with urllib.request.urlopen(req, timeout=120) as r:
            return r.status, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()


def parse(raw: bytes) -> JsonValue:
    try:
        value: JsonValue = json.loads(raw)
        return value
    except ValueError:
        return raw.decode("utf-8", "replace")


def poll(api: str, task_id: str, timeout: float, route: str = "/passages/task_status") -> tuple[str, str | None]:
    """The final state of the task and, on SUCCESS, the result string.

    DOC's own `task_status` route (backend/passages/entrypoints/routes.py, and the same in backend/stet/entrypoints/routes.py) reads the task's state from the result backend
    twice: `if res.state == SUCCESS: return {state, result}`, `else: return {"state": res.state}`. A task that finishes between the two reads (the first read says PENDING, the
    second SUCCESS) is answered `{"state": "SUCCESS"}` with no `result`. The second pass of a run asks for documents that DOC already made (a cache hit takes about a
    millisecond), so the first poll, sent about two milliseconds after the POST, can fall in that window; the old code took the missing result for the text `null` and asked the
    file server for `passages_null.docx` (404), which showed up as "no Python document". A SUCCESS that carries no result is not a terminal answer: ask again, with the same bound
    as everything else. Nothing that is compared changes.
    """
    end = time.time() + timeout
    without_result = 0
    while time.time() < end:
        status, raw = call("GET", f"{api}{route}/{task_id}")
        body = parse(raw)
        if status == 200 and isinstance(body, dict):
            state = body.get("state")
            if state == "SUCCESS":
                result = body.get("result")
                if result is None:
                    without_result += 1
                    print(f"  poll {task_id}: SUCCESS without a result (answered while the task was finishing, the route reads the state twice); asking again ({without_result})", flush=True)
                    time.sleep(0.25)
                    continue
                return "SUCCESS", result if isinstance(result, str) else json.dumps(result)
            if state in ("FAILURE", "REVOKED"):
                return str(state), None
        time.sleep(1.0)
    return ("SUCCESS-WITHOUT-RESULT" if without_result else "TIMEOUT"), None


def fix_clock(docx: bytes) -> bytes:
    """The footer holds the time of the run; both copies get the same one so the comparison sees the rest."""
    out = io.BytesIO()
    with zipfile.ZipFile(io.BytesIO(docx)) as zin, zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            if item.filename.startswith("word/footer"):
                data = CLOCK.sub(FIXED_CLOCK, data)
            zout.writestr(item, data)
    return out.getvalue()


def run_request(name: str, body: bytes, side: dict[str, str], out: Path, timeout: float) -> dict[str, JsonValue]:
    status, raw = call("POST", f"{side['api']}/passages/document_docx", body)
    rec: dict[str, JsonValue] = {"post_status": status}
    parsed = parse(raw)
    if status != 200 or not isinstance(parsed, dict) or not isinstance(parsed.get("task_id"), str):
        rec["post_body"] = parsed
        return rec
    keys: list[JsonValue] = [k for k in sorted(parsed.keys())]
    rec["post_keys"] = keys
    state, result = poll(side["api"], str(parsed["task_id"]), timeout)
    rec["state"] = state
    if state == "SUCCESS" and result:
        fname = result.rsplit("/", 1)[-1]
        if "." not in fname:
            fname = f"passages_{fname}.docx"  # the task's result is the document request key; the file is passages_<key>.docx
        fstatus, content = call("GET", f"{side['files']}/{fname}")
        for _ in range(4):  # a finished document that the file server does not (yet) serve is asked for again: the second pass of a run saw Python's server answer 404 once
            if fstatus == 200:
                break
            time.sleep(3.0)
            fstatus, content = call("GET", f"{side['files']}/{fname}")
        rec["file_status"] = fstatus
        if fstatus == 200:
            out.mkdir(parents=True, exist_ok=True)
            (out / f"{name}.docx").write_bytes(fix_clock(content))
        if side.get("findings"):
            # the Rust job's findings file, kept beside the documents; the codes are counted so a run says what the product noted (a middle chapter, a bridge, a missing chapter ...)
            key = fname.removesuffix(".docx")
            gstatus, found = call("GET", f"{side['files']}/{key}.findings.json")
            if gstatus == 200:
                out.mkdir(parents=True, exist_ok=True)
                (out / f"{name}.findings.json").write_bytes(found)
                doc = parse(found)
                items = doc.get("findings", doc) if isinstance(doc, dict) else doc
                if isinstance(items, list):
                    codes: dict[str, int] = {}
                    for it in items:
                        code = str(it.get("code", "?")) if isinstance(it, dict) else "?"
                        codes[code] = codes.get(code, 0) + 1
                    print(f"  {name}: Rust findings by code {dict(sorted(codes.items()))}")
    return rec


def names_only(rust: JsonValue, python: JsonValue) -> bool:
    """True when two answers differ only in the book names: the same items in the same order, every item equal once its book name is set aside
    (a reference's `book_name`, or the second element of a `[book_code, book_name]` pair)."""
    if not (isinstance(rust, list) and isinstance(python, list)) or len(rust) != len(python):
        return False
    for r, p in zip(rust, python):
        if isinstance(r, dict) and isinstance(p, dict):
            if {k: v for k, v in r.items() if k != "book_name"} != {k: v for k, v in p.items() if k != "book_name"}:
                return False
        elif isinstance(r, list) and isinstance(p, list):
            if r[:1] != p[:1] or len(r) != len(p):
                return False
        elif r != p:
            return False
    return True


def unexpected_differences(compare_output: str) -> list[str]:
    """The compare's lines for the documents that are expected to differ: every printed difference must match the document's pattern."""
    out: list[str] = []
    current: str | None = None
    for line in compare_output.splitlines():
        if line and not line.startswith(" "):
            current = line.split(":")[0] if "DIFFERS" in line or "differs" in line else None
            continue
        pattern = EXPECTED_DOC_DIFFERENT[current][1] if current in EXPECTED_DOC_DIFFERENT else None
        if current is not None and pattern is not None and not re.search(pattern, line.strip()):
            out.append(f"{current}: a difference that is not the expected kind: {line.strip()}")
    return out


VERSE_LIST_ROUTE = "/passages/stet_verse_list/"
VERSE_LIST_ORDER = (
    "verse-list-numeric-order",
    "the verse list of the Reviewer's Guide is sorted by verse number (flag numeric_verse_sort: 2 before 19); Python sorts the verse numbers as strings (19 before 2). The same references "
    "in another order; only in a run with `--product-default`, and only if the Rust list is in numeric order within each chapter",
)


def numerically_ordered(items: list[JsonValue]) -> bool:
    """Whether, within one book and chapter, the verse numbers of the references never go down."""
    last: dict[tuple[str, int], int] = {}
    for it in items:
        if not isinstance(it, dict):
            return False
        book, chapter, verse = it.get("book_code"), it.get("start_chapter"), it.get("start_chapter_verse_ref")
        if not (isinstance(book, str) and isinstance(chapter, int) and isinstance(verse, str)):
            return False
        try:
            n = int(verse)
        except ValueError:
            continue
        if last.get((book, chapter), n) > n:
            return False
        last[(book, chapter)] = n
    return True


def same_items_in_numeric_order(rust: JsonValue, python: JsonValue) -> bool:
    """The `verse-list-numeric-order` allowance: the same references (as a multiset) in another order, the Rust list in numeric order."""
    if not (isinstance(rust, list) and isinstance(python, list)) or len(rust) != len(python):
        return False

    def multiset(items: list[JsonValue]) -> list[str]:
        # (the book name is set aside, as for every read route of a run with the names rule `written`: it is its own accepted difference)
        return sorted(json.dumps({k: v for k, v in x.items() if k != "book_name"} if isinstance(x, dict) else x, sort_keys=True) for x in items)

    return multiset(rust) == multiset(python) and numerically_ordered(rust)


def describe_difference(rust: JsonValue, python: JsonValue, limit: int = 6) -> list[str]:
    """What differs between two answers, item by item for lists (the first few), so a failed run says what to fix."""
    if not (isinstance(rust, list) and isinstance(python, list)):
        return [f"Rust: {json.dumps(rust)[:300]}", f"Python: {json.dumps(python)[:300]}"]
    out = [f"{len(rust)} items from Rust, {len(python)} from Python"]
    shown = 0
    for i in range(max(len(rust), len(python))):
        r = rust[i] if i < len(rust) else "(none)"
        p = python[i] if i < len(python) else "(none)"
        if r != p:
            out.append(f"[{i}] Rust:   {json.dumps(r, ensure_ascii=False)[:300]}")
            out.append(f"[{i}] Python: {json.dumps(p, ensure_ascii=False)[:300]}")
            shown += 1
            if shown >= limit:
                break
    if shown == 0:
        out.append("same items, same order: the difference is in white space or key order of the text only")
    return out


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--rs-api", required=True)
    ap.add_argument("--rs-files", required=True)
    ap.add_argument("--py-api", required=True)
    ap.add_argument("--py-files", required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--timeout", type=float, default=300.0)
    ap.add_argument("--langs", default="en,es-419", help="languages for the read routes")
    ap.add_argument(
        "--names",
        choices=("written", "doc"),
        default="written",
        help="the Rust stack's DOC_BOOK_NAME_RULE: `written` (the default of the platform: names as the translators wrote them) may differ from Python's only in book names, "
        "which are counted and reported; `doc` (DOC's normalisation) must be identical",
    )
    ap.add_argument("--reads-only", action="store_true", help="only the read routes (the second pass, with the names rule `doc`)")
    ap.add_argument(
        "--product-default",
        action="store_true",
        help="the Rust stack runs with the product's default (the corrected text flags): the named text allowances apply (`ci/text_allowances.py`, `verse-list-numeric-order`), each counted; "
        "without it the Rust stack must be pinned to `DOC_PASSAGES_MODE=as_built` and the text must be Python's",
    )
    a = ap.parse_args(argv)

    oracle = json.loads(gzip.open(FIXTURE, "rt", encoding="utf-8").read())
    rs = {"api": a.rs_api.rstrip("/"), "files": a.rs_files.rstrip("/")}
    py = {"api": a.py_api.rstrip("/"), "files": a.py_files.rstrip("/")}
    problems: list[str] = []
    report: dict[str, JsonValue] = {}

    for item in [] if a.reads_only else oracle["requests"]:
        name = item["name"]
        # `email_address` is required (null for no mail) in DOC's model, and the oracle's requests, recorded from the core, do not carry it
        body = json.dumps({"email_address": None, **item["request"]}).encode()
        r = run_request(name, body, {**rs, "findings": "1"} if a.product_default else rs, a.out / "rs", a.timeout)
        p = run_request(name, body, py, a.out / "py", a.timeout)
        verdict = "same"
        expected = EXPECTED_DIFFERENT.get(name)
        if expected is not None:
            if (r.get("state"), p.get("state")) == expected[:2] and r.get("post_status") == p.get("post_status"):
                verdict = f"expected difference: {expected[2]}"
            else:
                verdict = "DIFFERENT"
                problems.append(f"{name}: expected Rust {expected[0]} and Python {expected[1]}, got Rust {r.get('state')}, Python {p.get('state')}")
        elif r.get("post_status") != p.get("post_status") or r.get("post_keys") != p.get("post_keys") or r.get("state") != p.get("state"):
            verdict = "DIFFERENT"
            problems.append(f"{name}: Rust {r.get('post_status')}/{r.get('state')}, Python {p.get('post_status')}/{p.get('state')}")
        elif "error" in item and r.get("state") == "SUCCESS":
            verdict = "DIFFERENT"
            problems.append(f"{name}: the oracle recorded an error ({item['error']}) but both stacks made a document")
        report[name] = {"rust": r, "python": p, "verdict": verdict}
        print(f"{name}: POST {r.get('post_status')}/{p.get('post_status')}, state Rust {r.get('state')}, Python {p.get('state')}: {verdict}")

    if not a.reads_only:
        for name in EXPECTED_DIFFERENT:  # the Rust document Python has no counterpart for is kept aside, not compared
            only_rust = a.out / "rs" / f"{name}.docx"
            if only_rust.exists() and not (a.out / "py" / f"{name}.docx").exists():
                (a.out / "rs-only").mkdir(parents=True, exist_ok=True)
                only_rust.rename(a.out / "rs-only" / only_rust.name)
        compare = subprocess.run(
            [sys.executable, str(HERE / "passages_docx_compare.py"), str(a.out / "rs"), str(a.out / "py"), "--expect-identical", str(15 - len(EXPECTED_DOC_DIFFERENT)), "--allow", ",".join(EXPECTED_DOC_DIFFERENT)]
            + (["--text-allowances"] if a.product_default else []),
            capture_output=True,
            text=True,
        )
        print(compare.stdout)
        if compare.returncode != 0:
            problems.append("the documents differ (passages_docx_compare.py, above)")
        problems.extend(unexpected_differences(compare.stdout))

    reads: dict[str, JsonValue] = {}
    order_lists = 0
    for lang in [x for x in a.langs.split(",") if x]:
        for route in SURVEY_ROUTES:
            path = route.format(lang=lang)
            rstat, rraw = call("GET", rs["api"] + path)
            pstat, praw = call("GET", py["api"] + path)
            rbody, pbody = parse(rraw), parse(praw)
            same = rstat == pstat and rbody == pbody
            ordered = not same and rstat == pstat and a.product_default and path.startswith(VERSE_LIST_ROUTE) and same_items_in_numeric_order(rbody, pbody)
            if ordered:
                order_lists += 1
                reads[path] = {"rust": rstat, "python": pstat, "same": False, "allowance": VERSE_LIST_ORDER[0]}
                print(f"GET {path}: Rust {rstat}, Python {pstat}: the same {len(rbody) if isinstance(rbody, list) else 0} references in numeric order, as allowed ({VERSE_LIST_ORDER[0]})")
                continue
            names = not same and rstat == pstat and a.names == "written" and names_only(rbody, pbody)
            reads[path] = {"rust": rstat, "python": pstat, "same": same, "names_only": names}
            verdict = "same" if same else ("differs in book names only (DOC_BOOK_NAME_RULE=written: names kept as written)" if names else "DIFFERENT")
            print(f"GET {path}: Rust {rstat}, Python {pstat}: {verdict}")
            if not same:
                for line in describe_difference(rbody, pbody, 3 if names else 6):
                    print("    " + line)
                if not names:
                    problems.append(f"GET {path} differs (Rust {rstat}, Python {pstat})")
    report["reads"] = reads
    if a.product_default:
        print(f"allowance {VERSE_LIST_ORDER[0]} ({order_lists} lists): {VERSE_LIST_ORDER[1]}")

    if a.reads_only:
        print(f"read routes with DOC_BOOK_NAME_RULE={a.names}: {len(problems)} problems")
        (a.out / "lc-reads.json").parent.mkdir(parents=True, exist_ok=True)
        (a.out / "lc-reads.json").write_text(json.dumps(report, indent=2, sort_keys=True))
        for pr in problems:
            print(f"  - {pr}")
        return 1 if problems else 0
    bad = json.dumps({"lang0_code": "en"}).encode()
    rstat, rraw = call("POST", f"{rs['api']}/passages/document_docx", bad)
    pstat, praw = call("POST", f"{py['api']}/passages/document_docx", bad)
    rbody, pbody = parse(rraw), parse(praw)
    rcode = rbody.get("status_code") if isinstance(rbody, dict) else None
    pcode = pbody.get("status_code") if isinstance(pbody, dict) else None
    print(f"malformed request: Rust {rstat}/{rcode}, Python {pstat}/{pcode}")
    if (rstat, rcode) != (pstat, pcode):
        problems.append(f"malformed request: Rust {rstat}/{rcode}, Python {pstat}/{pcode}")

    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / "lc.json").write_text(json.dumps(report, indent=2, sort_keys=True))
    print(f"{len(oracle['requests'])} requests, {len(problems)} problems")
    for pr in problems:
        print(f"  - {pr}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
