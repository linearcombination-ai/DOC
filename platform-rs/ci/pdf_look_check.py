"""PDF look proof against a running stack: ceb and en Luke with every resource type either language offers (so the notes and the Bible commentary are in
it), once as a docx, once as a PDF through WeasyPrint and once through Prince; then `python/pdfcheck.py` compares each PDF with the docx (indents, sizes,
bold, font read from the glyph positions), and page images of the first pages and of the first translation notes and Bible commentary pages are written
for looking at.

    API=http://localhost:5005 FILES=http://localhost:8089 OUT=ci-out/pdf-look python3 ci/pdf_look_check.py

Needs pdfplumber and pymupdf. Exit 0 only when every check passed. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import io
import json
import os
import re
import sys
import time
import urllib.request
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "python"))
import pdf_look  # noqa: E402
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


def package_parts(data: bytes) -> list[tuple[str, bytes]]:
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        return [(i.filename, z.read(i.filename)) for i in z.infolist()]


def core_docx_lines(key: str) -> tuple[list[str], bool]:
    """With DOC_DOCX_ENGINE=compare the worker places the Rust writer's own docx beside the Python's (`<key>.core.docx`): keep it (for a look in Word) and say
    whether every part is byte-equal to the Python's. Returns the summary lines and whether it was a failure; no file (another engine) is not a failure."""
    try:
        fetch(key, "core.docx", OUT / "luke-core.docx")
    except OSError as e:
        return [f"The Rust writer's own docx was not placed ({e}): the stack was not running DOC_DOCX_ENGINE=compare.", ""], False
    a, b = package_parts((OUT / "luke.docx").read_bytes()), package_parts((OUT / "luke-core.docx").read_bytes())
    same = a == b
    lines = [
        "## docx: Python generator against the Rust writer (same request)",
        "",
        f"parts: {len(a)} (python), {len(b)} (core); every part byte-equal and in the same order: **{same}**; python {(OUT / 'luke.docx').stat().st_size} bytes, core {(OUT / 'luke-core.docx').stat().st_size} bytes (the container differs, the parts do not)",
        "",
    ]
    return lines, not same


def look_html_lines(key: str) -> tuple[list[str], bool]:
    """With DOC_JOBD_DUMP_PARTS the worker keeps the parts the PDF was made from and the HTML it wrote for the engine (`<key>.look-parts.json`, `<key>.look.html`):
    the Python `pdf_look.pdf_document` is run on the same parts and the two documents compared (numbers normalised: Python prints `12.0` where Rust prints `12`).
    The HTML is kept as luke-look.html (the page-count comparison of Prince versions runs on it)."""
    try:
        fetch(key, "look-parts.json", OUT / "luke-look-parts.json")
        fetch(key, "look.html", OUT / "luke-look.html")
    except OSError as e:
        return [f"The PDF's HTML was not kept ({e}): the stack was not running with DOC_JOBD_DUMP_PARTS.", ""], False
    raw: object = json.loads((OUT / "luke-look-parts.json").read_text(encoding="utf-8"))
    if not isinstance(raw, dict):
        return ["PROBLEM: the kept parts are not an object", ""], True
    parts = raw.get("parts")
    body = "".join(str(p["content"]) for p in parts if isinstance(p, dict) and isinstance(p.get("content"), str)) if isinstance(parts, list) else ""
    want = pdf_look.pdf_document(body, str(raw.get("book_name", "")), str(raw.get("title1", "")), str(raw.get("title2", "")))
    got = (OUT / "luke-look.html").read_text(encoding="utf-8")

    def norm(t: str) -> str:
        return re.sub(r"(\d)\.0(?!\d)", r"\1", t)

    same = norm(want) == norm(got)
    lines = ["## the PDF's HTML: Rust (doc-look) against Python (pdf_look.py) on the same parts", "", f"{len(body)} bytes of parts; Python document {len(want)} bytes, Rust document {len(got)} bytes; identical after normalising `12.0` to `12`: **{same}**", ""]
    if not same:
        at = next((i for i, (a, b) in enumerate(zip(norm(want), norm(got))) if a != b), min(len(norm(want)), len(norm(got))))
        lines += [f"PROBLEM: first difference at character {at}:", "```", norm(want)[max(0, at - 80) : at + 120], "---", norm(got)[max(0, at - 80) : at + 120], "```", ""]
    return lines, not same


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
    fetch(keys["weasyprint"], "pdf", OUT / "luke-weasyprint.pdf")
    fetch(keys["prince"], "pdf", OUT / "luke-prince.pdf")
    docx = (OUT / "luke.docx").read_bytes()
    failed = bool(missing)
    summary = ["# PDF look against the docx", "", f"Luke, languages {', '.join(LANGS)}, resource types {types}", ""]
    core_lines, core_differs = core_docx_lines(keys["docx"])
    summary += core_lines
    look_lines, look_differs = look_html_lines(keys["prince"])
    summary += look_lines
    failed = failed or core_differs or look_differs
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
