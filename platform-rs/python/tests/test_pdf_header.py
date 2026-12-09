"""The running header of the first page that has one names the resource, as the docx does, in WeasyPrint and in Prince.

The Word file is the reference: its first body section's header reads *Book, tab, resource, tab, chapter*, and Word shows it on the first page after the title pages. In the PDF the
resource was empty on that page in Prince (a string set on the page is not the page's `start` value there, and nothing had set it before) and was the book name again in
WeasyPrint (the book-name heading, the first of the page, set it). `pdf_look.lead_titles` presets the resource on the last front page and the headings that open the body no
longer set it. These tests run the real stylesheet through the engines that are installed (WeasyPrint always in CI, Prince when the `prince` command exists) and read the
headers back from the glyph positions (`pdf_header`). They are not vacuous: the document as it was, without the preset, is reported."""

from __future__ import annotations

import importlib
import shutil
import subprocess
import sys
from pathlib import Path
from typing import Protocol

import pytest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE.parent / "docx"))
import gen_docx  # noqa: E402
import pdf_header  # noqa: E402
import pdf_look  # noqa: E402

GENERATED = "Generated on 2026-12-08 09:05:07"
BOOK = "Luke"
LINE = '<p class="line-space"></p>\n'
VERSE = '<p class="ulb-text"><sup class="vn">1</sup>' + "Since many have undertaken to compile an account of the things that have been fulfilled among us. " * 12 + "</p>\n"


def chapter(n: int) -> str:
    return f'<p class="ulb-chapter-num">{n}</p>\n{VERSE * 4}'


def body(first: str, *, book_heading: bool = True) -> str:
    """A document as the pipeline writes one: the book name, a line space, the first resource's title, the text (several pages), then the next resource."""
    head = f'<h1 class="resource-title">{BOOK}</h1>\n{LINE}' if book_heading else ""
    return head + f'<h1 class="resource-title">{first}</h1>\n' + "".join(chapter(n) for n in range(1, 5)) + LINE + '<h1 class="resource-title">Translation Notes</h1>\n' + "".join(f'<h4 class="tn-note">Note {n}</h4>\n<p class="indented">{"A long note. " * 30}</p>\n' for n in range(30))


class _Weasy(Protocol):
    def HTML(self, *, string: str) -> _Doc: ...  # noqa: N802


class _Doc(Protocol):
    def write_pdf(self, target: str) -> None: ...


def _weasy(html: str, pdf: Path) -> None:
    try:
        weasy: _Weasy = importlib.import_module("weasyprint")
        importlib.import_module("pdfplumber")
    except ImportError:
        pytest.skip("WeasyPrint and pdfplumber are needed for the PDF checks")
    weasy.HTML(string=html).write_pdf(str(pdf))


def _prince(html: str, pdf: Path) -> None:
    exe = shutil.which("prince")
    if exe is None:
        pytest.skip("Prince is not installed")
    try:
        importlib.import_module("pdfplumber")
    except ImportError:
        pytest.skip("pdfplumber is needed for the PDF checks")
    src = pdf.with_suffix(".html")
    src.write_text(html, encoding="utf-8")
    subprocess.run([exe, str(src), "-o", str(pdf)], check=True, capture_output=True)


ENGINES = {"weasyprint": _weasy, "prince": _prince}


def _docx(content: str) -> bytes:
    data, _warnings = gen_docx.build([{"content": content}], BOOK, "Cebuano: ULB for Luke", "English: ULB for Luke", 2026, GENERATED)
    return data


def _headers(engine: str, html: str, tmp_path: Path) -> list[pdf_header.Header]:
    pdf = tmp_path / f"{engine}.pdf"
    ENGINES[engine](html, pdf)
    return pdf_header.headers(pdf, 1, 6)


