"""Tests of `ci/stet_docx_compare.py`: what the allow-list lets through (the look of DOC: page, table placement, heading style, spacing, header and footer, script fonts, white
space inside a source cell, a relationship id) and that anything else in the content is a difference; and what `rust_problems` demands of the Rust document. mypy --strict
clean, no typing.Any."""

from __future__ import annotations

import sys
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent.parent / "ci"))
import passages_docx_compare as pdc  # noqa: E402
import stet_docx_compare as sdc  # noqa: E402

NS = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
NUMBERING = f'<w:numbering {NS}><w:abstractNum w:abstractNumId="8"><w:nsid w:val="1"/><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="8"/></w:num></w:numbering>'
TEXT_STOPS = '<w:tabs><w:tab w:val="center" w:pos="4513"/><w:tab w:val="right" w:pos="9026"/></w:tabs>'
BORDERS = "".join(f'<w:{side} w:val="single"/>' for side in ("top", "left", "bottom", "right", "insideH", "insideV"))
RUST_STYLES = (
    f'<w:styles {NS}><w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/></w:style><w:style w:type="paragraph" w:styleId="ListBullet"><w:name w:val="List Bullet"/></w:style>'
    f'<w:style w:type="paragraph" w:styleId="Header"><w:pPr>{TEXT_STOPS}</w:pPr></w:style><w:style w:type="paragraph" w:styleId="Footer"><w:pPr>{TEXT_STOPS}</w:pPr></w:style>'
    f'<w:style w:type="table" w:styleId="TableGrid"><w:tblPr><w:tblBorders>{BORDERS}</w:tblBorders></w:tblPr></w:style></w:styles>'
)
PY_STYLES = f'<w:styles {NS}><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/></w:style></w:styles>'
SETTINGS = f'<w:settings {NS}><w:compat><w:compatSetting w:name="compatibilityMode" w:val="15"/></w:compat></w:settings>'
RUST_SECT = (
    '<w:sectPr><w:headerReference w:type="default" r:id="rIdH1"/><w:footerReference w:type="default" r:id="rIdF1"/><w:pgSz w:w="11906" w:h="16838"/>'
    '<w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr>'
)
RUST_LAST = '<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr>'


def rust_body(cell_text: str, run_props: str = "") -> str:
    return (
        '<w:p><w:pPr><w:pStyle w:val="Heading2"/><w:spacing w:before="360"/></w:pPr><w:r><w:t>Abba</w:t></w:r></w:p>'
        '<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/><w:tblW w:w="9242" w:type="dxa"/><w:tblInd w:w="-108" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>'
        '<w:tblGrid><w:gridCol w:w="4159"/><w:gridCol w:w="4159"/><w:gridCol w:w="924"/></w:tblGrid>'
        f'<w:tr><w:tc><w:tcPr><w:tcW w:w="4159" w:type="dxa"/></w:tcPr><w:p><w:r>{run_props}<w:t xml:space="preserve">{cell_text}</w:t></w:r></w:p></w:tc>'
        '<w:tc><w:tcPr><w:tcW w:w="4159" w:type="dxa"/></w:tcPr><w:p/></w:tc><w:tc><w:tcPr><w:tcW w:w="924" w:type="dxa"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl>'
        f'<w:p><w:pPr>{RUST_SECT}</w:pPr></w:p>{RUST_LAST}'
    )


