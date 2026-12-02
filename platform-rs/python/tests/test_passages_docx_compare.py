"""Tests of `ci/passages_docx_compare.py`: the normalisation (what is not compared) and that a real difference is found. mypy --strict clean, no typing.Any."""

from __future__ import annotations

import sys
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent.parent / "ci"))
import passages_docx_compare as pdc  # noqa: E402

NS = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
STYLES = (
    f'<w:styles {NS}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Cambria" w:hAnsi="Cambria"/><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>'
    '<w:style w:type="character" w:customStyle="1" w:styleId="AvailableReference"><w:name w:val="AvailableReference"/><w:rsid w:val="00AA"/></w:style></w:styles>'
)


def docx(path: Path, body: str, footer_runs: str = "<w:p/>", styles: str = STYLES) -> Path:
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("word/document.xml", f'<w:document {NS}><w:body>{body}<w:sectPr><w:footerReference w:type="default" r:id="rId9"/></w:sectPr></w:body></w:document>')
        z.writestr("word/header1.xml", f"<w:hdr {NS}><w:p/></w:hdr>")
        z.writestr("word/footer1.xml", f"<w:ftr {NS}>{footer_runs}</w:ftr>")
        z.writestr("word/styles.xml", styles)
    return path


def table(cell_paragraphs: str) -> str:
    return f'<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid><w:gridCol w:w="4873"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="4873" w:type="dxa"/></w:tcPr>{cell_paragraphs}</w:tc></w:tr></w:tbl>'


def differences(tmp: Path, a_body: str, b_body: str, a_footer: str = "<w:p/>", b_footer: str = "<w:p/>") -> list[str]:
    a = pdc.load_docx(docx(tmp / "a.docx", a_body, a_footer))
    b = pdc.load_docx(docx(tmp / "b.docx", b_body, b_footer))
    return pdc.compare(a, b)


def test_runs_edge_white_space_xml_space_and_rsids_are_not_differences(tmp_path: Path) -> None:
    python = table('<w:p w:rsidR="00AA"><w:pPr><w:keepNext/></w:pPr><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:t>1</w:t></w:r><w:r><w:t xml:space="preserve">Blessed are </w:t></w:r><w:r><w:t xml:space="preserve">those, </w:t></w:r></w:p>')
    rust = table('<w:p><w:pPr><w:keepNext/></w:pPr><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:t xml:space="preserve">1</w:t></w:r><w:r><w:t xml:space="preserve">Blessed are those,</w:t></w:r></w:p>')
    assert differences(tmp_path, python, rust) == []


def test_br_and_tab_are_characters_and_trailing_breaks_are_edge_white_space(tmp_path: Path) -> None:
    python = table("<w:p><w:r><w:t>that he can instruct him?</w:t><w:br/><w:br/></w:r></w:p>")
    rust = table('<w:p><w:r><w:t xml:space="preserve">that he can instruct him?</w:t></w:r></w:p>')
    assert differences(tmp_path, python, rust) == []
    assert differences(tmp_path, table("<w:p><w:r><w:t>a</w:t><w:br/><w:t>b</w:t></w:r></w:p>"), table('<w:p><w:r><w:t>a</w:t></w:r><w:r><w:br/></w:r><w:r><w:t>b</w:t></w:r></w:p>')) == []


def test_a_field_inside_a_run_equals_a_field_around_a_run(tmp_path: Path) -> None:
    python = '<w:p><w:r><w:tab/></w:r><w:r><w:rPr><w:color w:val="A9A9A9"/></w:rPr><w:fldSimple w:instr="PAGE"/></w:r></w:p>'
    rust = '<w:p><w:r><w:tab/></w:r><w:fldSimple w:instr="PAGE"><w:r><w:rPr><w:color w:val="A9A9A9"/></w:rPr><w:t>1</w:t></w:r></w:fldSimple></w:p>'
    assert differences(tmp_path, table("<w:p/>"), table("<w:p/>"), python, rust) == []
    other = '<w:p><w:r><w:tab/></w:r><w:fldSimple w:instr="NUMPAGES"><w:r><w:rPr><w:color w:val="A9A9A9"/></w:rPr><w:t>1</w:t></w:r></w:fldSimple></w:p>'
    assert differences(tmp_path, table("<w:p/>"), table("<w:p/>"), python, other) != []


def test_real_differences_are_found_with_a_path(tmp_path: Path) -> None:
    base = table('<w:p><w:pPr><w:keepNext/><w:keepLines/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>')
    assert differences(tmp_path, base, base) == []
    for changed in (
        table('<w:p><w:pPr><w:keepLines/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>'),  # a keep property missing
        table('<w:p><w:pPr><w:keepNext/><w:keepLines/></w:pPr><w:r><w:t>y</w:t></w:r></w:p>'),  # other text
        table('<w:p><w:pPr><w:keepNext/><w:keepLines/></w:pPr><w:r><w:rPr><w:i/></w:rPr><w:t>x</w:t></w:r></w:p>'),  # other run properties
        table('<w:p/><w:p><w:pPr><w:keepNext/><w:keepLines/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>'),  # a paragraph more
    ):
        found = differences(tmp_path, base, changed)
        assert found and found[0].startswith("body: /document"), found


def test_style_definitions_are_compared_and_the_theme_font_is_resolved(tmp_path: Path) -> None:
    other = STYLES.replace('<w:rFonts w:ascii="Cambria" w:hAnsi="Cambria"/>', '<w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/>')
    a = pdc.load_docx(docx(tmp_path / "a.docx", table("<w:p/>")))
    b = pdc.load_docx(docx(tmp_path / "b.docx", table("<w:p/>"), styles=other))
    found = pdc.compare(a, b)
    assert found and "defaults/body font" in found[0], found
    # python-docx's template says `asciiTheme="minorHAnsi"` and its theme says Cambria
    themed = STYLES.replace('w:ascii="Cambria" w:hAnsi="Cambria"', 'w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"')
    p = docx(tmp_path / "t.docx", table("<w:p/>"), styles=themed)
    with zipfile.ZipFile(p, "a") as z:
        z.writestr("word/theme/theme1.xml", '<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:themeElements><a:fontScheme><a:majorFont><a:latin typeface="Calibri"/></a:majorFont><a:minorFont><a:latin typeface="Cambria"/></a:minorFont></a:fontScheme></a:themeElements></a:theme>')
    assert pdc.compare(a, pdc.load_docx(p)) == []