@pytest.mark.parametrize("engine", sorted(ENGINES))
@pytest.mark.parametrize("first", ["Unlocked Literal Bible", "Translation Words"])
def test_the_first_page_with_a_header_names_the_resource_as_the_docx_does(engine: str, first: str, tmp_path: Path) -> None:
    content = body(first)
    want = pdf_header.docx_first_body_header(_docx(content))
    assert want == (BOOK, first), "the Word reference: the book, then the resource's title (the last of the run of titles)"
    pages = _headers(engine, pdf_look.pdf_document(content, BOOK, "Cebuano: ULB for Luke", "English: ULB for Luke", 2026, GENERATED), tmp_path)
    assert [h.any() for h in pages[:2]] == [False, False], "the title page and the license page have no header"
    assert pdf_header.first_header_page(pages) == pages[2], pages
    assert pdf_header.check_first_header_page(pages, *want) == [], pages
    assert pages[2].right != "", "the chapter box is unchanged: the chapter number of the page"
    assert pages[3].centre == first, "and it stays the resource of the following pages"


@pytest.mark.parametrize("engine", sorted(ENGINES))
def test_a_document_that_opens_with_the_resource_title_alone_has_it_on_the_first_page_too(engine: str, tmp_path: Path) -> None:
    content = body("Unlocked Literal Bible", book_heading=False)
    pages = _headers(engine, pdf_look.pdf_document(content, BOOK, "A", "B", 2026), tmp_path)
    assert pdf_header.check_first_header_page(pages, BOOK, "Unlocked Literal Bible") == [], pages


@pytest.mark.parametrize("engine", sorted(ENGINES))
def test_the_check_is_not_vacuous_the_document_without_the_preset_is_reported(engine: str, tmp_path: Path) -> None:
    """The headings of the run set the resource as they did (and no preset): Prince has no resource on the first page, WeasyPrint the book name."""
    content = body("Unlocked Literal Bible")
    html = pdf_look.pdf_document(content, BOOK, "A", "B", 2026)
    old = html.replace(' title-lead"', '"').replace('<span class="resource-preset">Unlocked Literal Bible</span>\n', "")
    assert old != html and "resource-preset\">" not in old
    pages = _headers(engine, old, tmp_path)
    problems = pdf_header.check_first_header_page(pages, BOOK, "Unlocked Literal Bible")
    assert len(problems) == 1 and "middle box" in problems[0], (pages, problems)
    assert pages[2].centre == ("" if engine == "prince" else BOOK)


def test_the_preset_is_the_last_title_of_the_run_and_the_run_stops_at_the_first_content() -> None:
    marked = pdf_look.lead_titles(body("Unlocked Literal Bible"))
    assert marked is not None and marked[1] == "Unlocked Literal Bible"
    assert marked[0].count(' title-lead"') == 2 and marked[0].count('<h1 class="resource-title">') == 1
    assert pdf_look.lead_titles('<p class="ulb-text">x</p><h1 class="resource-title">T</h1>') is None
    assert pdf_look.lead_titles("") is None
    doc = pdf_look.pdf_document(body("Unlocked Literal Bible"), BOOK, "A", "B", 2026)
    assert doc.count('<span class="resource-preset">') == 1 and doc.index("resource-preset\">") < doc.index("</div><h1 ")


def test_the_reader_finds_the_boxes_of_the_docx_header() -> None:
    assert pdf_header.docx_first_body_header(_docx(body("Translation Notes"))) == (BOOK, "Translation Notes")


def test_a_run_inside_the_wrappers_of_a_right_to_left_document_is_found() -> None:
    """The Rust writer wraps each part of a right-to-left document in a `div` (`part_html`); the run is found through the wrappers (the Rust test of the same name)."""
    t = '<h1 class="resource-title">'
    wrapped = f'<div class="ltr" dir="ltr">{t}Lucas</h1></div>\n<div class="ltr" dir="ltr"><p class="line-space"></p></div><div class="rtl" dir="rtl">{t}Notes</h1></div><div class="rtl" dir="rtl"><p class="ulb-chapter-num">1</p></div>'
    found = pdf_look.lead_titles(wrapped)
    assert found is not None and found[1] == "Notes" and found[0].count(' title-lead"') == 2
