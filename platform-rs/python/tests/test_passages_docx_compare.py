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


# --- the look allow-list (stage 3b) ------------------------------------------------------------------------------------------------------------

LOOK = pdc.load_look()
ALL = pdc.ALLOWANCE_NAMES


def sect(w: int, h: int, m: int, hf: int) -> str:
    return f'<w:pgSz w:w="{w}" w:h="{h}"/><w:pgMar w:top="{m}" w:right="{m}" w:bottom="{m}" w:left="{m}" w:header="{hf}" w:footer="{hf}" w:gutter="0"/>'


def doc_with(path: Path, *, grid: tuple[int, ...], page: str, footer: str, styles: str, verse: str = '<w:rPr><w:vertAlign w:val="superscript"/></w:rPr>') -> Path:
    cells = "".join(f'<w:tc><w:tcPr><w:tcW w:w="{w}" w:type="dxa"/></w:tcPr><w:p><w:r>{verse}<w:t>1</w:t></w:r><w:r><w:t>Text</w:t></w:r></w:p></w:tc>' for w in grid)
    body = f'<w:tbl><w:tblGrid>{"".join(f"<w:gridCol w:w=\"{w}\"/>" for w in grid)}</w:tblGrid><w:tr>{cells}</w:tr></w:tbl>'
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("word/document.xml", f'<w:document {NS}><w:body>{body}<w:sectPr>{page}</w:sectPr></w:body></w:document>')
        z.writestr("word/header1.xml", f"<w:hdr {NS}><w:p/></w:hdr>")
        z.writestr("word/footer1.xml", f"<w:ftr {NS}>{footer}</w:ftr>")
        z.writestr("word/styles.xml", styles)
    return path


def styles_of(font: str, sz: int, after: int, line: int, tabs: str, spacing: str = "") -> str:
    return (
        f'<w:styles {NS}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}"/><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr></w:rPrDefault>'
        f'<w:pPrDefault><w:pPr><w:spacing w:after="{after}" w:line="{line}" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>'
        f'<w:style w:type="paragraph" w:styleId="Header"><w:name w:val="header"/><w:pPr>{tabs}{spacing}</w:pPr></w:style>'
        f'<w:style w:type="paragraph" w:styleId="Footer"><w:name w:val="footer"/><w:pPr>{tabs}{spacing}</w:pPr></w:style></w:styles>'
    )


FOOTER_RUNS = '<w:r><w:tab/></w:r><w:fldSimple w:instr="PAGE"><w:r><w:t>1</w:t></w:r></w:fldSimple><w:r><w:tab/></w:r><w:r><w:t>Generated on 2026-12-02 09:30:00</w:t></w:r>'
U = LOOK.usable
LOOK_TABS = "<w:tabs>" + "".join(f'<w:tab w:val="{a}" w:pos="{p}"/>' for a, p in LOOK.tabs["Footer"]) + "</w:tabs>"