def py_body(cell_text: str) -> str:
    return (
        '<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Abba</w:t></w:r></w:p>'
        '<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/><w:tblW w:w="0" w:type="auto"/><w:jc w:val="center"/><w:tblLayout w:type="fixed"/></w:tblPr>'
        '<w:tblGrid><w:gridCol w:w="4387"/><w:gridCol w:w="4387"/><w:gridCol w:w="975"/></w:tblGrid>'
        f'<w:tr><w:tc><w:tcPr><w:tcW w:w="4387" w:type="dxa"/></w:tcPr><w:p><w:r><w:t xml:space="preserve">{cell_text}</w:t></w:r></w:p></w:tc>'
        '<w:tc><w:tcPr><w:tcW w:w="4387" w:type="dxa"/></w:tcPr><w:p/></w:tc><w:tc><w:tcPr><w:tcW w:w="975" w:type="dxa"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl>'
        '<w:p><w:pPr><w:spacing w:before="0"/><w:sectPr><w:headerReference w:type="default" r:id="rId9"/><w:footerReference w:type="default" r:id="rId8"/><w:pgSz w:w="11909" w:h="16834"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:pPr></w:p>'
        '<w:sectPr><w:pgSz w:w="11909" w:h="16834"/><w:pgMar w:top="1080" w:right="1080" w:bottom="1080" w:left="1080" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr>'
    )


RUST_HEADER = f'<w:hdr {NS}><w:p><w:pPr><w:pStyle w:val="Header"/></w:pPr></w:p><w:p><w:pPr><w:tabs><w:tab w:val="clear" w:pos="4513"/></w:tabs></w:pPr><w:r><w:t>STET</w:t></w:r><w:r><w:tab/></w:r><w:r><w:t>EN/ES</w:t></w:r></w:p></w:hdr>'
PY_HEADER = f'<w:hdr {NS}><w:p/><w:p><w:pPr><w:tabs><w:tab w:val="right" w:pos="8212"/></w:tabs></w:pPr><w:r><w:rPr><w:color w:val="A9A9A9"/></w:rPr><w:t>STET</w:t></w:r><w:r><w:tab/></w:r><w:r><w:t>EN/ES</w:t></w:r></w:p></w:hdr>'
RUST_FOOTER = f'<w:ftr {NS}><w:p><w:pPr><w:pStyle w:val="Footer"/></w:pPr><w:r><w:tab/></w:r><w:fldSimple w:instr="PAGE"><w:r><w:t>1</w:t></w:r></w:fldSimple><w:r><w:tab/></w:r><w:r><w:t>Generated on x</w:t></w:r></w:p></w:ftr>'
PY_FOOTER = f'<w:ftr {NS}><w:p><w:pPr><w:tabs><w:tab w:val="center" w:pos="3095307"/></w:tabs></w:pPr><w:r><w:tab/></w:r><w:fldSimple w:instr="PAGE"><w:r><w:t>1</w:t></w:r></w:fldSimple><w:r><w:tab/></w:r><w:r><w:rPr><w:color w:val="A9A9A9"/></w:rPr><w:t>Generated on x</w:t></w:r></w:p></w:ftr>'


def make(path: Path, body: str, header: str, footer: str, styles: str, fonts: str | None = None) -> Path:
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("word/document.xml", f"<w:document {NS}><w:body>{body}</w:body></w:document>")
        z.writestr("word/header1.xml", header)
        z.writestr("word/footer1.xml", footer)
        z.writestr("word/styles.xml", styles)
        z.writestr("word/numbering.xml", NUMBERING)
        z.writestr("word/settings.xml", SETTINGS)
        if fonts is not None:
            z.writestr("word/fontTable.xml", fonts)
    return path


def pair(tmp: Path, rust_cell: str, py_cell: str, run_props: str = "", allow: frozenset[str] = sdc.ALLOWANCE_NAMES, fonts: str | None = None) -> tuple[list[str], int]:
    a = sdc.load(make(tmp / "rust.docx", rust_body(rust_cell, run_props), RUST_HEADER, RUST_FOOTER, RUST_STYLES, fonts))
    b = sdc.load(make(tmp / "python.docx", py_body(py_cell), PY_HEADER, PY_FOOTER, PY_STYLES))
    return sdc.compare(a, b, allow)


def test_the_look_of_doc_is_allowed_and_nothing_else_is(tmp_path: Path) -> None:
    diffs, ws = pair(tmp_path, "a", "a")
    assert diffs == [] and ws == 0
    strict, _ = pair(tmp_path, "a", "a", allow=frozenset())
    assert strict, "with no allowance the look differences are reported"


