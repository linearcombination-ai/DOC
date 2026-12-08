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

GENERATED = "Generated on 2026-12-08 09:05:07"  # the footer's line as printed, in the Word file and in the PDF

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
    data, _warnings = gen_docx.build(parts, "Luke", "Cebuano: Translation Notes for Luke", "English: Translation Notes for Luke", 2026, GENERATED)
    pdf = tmp_path / "out.pdf"
    weasy.HTML(string=pdf_look.pdf_document(SAMPLE * copies, "Luke", "Cebuano: Translation Notes for Luke", "English: Translation Notes for Luke", 2026, GENERATED)).write_pdf(str(pdf))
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
    flat = pdf_look.pdf_document(SAMPLE * 6, "Luke", "Cebuano: Translation Notes for Luke", "English: Translation Notes for Luke", 2026, GENERATED).replace("margin-left: 0.2in", "margin-left: 0in")
    bad = tmp_path / "flat.pdf"
    weasy.HTML(string=flat).write_pdf(str(bad))
    report = pdfcheck.check(docx, bad)
    assert any("Heading4: x" in p for p in report.problems) and any("IndentedDefinitionText: x" in p for p in report.problems)


def _docx_for() -> bytes:
    data, _warnings = gen_docx.build([{"content": SAMPLE * 4}], "Luke", "Cebuano: Translation Notes for Luke", "English: Translation Notes for Luke", 2026, GENERATED)
    return data


def test_the_generated_on_line_is_in_the_footer_of_the_pdf_and_the_check_notices_its_absence(tmp_path: Path) -> None:
    docx, pdf = _docx_and_pdf(tmp_path)
    assert pdfcheck.check(docx, pdf).problems == []
    weasy = _weasyprint()
    without = pdf_look.pdf_document(SAMPLE * 6, "Luke", "Cebuano: Translation Notes for Luke", "English: Translation Notes for Luke", 2026)
    bare = tmp_path / "bare.pdf"
    weasy.HTML(string=without).write_pdf(str(bare))
    assert 'no "Generated on" line in the footer of the PDF' in pdfcheck.check(docx, bare).problems