def rust_like(path: Path, *, font: str | None = None, footer_ppr: str = "") -> Path:
    return doc_with(
        path,
        grid=(U // 2, U - U // 2),
        page=sect(LOOK.width, LOOK.height, LOOK.top, LOOK.header),
        footer=f'<w:p><w:pPr><w:pStyle w:val="Footer"/>{footer_ppr}</w:pPr>{FOOTER_RUNS}</w:p>',
        styles=styles_of(font or LOOK.font, LOOK.size_half_points, LOOK.after, LOOK.line, LOOK_TABS),
        verse='<w:rPr><w:rStyle w:val="VerseNumber"/></w:rPr>',
    )


GREY_FOOTER_RUNS = FOOTER_RUNS.replace("<w:r><w:t>Generated", '<w:r><w:rPr><w:color w:val="A9A9A9"/></w:rPr><w:t>Generated')


def python_like(path: Path) -> Path:
    tabs = '<w:tabs><w:tab w:val="center" w:pos="4680"/><w:tab w:val="right" w:pos="9360"/></w:tabs>'
    own = '<w:tabs><w:tab w:val="center" w:pos="4873"/><w:tab w:val="right" w:pos="9746"/></w:tabs>'
    return doc_with(
        path,
        grid=(4873, 4873),
        page=sect(11906, 16838, 1080, 720),
        footer=f'<w:p><w:pPr><w:pStyle w:val="Footer"/>{own}</w:pPr>{GREY_FOOTER_RUNS}</w:p>',
        styles=styles_of("Cambria", 22, 200, 276, tabs, '<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>'),
    )


def test_every_look_difference_is_reported_without_the_allow_list_and_none_with_it(tmp_path: Path) -> None:
    rust, py = pdc.load_docx(rust_like(tmp_path / "r.docx")), pdc.load_docx(python_like(tmp_path / "p.docx"))
    strict = pdc.compare(rust, py)
    assert strict and any(d.startswith("body:") for d in strict) and any("defaults/body font" in d for d in strict), strict
    assert pdc.compare(rust, py, ALL) == []
    # each allowance is needed: take one away and its difference shows
    # (script-fonts is needed only by a document with a non-Latin run: the Arabic one of the corpus, checked by the comparison itself)
    assert sorted(pdc.allowances_used(rust, py)) == sorted(ALL - {"script-fonts", "no-text-line"})


def test_the_allow_list_does_not_hide_the_table_or_the_keep_together_properties(tmp_path: Path) -> None:
    py = pdc.load_docx(python_like(tmp_path / "p.docx"))
    rust_doc = rust_like(tmp_path / "r.docx")
    with zipfile.ZipFile(rust_doc) as z:
        parts = {n: z.read(n) for n in z.namelist()}
    changes = (
        ("<w:p><w:r>", "<w:p><w:pPr><w:keepNext/></w:pPr><w:r>"),  # a keep property that Python does not have
        ("Text", "Other"),  # other text
        ("<w:tr>", "<w:tr><w:trPr><w:cantSplit/></w:trPr>"),  # cantSplit
        (f'<w:gridCol w:w="{U // 2}"/>', '<w:gridCol w:w="3000"/>'),  # other proportions (the first column only)
    )
    for old, new in changes:
        with zipfile.ZipFile(tmp_path / "c.docx", "w") as z:
            for n, b in parts.items():
                z.writestr(n, b.decode().replace(old, new, 1 if old != "Text" else -1) if n == "word/document.xml" else b)
        found = pdc.compare(pdc.load_docx(tmp_path / "c.docx"), py, ALL)
        assert found and found[0].startswith("body: /document"), found


def test_a_rust_document_that_has_doc_looks_values_has_no_look_problem(tmp_path: Path) -> None:
    assert pdc.rust_look_problems(pdc.load_docx(rust_like(tmp_path / "r.docx")), LOOK) == []
    stops, items = pdc.footer_layout(pdc.load_docx(rust_like(tmp_path / "r2.docx")))
    assert stops == [("center", U // 2), ("right", U)] and items == ["tab", "field:PAGE", "tab", "text:Generated on 2026-12-02 09:30:00"]


def test_the_footer_defect_python_has_is_a_look_problem_on_the_rust_side(tmp_path: Path) -> None:
    # the stage 3 footer: the paragraph adds a second centre and right stop to the style's, so the time lands on a centre stop beside the number
    own = '<w:tabs><w:tab w:val="center" w:pos="4873"/><w:tab w:val="right" w:pos="9746"/></w:tabs>'
    problems = pdc.rust_look_problems(pdc.load_docx(rust_like(tmp_path / "r.docx", footer_ppr=own)), LOOK)
    assert len(problems) == 1 and problems[0].startswith("footer tab stops"), problems
    py_stops, _ = pdc.footer_layout(pdc.load_docx(python_like(tmp_path / "p.docx")))
    assert py_stops == [("center", 4680), ("center", 4873), ("right", 9360), ("right", 9746)]
    # a `clear` takes the style's stop away: the effective stops are what counts
    clear = f'<w:tabs><w:tab w:val="clear" w:pos="{U // 2}"/><w:tab w:val="clear" w:pos="{U}"/><w:tab w:val="center" w:pos="4873"/><w:tab w:val="right" w:pos="9746"/></w:tabs>'
    stops, _ = pdc.footer_layout(pdc.load_docx(rust_like(tmp_path / "r3.docx", footer_ppr=clear)))
    assert stops == [("center", 4873), ("right", 9746)]


def test_wrong_font_page_or_widths_are_look_problems(tmp_path: Path) -> None:
    assert any("body font" in p for p in pdc.rust_look_problems(pdc.load_docx(rust_like(tmp_path / "a.docx", font="Cambria")), LOOK))
    # the old Letter page, and A4 columns of Python's 54 pt margins
    a4 = doc_with(tmp_path / "b.docx", grid=(4873, 4873), page=sect(12240, 15840, 1440, 720), footer=f'<w:p><w:pPr><w:pStyle w:val="Footer"/></w:pPr>{FOOTER_RUNS}</w:p>', styles=styles_of(LOOK.font, LOOK.size_half_points, LOOK.after, LOOK.line, LOOK_TABS))
    found = pdc.rust_look_problems(pdc.load_docx(a4), LOOK)
    assert any(p.startswith("page size") for p in found) and any("columns are" in p for p in found), found


def test_grey_chrome_in_the_rust_document_is_a_look_problem(tmp_path: Path) -> None:
    # the captain's call after the second Word check: header, page number and time take DOC's text colour, no grey of their own
    grey = tmp_path / "g.docx"
    rust = rust_like(tmp_path / "r.docx")
    with zipfile.ZipFile(rust) as z:
        parts = {n: z.read(n) for n in z.namelist()}
    with zipfile.ZipFile(grey, "w") as z:
        for n, b in parts.items():
            z.writestr(n, b.decode().replace("<w:r><w:t>Generated", '<w:r><w:rPr><w:color w:val="A9A9A9"/></w:rPr><w:t>Generated') if n == "word/footer1.xml" else b)
    problems = pdc.rust_look_problems(pdc.load_docx(grey), LOOK)
    assert len(problems) == 1 and problems[0].startswith("the footer sets a colour"), problems


# --- the planner's page (stage 5) --------------------------------------------------------------------------------------------------------------


def row(trpr: str, paragraph_props: str) -> str:
    return f"<w:tbl><w:tblGrid><w:gridCol w:w=\"4513\"/></w:tblGrid><w:tr><w:trPr>{trpr}</w:trPr><w:tc><w:p><w:pPr>{paragraph_props}</w:pPr><w:r><w:t>x</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"


def test_keep_together_page_allowance_drops_only_cant_split_and_page_break_before(tmp_path: Path) -> None:
    kt = frozenset({pdc.KEEP_TOGETHER_PAGE.name})
    python = row("<w:cantSplit/>", "<w:keepNext/><w:keepLines/>")
    rust = row("", "<w:pageBreakBefore/><w:keepNext/><w:keepLines/>")
    a = pdc.load_docx(docx(tmp_path / "a.docx", rust))
    b = pdc.load_docx(docx(tmp_path / "b.docx", python))
    assert pdc.compare(a, b) != [], "without the allowance the planner's two properties are compared"
    assert pdc.compare(a, b, kt) == []
    # the other keep-together properties are still compared, with the allowance on
    other = pdc.load_docx(docx(tmp_path / "c.docx", row("<w:cantSplit/>", "<w:keepLines/>")))
    assert pdc.compare(a, other, kt) != []
    # and the allowance is only for the documents named in PAGE_PLANNED
    assert pdc.PAGE_PLANNED == frozenset({"f7_nt_survey"})
    assert pdc.KEEP_TOGETHER_PAGE.name not in pdc.ALLOWANCE_NAMES


def test_rtl_markup_allowance_drops_only_bidi_and_bidi_visual_and_is_off_by_default(tmp_path: Path) -> None:
    rtl = frozenset({pdc.RTL_MARKUP.name})
    python = '<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid><w:gridCol w:w="4873"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="4873" w:type="dxa"/></w:tcPr><w:p><w:pPr><w:keepNext/></w:pPr><w:r><w:t>x</w:t></w:r></w:p></w:tc></w:tr></w:tbl>'
    rust = python.replace("<w:tblPr>", "<w:tblPr><w:bidiVisual/>").replace("<w:keepNext/>", "<w:keepNext/><w:bidi/>")
    plain = python.replace("<w:p><w:pPr><w:keepNext/></w:pPr>", "<w:p>")
    a = pdc.load_docx(docx(tmp_path / "a.docx", rust))
    b = pdc.load_docx(docx(tmp_path / "b.docx", python))
    assert pdc.has_rtl_markup(a) and not pdc.has_rtl_markup(b)
    assert pdc.compare(a, b) != [], "without the allowance (the left-to-right run) any bidi markup is a difference"
    assert pdc.compare(a, b, pdc.ALLOWANCE_NAMES) != []
    assert pdc.compare(a, b, rtl) == []
    # a paragraph that lost another property, or text, is still found, and a bidi paragraph that is a block of its own leaves no empty pPr behind
    other = pdc.load_docx(docx(tmp_path / "c.docx", rust.replace("<w:keepNext/>", "")))
    assert pdc.compare(other, b, rtl) != []
    only_bidi = pdc.load_docx(docx(tmp_path / "d.docx", rust.replace("<w:keepNext/>", "")))
    assert pdc.compare(only_bidi, pdc.load_docx(docx(tmp_path / "e.docx", plain)), rtl) == []
    assert pdc.RTL_MARKUP.name not in pdc.ALLOWANCE_NAMES

def test_the_rtl_verse_number_allowance_drops_only_w_rtl_and_the_two_marks_of_a_number_run_in_a_bidi_paragraph(tmp_path: Path) -> None:
    allow = pdc.ALLOWANCE_NAMES | {pdc.RTL_MARKUP.name, pdc.RTL_VERSE_NUMBER.name}
    mark = "\u200f"

    def cell(ppr: str, num_rpr: str, num: str, after: str = "Alkitab") -> str:
        return table(f'<w:p><w:pPr><w:keepLines/>{ppr}</w:pPr><w:r>{num_rpr}<w:t>{num}</w:t></w:r><w:r><w:t>{after}</w:t></w:r></w:p>')

    python = cell("", '<w:rPr><w:vertAlign w:val="superscript"/></w:rPr>', "5")
    style = '<w:rStyle w:val="VerseNumber"/>'
    rust = cell("<w:bidi/>", f"<w:rPr>{style}<w:rtl/></w:rPr>", f"{mark}5{mark}")
    py_doc = pdc.load_docx(docx(tmp_path / "py.docx", python))

    def run(name: str, body: str) -> tuple[list[str], list[str]]:
        d = pdc.load_docx(docx(tmp_path / name, body))
        return pdc.compare(d, py_doc, allow), [m for part in (d.body, d.header, d.footer) for m in pdc.rtl_verse_number_problems(part)]

    assert run("ok.docx", rust) == ([], []), "exactly the fix: no difference, no problem"
    assert pdc.rtl_verse_number_problems(pdc.load_docx(docx(tmp_path / "x.docx", python)).body) == [], "Python's own document has none of it"
    # off by default: without the allowance both the property and the marks are differences (the left-to-right run, the Bible-style compare without the flag)
    d = pdc.load_docx(docx(tmp_path / "off.docx", rust))
    assert pdc.compare(d, py_doc, allow - {pdc.RTL_VERSE_NUMBER.name}) != []
    assert pdc.RTL_VERSE_NUMBER.name not in pdc.ALLOWANCE_NAMES
    # a number that lost the fix in a bidi paragraph is a problem (the other allowances would have hidden a missing w:rtl)
    for name, body in {
        "no_rtl.docx": cell("<w:bidi/>", f"<w:rPr>{style}</w:rPr>", f"{mark}5{mark}"),
        "no_marks.docx": cell("<w:bidi/>", f"<w:rPr>{style}<w:rtl/></w:rPr>", "5"),
        "one_mark.docx": cell("<w:bidi/>", f"<w:rPr>{style}<w:rtl/></w:rPr>", f"{mark}5"),
    }.items():
        diffs, problems = run(name, body)
        assert problems, name
    # the fix in the wrong place: a left-to-right paragraph, a mark in another run, a mark inside the number
    for name, body in {
        "ltr_marks.docx": cell("", f"<w:rPr>{style}</w:rPr>", f"{mark}5{mark}"),
        "ltr_rtl.docx": cell("", f"<w:rPr>{style}<w:rtl/></w:rPr>", "5"),
        "other_run.docx": cell("<w:bidi/>", f"<w:rPr>{style}<w:rtl/></w:rPr>", f"{mark}5{mark}", f"Alk{mark}itab"),
        "inside.docx": cell("<w:bidi/>", f"<w:rPr>{style}<w:rtl/></w:rPr>", f"{mark}5{mark}6{mark}"),
    }.items():
        diffs, problems = run(name, body)
        assert diffs or problems, name
        assert problems or "ltr" in name, name
    # nothing else is loosened: another run property, other text, or a different number are still differences
    for name, body in {
        "bold.docx": cell("<w:bidi/>", f"<w:rPr>{style}<w:b/><w:rtl/></w:rPr>", f"{mark}5{mark}"),
        "number.docx": cell("<w:bidi/>", f"<w:rPr>{style}<w:rtl/></w:rPr>", f"{mark}6{mark}"),
        "text.docx": cell("<w:bidi/>", f"<w:rPr>{style}<w:rtl/></w:rPr>", f"{mark}5{mark}", "Alkitabs"),
    }.items():
        assert run(name, body)[0] != [], name


def test_the_no_text_line_of_an_empty_cell_is_an_allowed_difference_and_nothing_else_is(tmp_path: Path) -> None:
    ref = '<w:p><w:pPr><w:keepNext/><w:keepLines/></w:pPr><w:r><w:t>Jude 1:3</w:t></w:r></w:p>'
    ref_last = '<w:p><w:pPr><w:keepLines/></w:pPr><w:r><w:t>Jude 1:3</w:t></w:r></w:p>'

    def line(text: str, color: str = "767676") -> str:
        return f'<w:p><w:pPr><w:keepLines/></w:pPr><w:r><w:rPr><w:i/><w:color w:val="{color}"/><w:sz w:val="18"/></w:rPr><w:t>{text}</w:t></w:r></w:p>'

    python = docx(tmp_path / "py.docx", table(ref_last))
    rust = docx(tmp_path / "rs.docx", table(ref + line(pdc.NO_TEXT_LINE)))
    r, p = pdc.load_docx(rust), pdc.load_docx(python)
    assert pdc.compare(r, p, pdc.ALLOWANCE_NAMES) == []
    assert pdc.compare(r, p, frozenset()), "without the allowance the line is a difference"
    # another sentence, another colour, or text where Python has none: still differences
    for body in (ref + line("Something else."), ref + line(pdc.NO_TEXT_LINE, "FF0000")):
        assert pdc.compare(pdc.load_docx(docx(tmp_path / "x.docx", table(body))), p, pdc.ALLOWANCE_NAMES)


def test_a_number_whose_text_starts_with_a_parenthesis_keeps_its_closing_mark_for_the_verse_number_check(tmp_path: Path) -> None:
    """The `rtl-paren-fence` allowance drops a mark in front of `(`; it is not allowed to drop the closing mark of a verse number that is followed by a run starting with `(` (f7_nt_survey)."""
    mark = "‏"
    style = '<w:rStyle w:val="VerseNumber"/>'

    def doc(num: str) -> pdc.Doc:
        body = table(f'<w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr>{style}<w:rtl/></w:rPr><w:t>{num}</w:t></w:r><w:r><w:t>(Alkitab)</w:t></w:r></w:p>')
        return pdc.load_docx(docx(tmp_path / f"n{len(num)}.docx", body))

    allow = frozenset({pdc.RTL_PAREN_FENCE.name})

    def problems(d: pdc.Doc) -> list[str]:
        return [m for part in (d.body, d.header, d.footer) for m in pdc.rtl_verse_number_problems(pdc.unfenced(part, allow))]

    assert problems(doc(f"{mark}6{mark}")) == []
    assert problems(doc(f"{mark}6")) != [], "a number that really lacks its closing mark is still a problem"
