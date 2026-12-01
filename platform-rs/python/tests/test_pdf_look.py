"""Item 12: the PDF has the docx's look. The same parts go through the docx generator and the PDF path; the PDF's glyph positions are checked against
what the docx's own styles say (indents of the translation notes and Bible commentary blocks, sizes, bold, the font), with `pdfcheck`."""

from __future__ import annotations

import importlib
import sys
from pathlib import Path
from typing import Protocol

import pytest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE.parent / "docx"))
import gen_docx  # noqa: E402
import pdf_look  # noqa: E402
import pdfcheck  # noqa: E402

SAMPLE = (
    '<h1 class="resource-title">Unlocked Literal Bible</h1>\n'
    '<p class="ulb-chapter-num">1</p>\n<p class="ulb-text"><sup class="vn">1</sup>Since many have undertaken to compile an account of the things that have been fulfilled among us, <sup class="vn">2</sup>just as those who from the beginning were eyewitnesses and servants of the word have delivered them to us.</p>\n'
    '<p class="line-space"></p>\n<h1 class="resource-title">Translation Notes</h1>\n'
    '<h2 class="tn-verse-ref">Luke 1:1</h2>\n<h4 class="tn-note">Since many have undertaken</h4>\n'
    '<p class="indented">This is the beginning of a long sentence in Greek. The Greek has a long note that wraps across lines so that the left indent is visible on every line of the paragraph body text.</p>\n'
    '<p>See: <a href="https://example.org/x">Writing</a></p>\n<ol>\n<li class="num-2">first item of a numbered list</li>\n<li class="num-2">second item of a numbered list</li>\n</ol>\n'
    '<p class="line-space"></p>\n<h1 class="resource-title">Bible Commentary</h1>\n'
    '<h3>Introduction to the commentary</h3>\n<h4 class="bc-question">What is the question here? [Luke 1:1]</h4>\n'
    '<p class="indented">The answer paragraph, long enough to wrap onto a second line so that the indent shows on both lines of this paragraph here.</p>\n'
    '<ul>\n<li class="bullet-3">a bullet in the commentary</li>\n</ul>\n'
)


class _Weasy(Protocol):
    def HTML(self, *, string: str) -> _Doc: ...  # noqa: N802


class _Doc(Protocol):
    def write_pdf(self, target: str) -> None: ...


def _weasyprint() -> _Weasy:
    try:
        weasy: _Weasy = importlib.import_module("weasyprint")
        importlib.import_module("pdfplumber")
    except ImportError:
        pytest.skip("WeasyPrint and pdfplumber are needed for the PDF checks")
    return weasy


def _docx_and_pdf(tmp_path: Path, copies: int = 6) -> tuple[bytes, Path]:
    weasy = _weasyprint()
    parts: list[dict[str, object]] = [{"content": SAMPLE * copies}]
    data, _warnings = gen_docx.build(parts, "Luke", "Cebuano: Translation Notes for Luke", "English: Translation Notes for Luke", 2026)
    pdf = tmp_path / "out.pdf"
    weasy.HTML(string=pdf_look.pdf_document(SAMPLE * copies, "Luke", "Cebuano: Translation Notes for Luke", "English: Translation Notes for Luke", 2026)).write_pdf(str(pdf))
    return data, pdf


def test_pdf_indents_sizes_and_fonts_are_the_docx_styles(tmp_path: Path) -> None:
    docx, pdf = _docx_and_pdf(tmp_path)
    report = pdfcheck.check(docx, pdf)
    assert report.problems == []
    # the blocks the captain looked at: the notes' and the commentary's headings and paragraphs sit 0.2 in (14.4 pt) in from the margin, as in Word
    for style in ("Heading4", "IndentedDefinitionText"):
        res = report.styles[style]
        assert res.found >= 2 and set(res.observed_x) == {14.4}, (style, res.observed_x)
    assert set(report.styles["ListNumber2"].observed_x) == {36.0}  # List Number 2: text at 0.5 in
    assert set(report.styles["ListBullet3"].observed_x) == {36.0}
    assert set(report.styles["Heading1"].observed_x) != {0.0}  # centred


def test_pdf_check_fails_when_the_indent_is_missing(tmp_path: Path) -> None:
    """The check is not vacuous: a PDF whose notes blocks have no indent (the look before this change) is reported."""
    docx, pdf = _docx_and_pdf(tmp_path)
    weasy = _weasyprint()
    flat = pdf_look.pdf_document(SAMPLE * 6, "Luke", "Cebuano: Translation Notes for Luke", "English: Translation Notes for Luke", 2026).replace("margin-left: 0.2in", "margin-left: 0in")
    bad = tmp_path / "flat.pdf"
    weasy.HTML(string=flat).write_pdf(str(bad))
    report = pdfcheck.check(docx, bad)
    assert any("Heading4: x" in p for p in report.problems) and any("IndentedDefinitionText: x" in p for p in report.problems)


def test_pdf_worker_makes_the_look_pdf_from_the_parts_of_the_job(tmp_path: Path) -> None:
    """The seam: a PdfJob with `look_parts` is rendered in the docx's look (and DOC's own HTML in `input_html` is not what is rendered)."""
    _weasyprint()
    import json
    import pdf_worker

    parts = tmp_path / "look-parts.json"
    parts.write_text(json.dumps({"parts": [{"content": SAMPLE * 4}], "book_name": "Luke", "title1": "Cebuano: Translation Notes for Luke", "title2": "English: Translation Notes for Luke", "year": 2026}), encoding="utf-8")
    doc_html = tmp_path / "doc.html"
    doc_html.write_text("<html><body><p>DOC's own HTML, not rendered</p></body></html>", encoding="utf-8")
    out = tmp_path / "out.pdf"
    job = tmp_path / "job.json"
    job.write_text(json.dumps({"version": 1, "job_id": "t", "request_id": "r", "input_html": str(doc_html), "output_path": str(out), "engine": "weasyprint", "look_parts": str(parts)}), encoding="utf-8")
    assert pdf_worker.main(["--job", str(job)]) == 0
    pdf_text = pdfcheck.pdf_text(out)
    assert "Translation Notes" in pdf_text and "Wycliffe Associates" in pdf_text and "DOC's own HTML" not in pdf_text
    assert pdfcheck.check(_docx_for(), out).problems == []
    # a job without look_parts still renders the HTML as it is (PDF_LOOK=doc)
    plain = tmp_path / "plain.pdf"
    job.write_text(json.dumps({"version": 1, "job_id": "t", "request_id": "r", "input_html": str(doc_html), "output_path": str(plain), "engine": "weasyprint"}), encoding="utf-8")
    assert pdf_worker.main(["--job", str(job)]) == 0
    assert "DOC's own HTML" in pdfcheck.pdf_text(plain)


def _docx_for() -> bytes:
    data, _warnings = gen_docx.build([{"content": SAMPLE * 4}], "Luke", "Cebuano: Translation Notes for Luke", "English: Translation Notes for Luke", 2026)
    return data
