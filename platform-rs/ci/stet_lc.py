"""L-C comparison for STET: the same requests answered by the Rust stack and by DOC's own FastAPI + Celery stack, side by side.

    python ci/stet_lc.py --phase real    --rs-api ... --rs-files ... --py-api ... --py-files ... --out OUT_DIR
    python ci/stet_lc.py --phase crafted ...        (both stacks started with the crafted source files in their STET directory)

`real`: the 7 pairs of the real bundled source files of `fixtures/stet-passages/stet_oracle.json.gz` (`docs[name]["request"]`, not crafted) and the read routes
(`GET /stet/source_languages` with and without `x-is-production: true`, `GET /stet/target_languages/{lang}`: JSON equal, the languages of the live catalogue on both
sides) and the 422 of a malformed request. `crafted`: the 4 crafted sources' requests.

Each request is posted to `POST /stet/documents_docx` on both stacks (no address: nothing is mailed), `GET /stet/task_status/{id}` is polled, the finished document is
fetched from each file server (`<result>.docx`) and compared in content with `ci/stet_docx_compare.py` (the look differences are its explicit allow-list; the footer's
clock is rewritten to one fixed value in both copies). Exit 1 on any difference that is not allowed. CI only (Python is the reference here); standard library only.

Two ways to run it. The default compares **Python's text**: the Rust stack is started with `DOC_STET_MODE=as_built`, because the product's default is the corrected text set (the
captain's call: no source text dropped, glued together or inserted). With `--product-default` the Rust stack runs with the product's default and the differences of the
corrected flags are **named allowances** (`ci/text_allowances.py`, each with its reason and its count of cells); anything else still fails.
"""

from __future__ import annotations

import argparse
import gzip
import json
import re
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

import passages_lc as plc
from passages_lc import JsonValue

HERE = Path(__file__).resolve().parent
FIXTURE = HERE.parent / "fixtures" / "stet-passages" / "stet_oracle.json.gz"


# What is known to differ in the live documents, with the reason; every printed difference of such a document must match one of its patterns (white space inside a source cell
# is allowed everywhere), so a new kind of difference still fails the run.
KNOWN_DIFFERENT: dict[str, tuple[str, tuple[str, ...]]] = {
    "f3_en__abu": (
        "1 Thessalonians 1:10 in the live abu USFM, a DELIBERATE difference (stage 8 diagnosis, docs: STET-LOOK-AND-SCRIPTS.md): the chapter's text begins right after `\\c 1` with no paragraph marker; DOC's dotnet "
        "USFM sidecar answers 500 for such a chapter (the same chapter with a `\\p` first, or without its first lines, converts), so DOC's chapter is empty and so is the cell; the Rust reader reads the text",
        (r"^beyond white space: body: .*/tc\[1\]/p: 1 children against 0 \(first extra: <atom rpr=\"\">Nin vasasa y",),
    ),
}


def poll(api: str, task_id: str, timeout: float) -> tuple[str, str | None]:
    end = time.time() + timeout
    while time.time() < end:
        status, raw = plc.call("GET", f"{api}/stet/task_status/{task_id}")
        body = plc.parse(raw)
        if status == 200 and isinstance(body, dict):
            state = body.get("state")
            if state == "SUCCESS":
                result = body.get("result")
                return "SUCCESS", result if isinstance(result, str) else json.dumps(result)
            if state in ("FAILURE", "REVOKED"):
                return str(state), None
        time.sleep(1.0)
    return "TIMEOUT", None


def run_request(name: str, request: dict[str, JsonValue], side: dict[str, str], out: Path, timeout: float) -> dict[str, JsonValue]:
    body = json.dumps({**request, "email_address": None}).encode()
    status, raw = plc.call("POST", f"{side['api']}/stet/documents_docx", body)
    rec: dict[str, JsonValue] = {"post_status": status}
    parsed = plc.parse(raw)
    if status != 200 or not isinstance(parsed, dict) or not isinstance(parsed.get("task_id"), str):
        rec["post_body"] = parsed
        return rec
    state, result = poll(side["api"], str(parsed["task_id"]), timeout)
    rec["state"] = state
    if state == "SUCCESS" and result:
        fname = result.rsplit("/", 1)[-1]
        if "." not in fname:
            fname = f"{fname}.docx"
        fstatus, content = plc.call("GET", f"{side['files']}/{fname}")
        rec["file_status"] = fstatus
        if fstatus == 200:
            out.mkdir(parents=True, exist_ok=True)
            (out / f"{name}.docx").write_bytes(plc.fix_clock(content))
        if side.get("findings"):
            # the Rust job's findings file (the reasons it noted: a verse from a bridge, a missing verse ...), kept beside the documents
            key = fname.removesuffix(".docx")
            gstatus, found = plc.call("GET", f"{side['files']}/{key}.findings.json")
            if gstatus == 200:
                out.mkdir(parents=True, exist_ok=True)
                (out / f"{name}.findings.json").write_bytes(found)
                try:
                    doc = json.loads(found)
                except ValueError:
                    doc = None
                items = doc.get("findings", doc) if isinstance(doc, dict) else doc
                if isinstance(items, list):
                    codes: dict[str, int] = {}
                    for it in items:
                        code = str(it.get("code", "?")) if isinstance(it, dict) else "?"
                        codes[code] = codes.get(code, 0) + 1
                    print(f"  {name}: Rust findings by code {codes}")
                    for it in items:
                        text = json.dumps(it, ensure_ascii=False)
                        if "1th" in text.lower() or "thessalonians" in text.lower():
                            print("    " + text[:400])
    return rec


