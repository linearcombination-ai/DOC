"""
The copyright year of a generated document is the year of the generation
date: read from one clock (`document_generator.now`), never fixed in a
template, so it changes when the calendar year ticks over.
"""

import re
from collections.abc import Callable
from datetime import datetime
from pathlib import Path

import pytest
from doc.domain import document_generator

REPO_ROOT = Path(__file__).resolve().parents[2]


def fixed_clock(year: int) -> Callable[[], datetime]:
    return lambda: datetime(year, 12, 31, 23, 59, 59)


@pytest.mark.parametrize("year", [2026, 2027, 2031])
def test_the_html_title_page_carries_the_year_of_the_clock(
    monkeypatch: pytest.MonkeyPatch, year: int
) -> None:
    monkeypatch.setattr(document_generator, "now", fixed_clock(year))
    html = document_generator.instantiated_html_header_template(
        "html/header_enclosing.html", "One", "Two", ""
    )
    assert f"©{year} Wycliffe Associates" in html
    assert f"©{year + 1} Wycliffe Associates" not in html
    assert f"{year}" in html  # "generated on ... <year>" reads the same clock


def test_no_template_fixes_the_current_year() -> None:
    html_template = (REPO_ROOT / "backend/templates/html/header_enclosing.html").read_text(
        encoding="utf-8"
    )
    assert re.search(r"©\s*20\d\d Wycliffe", html_template) is None
    assert "©{{year}} Wycliffe Associates" in html_template


def test_the_docx_title_page_carries_the_year_of_the_clock(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    docxtpl = pytest.importorskip("docxtpl")
    seen = []
    for year in (2026, 2031):
        doc = docxtpl.DocxTemplate(str(REPO_ROOT / "template.docx"))
        doc.render({"title1": "a", "title2": "b", "title3": "c", "year": year, "TOC": ""})
        out = tmp_path / f"{year}.docx"
        doc.save(str(out))
        import zipfile

        xml = zipfile.ZipFile(out).read("word/document.xml").decode("utf-8")
        text = re.sub(r"<[^>]+>", "", xml)
        assert f"{year} Wycliffe Associates" in text
        seen.append(text)
    assert "2031 Wycliffe Associates" not in seen[0]


def test_the_generator_reads_the_year_from_the_clock_for_the_docx_context() -> None:
    source = (REPO_ROOT / "backend/doc/domain/document_generator.py").read_text(
        encoding="utf-8"
    )
    assert '"year": now().year' in source