def test_a_different_word_is_a_difference_and_white_space_inside_a_source_cell_is_allowed_and_counted(tmp_path: Path) -> None:
    diffs, _ = pair(tmp_path, "one  two", "one two\n\nthree")
    assert diffs, "a word more is a difference"
    diffs, ws = pair(tmp_path, "one  two", "one \n\n two")
    assert diffs == [] and ws == 1


def test_the_font_of_a_non_latin_script_is_allowed_on_the_rust_side(tmp_path: Path) -> None:
    props = '<w:rPr><w:rFonts w:cs="Nirmala UI"/><w:b/><w:bCs/><w:lang w:bidi="gu-IN"/></w:rPr>'
    diffs, _ = pair(tmp_path, "ગુજરાતી", "ગુજરાતી", run_props=props.replace("<w:b/><w:bCs/>", ""))
    assert diffs == []
    diffs, _ = pair(tmp_path, "ગુજરાતી", "ગુજરાતી", run_props=props)
    assert diffs, "a bold the Python run does not have is a difference (only the Cs twin and the font are allowed)"


def test_the_rust_document_must_be_a4_with_inch_margins_placed_flush_and_have_what_it_names(tmp_path: Path) -> None:
    good = sdc.load(make(tmp_path / "rust.docx", rust_body("a"), RUST_HEADER, RUST_FOOTER, RUST_STYLES))
    assert sdc.rust_problems(good) == []
    wrong_page = rust_body("a").replace('w:w="11906" w:h="16838"', 'w:w="11909" w:h="16834"', 1)
    problems = sdc.rust_problems(sdc.load(make(tmp_path / "wrong.docx", wrong_page, RUST_HEADER, RUST_FOOTER, RUST_STYLES)))
    assert len(problems) == 1 and "section 1" in problems[0]
    centred = rust_body("a").replace('<w:tblInd w:w="-108" w:type="dxa"/>', '<w:jc w:val="center"/>')
    assert any("cell text on the margin" in p for p in sdc.rust_problems(sdc.load(make(tmp_path / "c.docx", centred, RUST_HEADER, RUST_FOOTER, RUST_STYLES))))
    own_stop = RUST_FOOTER.replace("<w:pStyle", '<w:tabs><w:tab w:val="center" w:pos="3095307"/></w:tabs><w:pStyle')
    assert any("stops of its own" in p for p in sdc.rust_problems(sdc.load(make(tmp_path / "f.docx", rust_body("a"), RUST_HEADER, own_stop, RUST_STYLES))))
    gujarati = rust_body("ગુજરાતી", '<w:rPr><w:rFonts w:cs="Nirmala UI"/></w:rPr>')
    assert any("font table" in p for p in sdc.rust_problems(sdc.load(make(tmp_path / "g.docx", gujarati, RUST_HEADER, RUST_FOOTER, RUST_STYLES))))
    table = f'<w:fonts {NS}><w:font w:name="Nirmala UI"/></w:fonts>'
    assert sdc.rust_problems(sdc.load(make(tmp_path / "g2.docx", gujarati, RUST_HEADER, RUST_FOOTER, RUST_STYLES, table))) == []


def test_a_wider_status_column_is_allowed_and_unequal_reference_columns_are_not(tmp_path: Path) -> None:
    wide = rust_body("a").replace('w:gridCol w:w="4159"', 'w:gridCol w:w="4086"').replace('w:gridCol w:w="924"', 'w:gridCol w:w="1070"')
    assert sdc.rust_problems(sdc.load(make(tmp_path / "wide.docx", wide, RUST_HEADER, RUST_FOOTER, RUST_STYLES))) == []
    diffs, _ = pair(tmp_path, "a", "a")
    assert diffs == []
    unequal = rust_body("a").replace('<w:gridCol w:w="4159"/><w:gridCol w:w="4159"/>', '<w:gridCol w:w="3000"/><w:gridCol w:w="5318"/>')
    assert any("first two must be equal" in p for p in sdc.rust_problems(sdc.load(make(tmp_path / "u.docx", unequal, RUST_HEADER, RUST_FOOTER, RUST_STYLES))))


