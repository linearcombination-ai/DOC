"""PDF look proof against a running stack: ceb and en Luke with every resource type either language offers (so the notes and the Bible commentary are in
it), once as a docx, once as a PDF through WeasyPrint and once through Prince; then `python/pdfcheck.py` compares each PDF with the docx (indents, sizes,
bold, font read from the glyph positions), `python/pdf_header.py` reads the running header of pages 1 to 8 of each PDF and checks that the first page that has a
header names the book at the left and the resource (the docx's, Word being the reference) in the middle, in both engines, and page images of the first pages and of the first translation notes and Bible commentary pages are written
for looking at.

    API=http://localhost:5005 FILES=http://localhost:8089 OUT=ci-out/pdf-look python3 ci/pdf_look_check.py

The docx the Rust writer made is compared with the Python generator's by `ci/docx_compare.py` over the dumped jobs (the workflow runs it after this script).
Needs pdfplumber and pymupdf. Exit 0 only when every check passed. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import json
import os
import re
import sys
import time
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "python"))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import pdf_header  # noqa: E402
import pdf_parts_check  # noqa: E402
import pdf_look  # noqa: E402
import pdf_use_links  # noqa: E402
import pdfcheck  # noqa: E402

API = os.environ.get("API", "http://localhost:5005")
FILES = os.environ.get("FILES", "http://localhost:8089")
OUT = Path(os.environ.get("OUT", "ci-out/pdf-look"))
BOOK = os.environ.get("PDF_LOOK_BOOK", "luk")
LANGS = os.environ.get("PDF_LOOK_LANGS", "ceb,en").split(",")
PARTS_LANGS = [x for x in os.environ.get("PDF_PARTS_LANGS", "en,ceb,es-419").split(",") if x]  # the languages whose Translation Words HTML (the look's) is checked; empty: none
HEADER_PAGES = 8  # the running header is read from pages 1 to 8 (title page, license, then the first pages of the body)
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


def request_body(types: dict[str, list[str]], pdf: bool, prince: bool, tw_mode: str = "link") -> dict[str, object]:
    return {
        "email_address": None,
        "assembly_strategy_kind": "lbo",
        "generate_epub": False,
        "tw_mode": tw_mode,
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
    generated_on = raw.get("generated_on")
    want = pdf_look.pdf_document(body, str(raw.get("book_name", "")), str(raw.get("title1", "")), str(raw.get("title2", "")), int(str(raw["year"])), generated_on if isinstance(generated_on, str) and generated_on else None)
    got = (OUT / "luke-look.html").read_text(encoding="utf-8")

    def norm(t: str) -> str:
        return re.sub(r"(\d)\.0(?!\d)", r"\1", t)

    same = norm(want) == norm(got)
    lines = ["## the PDF's HTML: Rust (doc-look) against Python (pdf_look.py) on the same parts", "", f"{len(body)} bytes of parts; Python document {len(want)} bytes, Rust document {len(got)} bytes; identical after normalising `12.0` to `12`: **{same}**", ""]
    if not same:
        at = next((i for i, (a, b) in enumerate(zip(norm(want), norm(got))) if a != b), min(len(norm(want)), len(norm(got))))
        lines += [f"PROBLEM: first difference at character {at}:", "```", norm(want)[max(0, at - 80) : at + 120], "---", norm(got)[max(0, at - 80) : at + 120], "```", ""]
    return lines, not same


def tw_parts_check(lang: str) -> tuple[list[str], bool]:
    """The Translation Words definitions of one language (Luke, the Bible and every entry, `tw_mode` include) as a PDF (Prince), and the HTML the PDF was made from (`<key>.look.html`) against the web HTML of
    the same request: `pdf_parts_check.check` (every tag's quotes balanced, every list link to an id defined once whose heading is the link's word, every entry of the web HTML in the look's HTML).
    The old bug (an entry id cut at the space of `groan (3).md`: `<h2 id="es-419-groan>`) is in the look's HTML only: the web HTML and the Word-file checks do not read it. Returns the summary lines and
    whether it failed."""
    offered = resource_types(lang)
    if "tw" not in offered:
        return [f"* {lang}: PROBLEM: no Translation Words (tw) offered for {BOOK}: nothing to check"], True
    types: dict[str, list[str]] = {lang: [t for t in ("ulb", "tw") if t in offered]}
    pdf_key = wait(submit("/documents", request_body(types, pdf=True, prince=True, tw_mode="include")))
    look_path = OUT / f"{lang}-parts-look.html"
    try:
        fetch(pdf_key, "look.html", look_path)
    except OSError as e:
        return [f"* {lang}: PROBLEM: the PDF's HTML was not kept ({e}): the stack was not running with DOC_JOBD_DUMP_PARTS"], True
    web_key = wait(submit("/documents", {**request_body(types, pdf=False, prince=False, tw_mode="include"), "generate_docx": False}))
    web_path = OUT / f"{lang}-parts-web.html"
    fetch(web_key, "html", web_path)
    look, web = look_path.read_text(encoding="utf-8", errors="replace"), web_path.read_text(encoding="utf-8", errors="replace")
    problems = pdf_parts_check.check(look, web)
    entries = f"{len(pdf_parts_check.entry_texts(look))} entries in the look's HTML, {len(pdf_parts_check.entry_texts(web))} in the web HTML"
    lines = [f"* {lang} ({'+'.join(types[lang])}, every definition): {entries}: " + ("every tag's quotes closed, every list link goes to its own word's entry, every entry present" if not problems else f"PROBLEM ({len(problems)})")]
    lines += [f"  * PROBLEM: {p}" for p in problems[:10]]
    return lines, bool(problems)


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
    look_lines, look_differs = look_html_lines(keys["prince"])
    summary += look_lines
    failed = failed or look_differs
    want_header = pdf_header.docx_first_body_header(docx)
    header_rows: list[str] = []
    header_problems: list[str] = []
    if want_header is None:
        header_problems.append("the docx has no running header with a resource name (nothing to compare the PDFs' headers with)")
    for engine in ("weasyprint", "prince"):
        pages = pdf_header.headers(OUT / f"luke-{engine}.pdf", 1, HEADER_PAGES)
        header_rows += pdf_header.table(engine, pages)
        if want_header is not None:
            header_problems += [f"{engine}: {p}" for p in pdf_header.check_first_header_page(pages, *want_header)]
    summary += [
        "## the running header of the first pages (book | resource | chapter), read from the PDFs' glyph positions",
        "",
        f"The docx's header on its first page that has one: {want_header[0]!r} | {want_header[1]!r} | chapter." if want_header else "The docx has no such header.",
        "",
        "| engine | page | left (book) | middle (resource) | right (chapter) |",
        "|---|---:|---|---|---|",
        *header_rows,
        "",
        *(f"* PROBLEM: {p}" for p in header_problems),
        "",
        "result: " + ("the first page with a header names the resource, in both engines, as the docx does" if not header_problems else "DIFFERS from the docx"),
        "",
    ]
    failed = failed or bool(header_problems)
    for engine in ("weasyprint", "prince"):
        report = pdfcheck.check(docx, OUT / f"luke-{engine}.pdf")
        summary += [f"## {engine}", "", "| docx style | expected x (pt from margin) | observed x | size pt | bold | sampled | found |", "|---|---:|---|---:|---|---:|---:|"]
        for style, res in sorted(report.styles.items()):
            summary.append(f"| {style} | {res.expected.left_pt:.2f}{' (centred)' if res.expected.centered else ''} | {sorted(set(res.observed_x))[:4]} | {res.expected.size_pt} | {res.expected.bold} | {res.sampled} | {res.found} |")
        summary += ["", *(f"* PROBLEM: {p}" for p in report.problems), "", "result: " + ("matches the docx" if report.ok() else "DIFFERS from the docx"), ""]
        failed = failed or not report.ok()
        page_images(OUT / f"luke-{engine}.pdf", engine)
    # the definitions of the Translation Words in the document with the backlinks: the "Used in" links of each entry go to the chapter's word list, in both engines
    use_types: dict[str, list[str]] = {"en": [t for t in ("ulb", "tw") if t in types.get("en", [])]}
    if len(use_types["en"]) == 2:
        use_keys = {
            engine: wait(submit("/documents", request_body(use_types, pdf=True, prince=engine == "prince", tw_mode="include_used"))) for engine in ("weasyprint", "prince")
        }
        summary += ["## the Translation Words definitions with the backlinks (en Luke, ulb + tw, include_used): where the links of \"Used in\" go", ""]
        for engine, key in use_keys.items():
            fetch(key, "pdf", OUT / f"luke-use-{engine}.pdf")
            fetch(key, "look.html", OUT / f"luke-use-{engine}.html")
            used = pdf_use_links.check(OUT / f"luke-use-{engine}.pdf", (OUT / f"luke-use-{engine}.html").read_text(encoding="utf-8"))
            summary += [f"* {engine}: {used.expected} use links in the HTML, {used.found} link annotations in the PDF, {used.checked} destinations read, the farthest {used.max_gap_pt:.0f} pt from its word: " + ("each goes to the chapter's word list" if used.ok() else "PROBLEM")]
            summary += [f"  * PROBLEM: {p}" for p in used.problems[:10]]
            failed = failed or not used.ok()
        summary.append("")
    if PARTS_LANGS:
        summary += ["## the HTML the PDF is made from (the look's parts), Translation Words with every definition: the quotes, the list links, the entries", ""]
        for lang in PARTS_LANGS:
            lines, parts_failed = tw_parts_check(lang)
            summary += lines
            failed = failed or parts_failed
        summary.append("")
    (OUT / "pdf-look-summary.md").write_text("\n".join(summary), encoding="utf-8")
    print("\n".join(summary))
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
