"""Compare the CONTENT of STET Word documents: the Rust writer's (`doc-stet-handler`, over `doc-wordtable::stet`, DOC's look) against DOC's Python (`generate_docx`, the
python-docx look).

    python ci/stet_docx_compare.py RUST_DIR PYTHON_DIR [--expect-identical N] [--strict]

`RUST_DIR/<name>.docx` and `PYTHON_DIR/<name>.docx` (`ci/stet_docx_oracle.py` makes the Python ones from the same entries). Standard library only; CI-only Python (the oracle).
It reuses the reading and the normalisation of `ci/passages_docx_compare.py`.

Since stage 7 the Rust documents have **DOC's look**, so the look is not compared; the **content** is: the text and its order, the paragraph kinds (word heading, definition
paragraph, list item), the bold, italic and not-bold runs (keyword runs, badges, marked-up verses), the tables (one per word, three columns, the header
row that repeats, the reference row and the text row, the rows that cannot split, the centred checkbox cell), double line spacing, the list numbering and the two sections.

**What is not compared**, so nothing is hidden: `w:rsid*`, `xml:space`, relationship ids, parts the Rust package does not have (theme, web settings, ...), run boundaries and the
white space at the edges of a run (adjacent runs with the same properties are merged, `w:br` and `w:tab` count as characters), empty runs, an empty `w:pPr`, the order of the
children of `w:pPr`, `w:fldSimple` inside a run (Python) or around one (Rust), the text a field shows until Word updates it.

**The accepted differences** are the explicit allow-list `ALLOWANCES` below, each with its reason. Anything else is a failure. They are the look the captain asked for (round 9),
the fonts of non-Latin scripts and the white space of the source column. `rust_problems` checks the Rust side of each allowance: exactly A4 with 1 inch margins in both sections,
the table placed with its cell text on the margin, the styles the body names exist, the Header and Footer stops are the margins' and the font table names a face for every
non-Latin script the text holds.

The bridge default and the bullet styles default change **no** passage of these 11 documents: the bridge flag changes none of the 9,820 passages (`doc-stet`'s golden test counts
0), and the bullet flag acts on the reading of a source file, while these documents are made from Python's own parsed entries. With `DOC_STET_AS_PYTHON` the Rust documents are
built with both flags off.

Exit 1 when a document differs and is not allowed, when a Rust document does not look as the allowances say, or when fewer than `--expect-identical` are identical. mypy --strict
clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import copy
import sys
import zipfile
from dataclasses import dataclass
from pathlib import Path
from xml.etree import ElementTree as ET

import passages_docx_compare as pdc
import text_allowances as txt
from passages_docx_compare import El

A4 = (11906, 16838)
MARGIN = 1440
TEXT_WIDTH = A4[0] - 2 * MARGIN
CELL_MARGIN = 108
# the order of the children of `w:pPr` in the schema (the ones STET's paragraphs use)
PPR_ORDER = ("pStyle", "keepNext", "keepLines", "pageBreakBefore", "numPr", "tabs", "bidi", "spacing", "ind", "contextualSpacing", "jc", "outlineLvl", "rPr", "sectPr")
# run properties that only carry the font of a non-Latin script (Rust) and have no counterpart in Python's runs
SCRIPT_RPR = frozenset({"rFonts", "lang", "rtl", "bCs", "iCs", "szCs"})
WORD_HEADING_STYLES = {"Heading1": "Heading", "Heading2": "Heading"}
# the scripts whose text needs a font of its own: (first, last) code point
NON_LATIN = ((0x0590, 0x08FF), (0x0900, 0x0DFF), (0x0E00, 0x109F), (0x10A0, 0x10FF), (0x1200, 0x139F), (0x1780, 0x17FF), (0x3040, 0x30FF), (0x3400, 0x4DBF), (0x4E00, 0x9FFF), (0xAC00, 0xD7AF))


@dataclass(frozen=True)
class Allowance:
    name: str
    reason: str


ALLOWANCES: tuple[Allowance, ...] = (
    Allowance("page-setup", "the page is A4 exactly with DOC's 1 inch margins in both sections (the captain's calls, rounds 6 and 9); Python's is A4 (8.27 x 11.69 in, 3 twips wider and 4 shorter) with 1 inch margins on the words and 0.75 inch on the ruled page"),
    Allowance("column-widths", "the table is the text column of DOC's page and a cell margin each side, not Python's 6.77 inches; its first two columns are equal and the third (status and OK) is 10 % of it, or wider when a header word of its language does not fit 10 % (round 10: 'Status' broke after 'Statu' at 10 %; the width is measured per language, `header_fit`). Widths are not compared; `rust_problems` checks them"),
    Allowance("table-placement", "the table is as wide as its grid, left aligned, its outline one cell margin outside the text column so the cell text starts on the margin like the heading (round 9: flush left); Python centres a table wider than the text column"),
    Allowance("heading-style", "the word's heading is DOC's Heading 2 (left aligned, bold, black); Python's is the template's Heading 1 (blue 14 pt)"),
    Allowance("paragraph-spacing", "the space before and after a paragraph is DOC's look (the style's, a word's heading has more space above it); Python's `reduce_spacing_around_tables` and its 10 pt after are not applied. Line spacing (double) is compared"),
    Allowance("header-footer-look", "the header and footer say what Python's say (the phrase and the languages; the page number and the generated-on time) in the Passages document's paragraphs and styles: DOC's text colour (no grey), the Footer style's centre and right stops at half and all of the text column (Python's are EMU written as twips); only their text, tabs and field are compared"),
    Allowance("styles", "the styles are DOC's look (Noto Sans 12 pt, 4 pt after) plus Table Grid; Python's are the python-docx template's (Cambria, Heading 1, 10 pt after). The style ids the body uses are compared, not their definitions"),
    Allowance("script-fonts", "a run of non-Latin text names a face Word has for it (`w:rFonts`, `w:lang`, `w:rtl` and the complex-script twins of bold, italic and size); Python names none, and Gujarati and the other scripts showed as empty boxes in Word on Windows"),
    Allowance("source-white-space", "a cell with Python's text but for white space inside it: the `<br/>` breaks and nested paragraphs of the English files that the verse layer does not carry"),
)
ALLOWANCES = ALLOWANCES + (
    Allowance("no-text-line", f"a verse cell with no text holds one quiet line, 9 pt grey italic, \"{pdc.NO_TEXT_LINE}\", in place of Python's empty paragraph; only that exact run is dropped from the Rust side (the paragraph and its properties are compared); a document whose cells all have text has none"),
)
ALLOWANCE_NAMES = frozenset(a.name for a in ALLOWANCES)


@dataclass
class Doc:
    body: El
    header: El
    footer: El
    styles: El
    numbering: El
    settings: El
    fonts: El | None


def has_rtl_markup(doc: Doc) -> bool:
    """Whether the document has a right-to-left table (`w:bidiVisual`) and a right-to-left paragraph (`w:bidi`) in its body."""
    tags = {e.tag for e in pdc.walk(doc.body)}
    return "bidiVisual" in tags and "bidi" in tags


def load(path: Path) -> Doc:
    z = zipfile.ZipFile(path)

    def part(name: str) -> El:
        return pdc.from_et(ET.fromstring(z.read(name)))

    names = z.namelist()
    fonts = part("word/fontTable.xml") if "word/fontTable.xml" in names else None
    settings = part("word/settings.xml") if "word/settings.xml" in names else El("settings")
    return Doc(part("word/document.xml"), part("word/header1.xml"), part("word/footer1.xml"), part("word/styles.xml"), part("word/numbering.xml"), settings, fonts)


# --- normalisation -------------------------------------------------------------------------------------------------------------------------


def walk(el: El) -> list[El]:
    return pdc.walk(el)


def canon_ppr(root: El) -> None:
    """Every `w:pPr` with its children in schema order, and no empty one."""
    for p in (e for e in walk(root) if e.tag == "p"):
        for ppr in (k for k in p.kids if k.tag == "pPr"):
            ppr.kids = sorted(ppr.kids, key=lambda k: PPR_ORDER.index(k.tag) if k.tag in PPR_ORDER else len(PPR_ORDER))
        p.kids = [k for k in p.kids if not (k.tag == "pPr" and not k.kids and not k.attrs)]


def drop_relationship_ids(body: El) -> None:
    """The ids of the header and footer relationships are names of the package's own parts (`rId9` against `rIdF1`); what they point at is the header and the footer
    part, which are compared on their own."""
    for ref in (e for e in walk(body) if e.tag in ("headerReference", "footerReference")):
        ref.attrs = {k: v for k, v in ref.attrs.items() if k != "id"}


def drop_page_setup(body: El) -> None:
    for sect in (e for e in walk(body) if e.tag == "sectPr"):
        sect.kids = [k for k in sect.kids if k.tag not in ("pgSz", "pgMar")]
    # the ruled line's right tab is the text width of the page (9026 on DOC's A4, 9746 on Python's 0.75 inch margins): a page measure like the margins
    for tab in (e for e in walk(body) if e.tag == "tab" and e.attrs.get("leader") == "underscore"):
        tab.attrs.pop("pos", None)


def drop_table_placement(body: El) -> None:
    for pr in (e for e in walk(body) if e.tag == "tblPr"):
        pr.kids = [k for k in pr.kids if k.tag not in ("tblW", "jc", "tblInd")]


def map_heading_style(body: El) -> None:
    for st in (e for e in walk(body) if e.tag == "pStyle"):
        st.attrs["val"] = WORD_HEADING_STYLES.get(st.attrs.get("val", ""), st.attrs.get("val", ""))


def drop_paragraph_spacing(body: El) -> None:
    """`before` and `after` of every `w:spacing` (the look's); `line` stays (double line spacing is content)."""
    for sp in (e for e in walk(body) if e.tag == "spacing"):
        sp.attrs = {k: v for k, v in sp.attrs.items() if k not in ("before", "after")}
    for ppr in (e for e in walk(body) if e.tag == "pPr"):
        ppr.kids = [k for k in ppr.kids if not (k.tag == "spacing" and not k.attrs)]


def drop_script_fonts(root: El) -> None:
    for rpr in (e for e in walk(root) if e.tag == "rPr"):
        rpr.kids = [k for k in rpr.kids if k.tag not in SCRIPT_RPR]
    for r in (e for e in walk(root) if e.tag == "r"):
        r.kids = [k for k in r.kids if not (k.tag == "rPr" and not k.kids and not k.attrs)]


def text_only(part: El) -> El:
    """A header or a footer as its paragraphs' text, tabs and fields only."""
    out = El(part.tag)
    for p in (e for e in walk(part) if e.tag == "p"):
        out.kids.append(El("p", {}, [El("atom", {}, [], "".join(t for _, t in pdc.atoms(p)))]))
    return out


def collapse(text: str) -> str:
    return " ".join(text.split())


def relax_white_space(root: El) -> None:
    """Every atom's text with its white space collapsed: for the comparison that tells a white space difference from a real one."""
    for e in walk(root):
        if e.tag == "atom":
            e.text = e.text if e.text.startswith(pdc.FIELD) else collapse(e.text)


def prepare_body(root: El, allow: frozenset[str]) -> El:
    part = copy.deepcopy(root)
    drop_relationship_ids(part)
    if "page-setup" in allow:
        drop_page_setup(part)
    if "table-placement" in allow:
        drop_table_placement(part)
    if "heading-style" in allow:
        map_heading_style(part)
    if "paragraph-spacing" in allow:
        drop_paragraph_spacing(part)
    if "script-fonts" in allow:
        drop_script_fonts(part)
    if "column-widths" in allow:
        drop_widths(part)
    # the fence first: it reads `w:bidi`, which the markup allowance then drops (as `passages_docx_compare.prepare` orders them)
    if pdc.RTL_PAREN_FENCE.name in allow:
        pdc.drop_rtl_paren_fence(part)
    if pdc.RTL_MARKUP.name in allow:
        pdc.drop_rtl_markup(part)
    if "no-text-line" in allow:
        drop_no_text_line(part)
    canon_ppr(part)
    return part


def drop_no_text_line(part: El) -> None:
    """The quiet line of a verse cell with no text (exactly `NO_TEXT_LINE`, italic, grey 767676, 9 pt): its runs go, the paragraph stays, as Python's empty one."""
    for p in (e for e in walk(part) if e.tag == "p"):
        at = pdc.atoms(p)
        if len(at) == 1 and at[0][1] == pdc.NO_TEXT_LINE and "<i/>" in at[0][0] and 'val="767676"' in at[0][0] and '<sz val="18"/>' in at[0][0]:
            p.kids = [k for k in p.kids if k.tag == "pPr"]


def drop_widths(part: El) -> None:
    """The widths of the grid columns and cells (checked on the Rust side by `rust_problems`; the third column is as wide as its header needs)."""
    for e in walk(part):
        if e.tag in ("gridCol", "tcW") and "w" in e.attrs:
            e.attrs["w"] = "0"


def prepare_chrome(root: El, allow: frozenset[str]) -> El:
    part = copy.deepcopy(root)
    if "header-footer-look" in allow:
        return text_only(part)
    drop_script_fonts(part)
    # the fence first: it reads `w:bidi`, which the markup allowance then drops (as `passages_docx_compare.prepare` orders them)
    if pdc.RTL_PAREN_FENCE.name in allow:
        pdc.drop_rtl_paren_fence(part)
    if pdc.RTL_MARKUP.name in allow:
        pdc.drop_rtl_markup(part)
    canon_ppr(part)
    return part


def used_paragraph_styles(doc: Doc) -> set[str]:
    return {e.attrs.get("val", "") for e in walk(doc.body) if e.tag == "pStyle"}


def compare_parts(rust: Doc, python: Doc, allow: frozenset[str], relaxed: bool = False) -> list[str]:
    diffs: list[str] = []
    pairs = (("body", prepare_body(rust.body, allow), prepare_body(python.body, allow)), ("header", prepare_chrome(rust.header, allow), prepare_chrome(python.header, allow)), ("footer", prepare_chrome(rust.footer, allow), prepare_chrome(python.footer, allow)))
    for name, ra, pa in pairs:
        a, b = pdc.norm(ra), pdc.norm(pa)
        if name == "body":
            txt.apply(a, b, allow)
        if relaxed:
            relax_white_space(a)
            relax_white_space(b)
        d = pdc.first_difference(a, b)
        if d:
            diffs.append(f"{name}: {d}")
    if "styles" not in allow:
        diffs.append("styles: not comparable without the `styles` allowance (the looks differ)")
    return diffs


def text_counts(rust: Doc, python: Doc, allow: frozenset[str]) -> txt.TextCounts:
    """What the text allowances of `text_allowances.py` explained in this pair (cells per allowance)."""
    return txt.apply(pdc.norm(prepare_body(rust.body, allow)), pdc.norm(prepare_body(python.body, allow)), allow)


def cells_with_white_space_differences(rust: Doc, python: Doc, allow: frozenset[str]) -> int:
    """How many table cells have the same text as Python's but for white space inside it."""
    a, b = pdc.norm(prepare_body(rust.body, allow)), pdc.norm(prepare_body(python.body, allow))
    count = 0
    for ta, tb in zip((e for e in walk(a) if e.tag == "tc"), (e for e in walk(b) if e.tag == "tc")):
        if ta.render() != tb.render():
            count += 1
    return count


def compare(rust: Doc, python: Doc, allow: frozenset[str] = frozenset()) -> tuple[list[str], int]:
    """The differences that remain after the allowances, and the number of cells that differ only in white space (allowed with `source-white-space`)."""
    strict = compare_parts(rust, python, allow)
    if not strict or "source-white-space" not in allow:
        return strict, 0
    relaxed = compare_parts(rust, python, allow, relaxed=True)
    if relaxed:
        # not only white space: say what differs once white space is set aside
        return [*strict[:1], *("beyond white space: " + d for d in relaxed)], 0
    return [], cells_with_white_space_differences(rust, python, allow)


# --- the Rust document must be what the allowances say ------------------------------------------------------------------------------------


def attr_int(el: El | None, name: str) -> int | None:
    if el is None or name not in el.attrs:
        return None
    try:
        return int(el.attrs[name])
    except ValueError:
        return None


def style_el(doc: Doc, style_id: str) -> El | None:
    return next((e for e in doc.styles.kids if e.tag == "style" and e.attrs.get("styleId") == style_id), None)


def style_tabs(doc: Doc, style_id: str) -> list[tuple[str, int]]:
    st = style_el(doc, style_id)
    ppr = st.find("pPr") if st is not None else None
    tabs = ppr.find("tabs") if ppr is not None else None
    return [(t.attrs.get("val", ""), int(t.attrs.get("pos", "0"))) for t in (tabs.kids if tabs is not None else []) if t.tag == "tab"]


def has_non_latin(text: str) -> bool:
    return any(lo <= ord(c) <= hi for c in text for lo, hi in NON_LATIN)


def rust_problems(doc: Doc) -> list[str]:
    """What the allowances promise of the Rust document: A4 with 1 inch margins in both sections (the first with the header and footer references), the table placed with
    its cell text on the margin, the styles the body names declared (and Table Grid with its six single borders), the Header and Footer stops the margins', no stop of
    its own in the footer, and a font table that names a face for every non-Latin script the text holds."""
    out: list[str] = []
    sections = [e for e in walk(doc.body) if e.tag == "sectPr"]
    if len(sections) != 2:
        return [f"{len(sections)} sections, wanted 2 (the words and the ruled page)"]
    for i, s in enumerate(sections):
        pg, mar = s.find("pgSz"), s.find("pgMar")
        if pg is None or (attr_int(pg, "w"), attr_int(pg, "h")) != A4:
            out.append(f"section {i + 1} page size {pg.attrs if pg is not None else None}, wanted A4 {A4}")
        if mar is None or any(attr_int(mar, side) != MARGIN for side in ("top", "right", "bottom", "left")):
            out.append(f"section {i + 1} margins {mar.attrs if mar is not None else None}, wanted {MARGIN} twips all round")
    refs = [k.tag for k in sections[0].kids if k.tag in ("headerReference", "footerReference")]
    if sorted(refs) != ["footerReference", "headerReference"]:
        out.append(f"the first section's header and footer references: {refs}")
    for tbl in (e for e in walk(doc.body) if e.tag == "tbl"):
        pr = tbl.find("tblPr")
        ind = pr.find("tblInd") if pr is not None else None
        grid = tbl.find("tblGrid")
        total = sum(int(c.attrs.get("w", "0")) for c in (grid.kids if grid is not None else []))
        if attr_int(ind, "w") != -CELL_MARGIN or total != TEXT_WIDTH + 2 * CELL_MARGIN or (pr is not None and pr.find("jc") is not None):
            out.append(f"a table is not placed with its cell text on the margin: indent {ind.attrs if ind is not None else None}, grid {total} (wanted -{CELL_MARGIN} and {TEXT_WIDTH + 2 * CELL_MARGIN}, left aligned)")
            break
        cols = [int(c.attrs.get("w", "0")) for c in (grid.kids if grid is not None else []) if c.tag == "gridCol"]
        if len(cols) == 3 and (abs(cols[0] - cols[1]) > 1 or cols[2] < 924 or cols[2] > 1800):
            out.append(f"a table's columns {cols}: the first two must be equal and the third between 924 and 1800 twips")
            break
    declared = {e.attrs.get("styleId", "") for e in doc.styles.kids if e.tag == "style"}
    missing = sorted(used_paragraph_styles(doc) - declared)
    if missing:
        out.append(f"styles the body names but the package does not declare: {missing}")
    grid_style = style_el(doc, "TableGrid")
    borders = [e for e in walk(grid_style) if e.tag in ("top", "left", "bottom", "right", "insideH", "insideV") and e.attrs.get("val") == "single"] if grid_style is not None else []
    if len(borders) != 6:
        out.append(f"Table Grid has {len(borders)} single borders, wanted 6")
    for sid in ("Header", "Footer"):
        if style_tabs(doc, sid) != [("center", TEXT_WIDTH // 2), ("right", TEXT_WIDTH)]:
            out.append(f"{sid} style stops {style_tabs(doc, sid)}, wanted centre {TEXT_WIDTH // 2} and right {TEXT_WIDTH}")
    footer_tabs = [t for t in walk(doc.footer) if t.tag == "tab" and "pos" in t.attrs]
    if footer_tabs:
        out.append(f"the footer paragraph has stops of its own: {[t.attrs for t in footer_tabs]}")
    compat = [e for e in walk(doc.settings) if e.tag == "compatSetting" and e.attrs.get("name") == "compatibilityMode"]
    if not compat or compat[0].attrs.get("val") != "15":
        out.append("the settings do not set compatibility mode 15 (the table's left edge depends on it)")
    text = "".join(t.text for t in walk(doc.body) if t.tag == "t")
    if has_non_latin(text):
        faces = {e.attrs.get("name", "") for e in walk(doc.fonts)} if doc.fonts is not None else set()
        used = {f.attrs.get(k, "") for f in walk(doc.body) if f.tag == "rFonts" for k in ("cs", "eastAsia")}
        if not faces or not (used - {""}) <= faces:
            out.append(f"non-Latin text with no font table entry for the faces it names ({sorted(used - faces)})")
    return out


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("rust", type=Path)
    ap.add_argument("python", type=Path)
    ap.add_argument("--expect-identical", type=int, default=0)
    ap.add_argument("--strict", action="store_true", help="the allow-list off: report every difference")
    ap.add_argument("--rtl-markup", action="store_true", help="the documents are right-to-left variants: `w:bidi` and `w:bidiVisual` are allowed (and required) on the Rust side; without it any is a difference")
    ap.add_argument(
        "--text-allowances",
        action="store_true",
        help="the Rust documents are made with the product default (the corrected text flags): the named text allowances of `text_allowances.py` apply, each counted in cells; "
        "without it the text must be Python's (the as_built pin)",
    )
    a = ap.parse_args(argv)
    allow = frozenset() if a.strict else ALLOWANCE_NAMES
    if a.rtl_markup:
        allow = allow | {pdc.RTL_MARKUP.name, pdc.RTL_PAREN_FENCE.name}
    if a.text_allowances:
        allow = allow | txt.TEXT_ALLOWANCE_NAMES
    names = sorted(p.stem for p in a.rust.glob("*.docx"))
    identical, failed, not_as_allowed = 0, 0, 0
    white_space_cells = 0
    white_space_docs = 0
    text_total = txt.TextCounts()
    cells_total = 0
    for name in names:
        py = a.python / f"{name}.docx"
        if not py.exists():
            print(f"{name}: no Python document")
            failed += 1
            continue
        rust_doc, py_doc = load(a.rust / f"{name}.docx"), load(py)
        diffs, ws = compare(rust_doc, py_doc, allow)
        if a.text_allowances:
            tc = text_counts(rust_doc, py_doc, allow)
            text_total.differing += tc.differing
            cells_total += sum(1 for e in walk(rust_doc.body) if e.tag == "tc")
            for k, v in tc.cells.items():
                text_total.cells[k] = text_total.cells.get(k, 0) + v
            if tc.differing:
                print(f"{name}: {tc.differing} cells differ in text as allowed: {dict(sorted(tc.cells.items()))}")
        if a.rtl_markup and not has_rtl_markup(rust_doc):
            diffs.append("no right-to-left markup (`w:bidiVisual` and `w:bidi`) in a document of an `--rtl-markup` run: it is a left-to-right document")
        problems = rust_problems(rust_doc) if allow else []
        if not diffs:
            identical += 1
            if ws:
                white_space_cells += ws
                white_space_docs += 1
            print(f"{name}: identical in content" + (f" ({ws} cells differ only in white space)" if ws else ""))
        else:
            failed += 1
            print(f"{name}: DIFFERS")
            for d in diffs[:6]:
                print(f"    {d}")
        if problems:
            not_as_allowed += 1
            print(f"{name}: NOT AS ALLOWED")
            for pr in problems:
                print(f"    {pr}")
    print(f"{len(names)} documents: {identical} identical to Python's in content, {len(names) - identical} different ({failed} not allowed)")
    if allow:
        print(f"look: {len(names) - not_as_allowed} of {len(names)} Rust documents are as the allowances say ({not_as_allowed} are not)")
        print("accepted differences from Python's documents (the allow-list; every other difference is a failure):")
        for al in (*ALLOWANCES, *((pdc.RTL_MARKUP, pdc.RTL_PAREN_FENCE) if a.rtl_markup else ())):
            extra = f" ({white_space_cells} cells in {white_space_docs} documents)" if al.name == "source-white-space" else (f" ({len(names)} of {len(names)} documents)" if al.name != "script-fonts" else "")
            print(f"  - {al.name}{extra}: {al.reason}")
    if a.text_allowances:
        for line in txt.report(cells_total, text_total):
            print(line)
    if identical < a.expect_identical:
        print(f"expected at least {a.expect_identical} identical")
        return 1
    return 1 if failed or not_as_allowed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