def read_route(label: str, path: str, headers: dict[str, str], rs: str, py: str, problems: list[str]) -> None:
    def get(base: str) -> tuple[int, JsonValue]:
        req = urllib.request.Request(base + path, headers=headers)
        try:
            with urllib.request.urlopen(req, timeout=120) as r:
                return r.status, plc.parse(r.read())
        except Exception as e:  # noqa: BLE001 - any failure is a difference to report
            return -1, str(e)

    a, b = get(rs), get(py)
    ok = a == b
    print(f"{label}: {'identical' if ok else 'DIFFERS'} ({a[0]} / {b[0]}, {len(a[1]) if isinstance(a[1], list) else '-'} / {len(b[1]) if isinstance(b[1], list) else '-'} items)")
    if not ok:
        problems.append(label)
        for line in plc.describe_difference(a[1], b[1]):
            print("   " + line)


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--phase", choices=("real", "crafted"), required=True)
    ap.add_argument("--rs-api", required=True)
    ap.add_argument("--rs-files", required=True)
    ap.add_argument("--py-api", required=True)
    ap.add_argument("--py-files", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--timeout", type=float, default=600.0)
    ap.add_argument(
        "--product-default",
        action="store_true",
        help="the Rust stack runs with the product's default (the corrected text flags): the named text allowances apply (`ci/text_allowances.py`), each counted; "
        "without it the Rust stack must be pinned to `DOC_STET_MODE=as_built` and the text must be Python's",
    )
    a = ap.parse_args(argv[1:])
    text_flag = ["--text-allowances"] if a.product_default else []
    out = Path(a.out)
    docs = json.load(gzip.open(FIXTURE))["docs"]
    names = [n for n, d in docs.items() if bool(d["crafted"]) == (a.phase == "crafted")]
    problems: list[str] = []
    rs_side = {"api": a.rs_api, "files": a.rs_files, "findings": "1"}
    py_side = {"api": a.py_api, "files": a.py_files}
    verdicts: dict[str, JsonValue] = {}
    for name in names:
        req = docs[name]["request"]
        rs = run_request(name, req, rs_side, out / "rs", a.timeout)
        py = run_request(name, req, py_side, out / "py", a.timeout)
        same = {k: v for k, v in rs.items() if k != "post_body"} == {k: v for k, v in py.items() if k != "post_body"}
        print(f"{name}: POST {rs.get('post_status')}/{py.get('post_status')}, state {rs.get('state')}/{py.get('state')}, file {rs.get('file_status')}/{py.get('file_status')}")
        verdicts[name] = {"rust": rs, "python": py}
        if not same or rs.get("state") != "SUCCESS":
            problems.append(f"{name}: the two stacks did not both finish with a document")
    print(f"{len(names)} requests ({a.phase})")
    if a.phase == "real":
        for prod in (False, True):
            read_route(f"source_languages production={prod}", "/stet/source_languages", {"x-is-production": "true" if prod else "false"}, a.rs_api, a.py_api, problems)
        for lang in ("en", "es-419", "tpi"):
            read_route(f"target_languages/{lang}", f"/stet/target_languages/{lang}", {}, a.rs_api, a.py_api, problems)
        bad = json.dumps({"lang0_code": "en"}).encode()
        s1, _ = plc.call("POST", f"{a.rs_api}/stet/documents_docx", bad)
        s2, _ = plc.call("POST", f"{a.py_api}/stet/documents_docx", bad)
        print(f"malformed request: {s1} / {s2}")
        if s1 != s2:
            problems.append("malformed request: different status")
    (out).mkdir(parents=True, exist_ok=True)
    (out / "lc.json").write_text(json.dumps(verdicts, indent=1, default=str))
    # the documents, in content, with the look differences as the allow-list
    if (out / "rs").is_dir() and (out / "py").is_dir():
        known = [n for n in names if n in KNOWN_DIFFERENT]
        for n in known:
            for side in ("rs", "py"):
                (out / "known" / side).mkdir(parents=True, exist_ok=True)
                src = out / side / f"{n}.docx"
                if src.is_file():
                    src.rename(out / "known" / side / f"{n}.docx")
        cmp = subprocess.run([sys.executable, str(HERE / "stet_docx_compare.py"), str(out / "rs"), str(out / "py"), "--expect-identical", str(len(names) - len(known)), *text_flag], capture_output=True, text=True)
        print(cmp.stdout)
        if cmp.returncode != 0:
            problems.append("documents: " + cmp.stderr.strip()[-300:])
        for n in known:
            reason, patterns = KNOWN_DIFFERENT[n]
            kc = subprocess.run([sys.executable, str(HERE / "stet_docx_compare.py"), str(out / "known" / "rs"), str(out / "known" / "py"), *text_flag], capture_output=True, text=True)
            lines = [ln.strip() for ln in kc.stdout.splitlines() if ln.startswith("    ")]
            odd = [ln for ln in lines if not re.search(r"^body: .*: text '.*' against '.*'$", ln) and not any(re.search(p, ln) for p in patterns)]
            print(f"{n}: a known difference ({len(lines)} lines, {len(odd)} not of the known kind): {reason}")
            for ln in odd:
                print("   NOT KNOWN: " + ln[:300])
                problems.append(f"{n}: {ln[:120]}")
    else:
        problems.append("no documents were produced on one side")
    print("PROBLEMS: " + "; ".join(problems) if problems else "all identical")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
