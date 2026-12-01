"""PDF look proof against a running stack: ceb and en Luke with every resource type either language offers (so the notes and the Bible commentary are in
it), once as a docx, once as a PDF through WeasyPrint and once through Prince; then `python/pdfcheck.py` compares each PDF with the docx (indents, sizes,
bold, font read from the glyph positions), and page images of the first pages and of the first translation notes and Bible commentary pages are written
for looking at.

    API=http://localhost:5005 FILES=http://localhost:8089 OUT=ci-out/pdf-look python3 ci/pdf_look_check.py

Needs pdfplumber and pymupdf. Exit 0 only when every check passed. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import json
import os
import sys
import time
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "python"))
import pdfcheck  # noqa: E402

API = os.environ.get("API", "http://localhost:5005")
FILES = os.environ.get("FILES", "http://localhost:8089")
OUT = Path(os.environ.get("OUT", "ci-out/pdf-look"))
BOOK = os.environ.get("PDF_LOOK_BOOK", "luk")
LANGS = os.environ.get("PDF_LOOK_LANGS", "ceb,en").split(",")
TIMEOUT_S = int(os.environ.get("PDF_LOOK_TIMEOUT_S", "1500"))


def call(method: str, path: str, body: object | None = None) -> object:
    data = json.dumps(body).encode("utf-8") if body is not None else None
    req = urllib.request.Request(API + path, data=data, method=method, headers={"content-type": "application/json"})
    with urllib.request.urlopen(req, timeout=60) as r:
        return json.loads(r.read())


def resource_types(lang: str) -> list[str]:
    raw = call("GET", f"/resource_types/{lang}/{BOOK}")
    assert isinstance(raw, list)
    return [str(item[0]) for item in raw if isinstance(item, list) and item]


def request_body(types: dict[str, list[str]], pdf: bool, prince: bool) -> dict[str, object]:
    return {
        "email_address": None,
        "assembly_strategy_kind": "lbo",
        "layout_for_print": False,
        "generate_epub": False,
        "limit_words": True,
        "document_request_source": "ui",
        "generate_pdf": pdf,
        "generate_docx": not pdf,
        "use_prince": prince,
        "resource_requests": [{"lang_code": lang, "resource_type": t, "book_code": BOOK} for lang, ts in types.items() for t in ts],
    }


def submit(path: str, body: dict[str, object]) -> str:
    task = call("POST", path, body)
    assert isinstance(task, dict)
    return str(task["task_id"])


def wait(task_id: str) -> str:
    deadline = time.time() + TIMEOUT_S
    while time.time() < deadline:
        status = call("GET", f"/task_status/{task_id}")
        assert isinstance(status, dict)
        if status.get("state") == "SUCCESS":
            return str(status["result"])
        if status.get("state") == "FAILURE":
            raise SystemExit(f"task {task_id} failed: {status}")
        time.sleep(2)
    raise SystemExit(f"task {task_id} did not finish within {TIMEOUT_S} s")


def fetch(key: str, suffix: str, target: Path) -> None:
    with urllib.request.urlopen(f"{FILES}/{key}.{suffix}", timeout=120) as r:
        target.write_bytes(r.read())


def page_images(pdf: Path, prefix: str) -> list[Path]:
    """PNGs of the first four pages and of the first page that holds each resource's title, 80 dpi."""
    import importlib

    mu = importlib.import_module("pymupdf")
    doc = mu.open(str(pdf))
    wanted: dict[str, int] = {f"first-{n}": n for n in range(min(4, len(doc)))}
    for label in ("Translation Notes", "Bible Commentary", "Unlocked Literal Bible"):
        for n in range(len(doc)):
            if label in doc[n].get_text() and n > 1:
                wanted[label.lower().replace(" ", "-")] = n
                break
    out: list[Path] = []
    for name, n in wanted.items():
        path = OUT / f"{prefix}-page{n + 1:03d}-{name}.png"
        doc[n].get_pixmap(dpi=80).save(str(path))
        out.append(path)
    return out


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    types = {lang: resource_types(lang) for lang in LANGS}
    print("resource types offered for", BOOK, types)
    missing = [lang for lang, ts in types.items() if "tn" not in ts]
    if missing:
        print("PROBLEM: no translation notes (tn) for", missing)
    tasks = {
        "docx": submit("/documents_docx", request_body(types, pdf=False, prince=False)),
        "weasyprint": submit("/documents", request_body(types, pdf=True, prince=False)),
        "prince": submit("/documents", request_body(types, pdf=True, prince=True)),
    }
    keys = {name: wait(task) for name, task in tasks.items()}
    print("keys", keys)
    fetch(keys["docx"], "docx", OUT / "luke.docx")
    try:  # DOCX_ENGINE=compare keeps the core's own file beside the served one: the one to open in Word
        fetch(keys["docx"], "core.docx", OUT / "luke-core.docx")
    except OSError as e:
        print("no core-made docx beside the served one:", e)
    fetch(keys["weasyprint"], "pdf", OUT / "luke-weasyprint.pdf")
    fetch(keys["prince"], "pdf", OUT / "luke-prince.pdf")
    docx = (OUT / "luke.docx").read_bytes()
    failed = bool(missing)
    summary = ["# PDF look against the docx", "", f"Luke, languages {', '.join(LANGS)}, resource types {types}", ""]
    for engine in ("weasyprint", "prince"):
        report = pdfcheck.check(docx, OUT / f"luke-{engine}.pdf")
        summary += [f"## {engine}", "", "| docx style | expected x (pt from margin) | observed x | size pt | bold | sampled | found |", "|---|---:|---|---:|---|---:|---:|"]
        for style, res in sorted(report.styles.items()):
            summary.append(f"| {style} | {res.expected.left_pt:.2f}{' (centred)' if res.expected.centered else ''} | {sorted(set(res.observed_x))[:4]} | {res.expected.size_pt} | {res.expected.bold} | {res.sampled} | {res.found} |")
        summary += ["", *(f"* PROBLEM: {p}" for p in report.problems), "", "result: " + ("matches the docx" if report.ok() else "DIFFERS from the docx"), ""]
        failed = failed or not report.ok()
        page_images(OUT / f"luke-{engine}.pdf", engine)
    (OUT / "pdf-look-summary.md").write_text("\n".join(summary), encoding="utf-8")
    print("\n".join(summary))
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
