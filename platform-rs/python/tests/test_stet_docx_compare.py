"""Tests of `ci/stet_docx_compare.py`: what the allow-list lets through (the A4 page, white space inside a source cell, a relationship id) and that anything else is a
difference. mypy --strict clean, no typing.Any."""

from __future__ import annotations

import sys
import zipfile
from pathlib import Path
from xml.etree import ElementTree as ET

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent.parent / "ci"))
import passages_docx_compare as pdc  # noqa: E402
import stet_docx_compare as sdc  # noqa: E402

NS = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
NUMBERING = f'<w:numbering {NS}><w:abstractNum w:abstractNumId="8"><w:nsid w:val="1"/><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="8"/></w:num></w:numbering>'
STYLES = f'<w:styles {NS}><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:pPr><w:keepNext/></w:pPr></w:style></w:styles>'
PAGE_PY = '<w:pgSz w:w="11909" w:h="16834"/>'
PAGE_A4 = '<w:pgSz w:w="11906" w:h="16838"/>'


def docx(path: Path, cell_text: str, page: str, ref_id: str, heading_style: str = STYLES) -> Path:
    body = (
        f'<w:tbl><w:tr><w:tc><w:p><w:r><w:t xml:space="preserve">{cell_text}</w:t></w:r></w:p></w:tc></w:tr></w:tbl>'
        f'<w:sectPr><w:headerReference w:type="default" r:id="{ref_id}"/><w:footerReference w:type="default" r:id="{ref_id}"/>{page}</w:sectPr>'
    )
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("word/document.xml", f"<w:document {NS}><w:body>{body}</w:body></w:document>")
        z.writestr("word/header1.xml", f"<w:hdr {NS}><w:p/></w:hdr>")
        z.writestr("word/footer1.xml", f"<w:ftr {NS}><w:p/></w:ftr>")
        z.writestr("word/styles.xml", heading_style)
        z.writestr("word/numbering.xml", NUMBERING)
    return path


def result(tmp: Path, rust: tuple[str, str, str], python: tuple[str, str, str], allow: frozenset[str] = sdc.ALLOWANCE_NAMES, styles: str = STYLES) -> tuple[list[str], int]:
    a = sdc.load(docx(tmp / "rust.docx", rust[0], rust[1], rust[2], styles))
    b = sdc.load(docx(tmp / "python.docx", python[0], python[1], python[2]))
    return sdc.compare(a, b, allow)


def test_the_page_size_and_the_relationship_ids_are_allowed_and_nothing_else_is(tmp_path: Path) -> None:
    diffs, ws = result(tmp_path, ("a", PAGE_A4, "rIdF1"), ("a", PAGE_PY, "rId9"))
    assert diffs == [] and ws == 0
    strict, _ = result(tmp_path, ("a", PAGE_A4, "rIdF1"), ("a", PAGE_PY, "rId9"), allow=frozenset())
    assert strict and "pgSz" in strict[0]


def test_white_space_inside_a_source_cell_is_allowed_and_counted_a_different_word_is_not(tmp_path: Path) -> None:
    diffs, _ = result(tmp_path, ("one  two", PAGE_A4, "rId9"), ("one two\n\nthree", PAGE_A4, "rId9"))
    assert diffs, "a word more is a difference"
    diffs, ws = result(tmp_path, ("one  two", PAGE_A4, "rId9"), ("one \n\n two", PAGE_A4, "rId9"))
    assert diffs == [] and ws == 1


def test_a_changed_style_is_a_difference(tmp_path: Path) -> None:
    other = STYLES.replace("<w:keepNext/>", "<w:keepLines/>")
    diffs, _ = result(tmp_path, ("a", PAGE_A4, "rId9"), ("a", PAGE_A4, "rId9"), styles=other)
    assert any("Heading1" in d for d in diffs), diffs


def test_the_rust_page_must_be_a4_in_both_sections_with_the_references_in_the_first() -> None:
    body = pdc.from_et(ET.fromstring(f'<w:document {NS}><w:body><w:sectPr><w:headerReference/><w:footerReference/>{PAGE_A4}</w:sectPr><w:sectPr>{PAGE_PY}</w:sectPr></w:body></w:document>'))
    doc = sdc.Doc(body, body, body, body, body, "Calibri", "Cambria")
    problems = sdc.rust_problems(doc)
    assert len(problems) == 1 and "section 2" in problems[0]