def test_rtl_markup_is_a_difference_unless_the_rtl_allowance_is_on_and_then_only_it_is_allowed(tmp_path: Path) -> None:
    rtl = sdc.ALLOWANCE_NAMES | {pdc.RTL_MARKUP.name}
    rust = rust_body("a").replace('<w:tblStyle w:val="TableGrid"/>', '<w:tblStyle w:val="TableGrid"/><w:bidiVisual/>').replace(
        '<w:p><w:r><w:t xml:space="preserve">a</w:t></w:r></w:p>', '<w:p><w:pPr><w:bidi/></w:pPr><w:r><w:t xml:space="preserve">a</w:t></w:r></w:p>'
    )
    a = sdc.load(make(tmp_path / "rust.docx", rust, RUST_HEADER.replace("<w:tabs>", "<w:bidi/><w:tabs>"), RUST_FOOTER, RUST_STYLES))
    b = sdc.load(make(tmp_path / "python.docx", py_body("a"), PY_HEADER, PY_FOOTER, PY_STYLES))
    assert sdc.has_rtl_markup(a) and not sdc.has_rtl_markup(b)
    assert sdc.compare(a, b, sdc.ALLOWANCE_NAMES)[0] != [], "the left-to-right run: any bidi markup is a difference"
    assert sdc.compare(a, b, rtl)[0] == []
    # a different word is still found with the allowance on
    c = sdc.load(make(tmp_path / "other.docx", rust.replace(">a<", ">b<"), RUST_HEADER, RUST_FOOTER, RUST_STYLES))
    assert sdc.compare(c, b, rtl)[0] != []


def test_the_text_allowances_explain_the_product_defaults_text_and_nothing_else(tmp_path: Path) -> None:
    import text_allowances as txt  # noqa: PLC0415

    with_text = sdc.ALLOWANCE_NAMES | txt.TEXT_ALLOWANCE_NAMES
    # the verses of a range: Python prints the last one only, the product all of them (accumulate_verses)
    diffs, _ = pair(tmp_path, "alpha six seven", "seven", allow=with_text)
    assert diffs == []
    diffs, _ = pair(tmp_path, "alpha six seven", "seven")
    assert diffs, "without `--text-allowances` the text must be Python's"
    # white space (spaced_flat_text, tight words and notes) is the text-white-space allowance
    diffs, _ = pair(tmp_path, "alpha beta", "alphabeta", allow=with_text)
    assert diffs == []
    # a heading python nested in the verse: the Rust side has less
    diffs, _ = pair(tmp_path, "alpha", "alpha A heading", allow=with_text)
    assert diffs == []
    # changed text is never explained
    diffs, _ = pair(tmp_path, "gamma", "alpha", allow=with_text)
    assert diffs


def test_the_fence_of_an_occurrence_badge_is_dropped_before_the_bidi_markup_it_reads(tmp_path: Path) -> None:
    """The `rtl-paren-fence` allowance reads `w:bidi`, so it has to run before `rtl-markup` drops it and before `script-fonts` drops the run's `w:rtl`: a badge run (`w:rtl`, a mark on each side of ` (1/3)`) in a bidi paragraph then compares as Python's `(1/3)`."""
    mark = "‏"
    body = (
        f'<w:body {NS}><w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:b/></w:rPr><w:t>Romans 8:15</w:t></w:r>'
        f'<w:r><w:rPr><w:b/><w:i/><w:rtl/></w:rPr><w:t xml:space="preserve">{mark} (1/3){mark}</w:t></w:r></w:p></w:body>'
    )
    allow = frozenset({pdc.RTL_MARKUP.name, pdc.RTL_PAREN_FENCE.name, "script-fonts"})
    part = sdc.prepare_body(pdc.from_et(ET.fromstring(body)), allow)
    text = "".join(t for p in (e for e in pdc.walk(part) if e.tag == "p") for _, t in pdc.atoms(p))
    assert mark not in text and text.endswith("(1/3)"), text
