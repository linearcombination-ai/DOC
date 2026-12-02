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

SURVEY_ROUTES = (
    "/nt_survey_rg_passages/{lang}",
    "/ot_survey_rg1_passages/{lang}",
    "/ot_survey_rg2_passages/{lang}",
    "/ot_survey_rg3_passages/{lang}",
    "/ot_survey_rg4_passages/{lang}",
    "/passages/stet_verse_list/{lang}",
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


def poll(api: str, task_id: str, timeout: float) -> tuple[str, str | None]:
    """The final state of the task and, on SUCCESS, the result string."""
    end = time.time() + timeout
    while time.time() < end:
        status, raw = call("GET", f"{api}/passages/task_status/{task_id}")
        body = parse(raw)
        if status == 200 and isinstance(body, dict):
            state = body.get("state")
            if state == "SUCCESS":
                result = body.get("result")
                return "SUCCESS", result if isinstance(result, str) else json.dumps(result)
            if state in ("FAILURE", "REVOKED"):
                return str(state), None
        time.sleep(1.0)
    return "TIMEOUT", None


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
        fstatus, content = call("GET", f"{side['files']}/{fname}")
        rec["file_status"] = fstatus
        if fstatus == 200:
            out.mkdir(parents=True, exist_ok=True)
            (out / f"{name}.docx").write_bytes(fix_clock(content))
    return rec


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
    a = ap.parse_args(argv)

    oracle = json.loads(gzip.open(FIXTURE, "rt", encoding="utf-8").read())
    rs = {"api": a.rs_api.rstrip("/"), "files": a.rs_files.rstrip("/")}
    py = {"api": a.py_api.rstrip("/"), "files": a.py_files.rstrip("/")}
    problems: list[str] = []
    report: dict[str, JsonValue] = {}

    for item in oracle["requests"]:
        name = item["name"]
        # `email_address` is required (null for no mail) in DOC's model, and the oracle's requests, recorded from the core, do not carry it
        body = json.dumps({"email_address": None, **item["request"]}).encode()
        r = run_request(name, body, rs, a.out / "rs", a.timeout)
        p = run_request(name, body, py, a.out / "py", a.timeout)
        verdict = "same"
        if r.get("post_status") != p.get("post_status") or r.get("post_keys") != p.get("post_keys") or r.get("state") != p.get("state"):
            verdict = "DIFFERENT"
            problems.append(f"{name}: Rust {r.get('post_status')}/{r.get('state')}, Python {p.get('post_status')}/{p.get('state')}")
        elif "error" in item and r.get("state") == "SUCCESS":
            verdict = "DIFFERENT"
            problems.append(f"{name}: the oracle recorded an error ({item['error']}) but both stacks made a document")
        report[name] = {"rust": r, "python": p, "verdict": verdict}
        print(f"{name}: POST {r.get('post_status')}/{p.get('post_status')}, state Rust {r.get('state')}, Python {p.get('state')}: {verdict}")

    compare = subprocess.run(
        [sys.executable, str(HERE / "passages_docx_compare.py"), str(a.out / "rs"), str(a.out / "py")],
        capture_output=True,
        text=True,
    )
    print(compare.stdout)
    if compare.returncode != 0:
        problems.append("the documents differ (passages_docx_compare.py, above)")

    reads: dict[str, JsonValue] = {}
    for lang in [x for x in a.langs.split(",") if x]:
        for route in SURVEY_ROUTES:
            path = route.format(lang=lang)
            rstat, rraw = call("GET", rs["api"] + path)
            pstat, praw = call("GET", py["api"] + path)
            same = rstat == pstat and parse(rraw) == parse(praw)
            reads[path] = {"rust": rstat, "python": pstat, "same": same}
            print(f"GET {path}: Rust {rstat}, Python {pstat}: {'same' if same else 'DIFFERENT'}")
            if not same:
                problems.append(f"GET {path} differs (Rust {rstat}, Python {pstat})")
                for line in describe_difference(parse(rraw), parse(praw)):
                    print("    " + line)
    report["reads"] = reads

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
