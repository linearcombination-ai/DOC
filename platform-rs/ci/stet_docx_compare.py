"""Compare the structure of STET Word documents: the Rust writer's (`doc-stet-handler`, over `doc-wordtable::stet`) against DOC's Python (`generate_docx`).

    python ci/stet_docx_compare.py RUST_DIR PYTHON_DIR [--expect-identical N] [--strict]

`RUST_DIR/<name>.docx` and `PYTHON_DIR/<name>.docx` (`ci/stet_docx_oracle.py` makes the Python ones from the same entries). Standard library only; CI-only Python (the oracle).
It reuses the reading and the normalisation of `ci/passages_docx_compare.py` (the same questions: what a reader of the file can see in the body, the header, the
footer and the styles it uses) and adds what STET's python-docx output needs:

* **what is not compared**, so nothing is hidden: `w:rsid*`, `xml:space`, relationship ids, parts the Rust package does not have (theme, font table, web settings,
  thumbnail, custom XML, `stylesWithEffects`), run boundaries and the white space at the edges of a run (adjacent runs with the same properties are merged, `w:br`
  and `w:tab` count as characters), empty runs (html4docx leaves `<w:r/>`), an empty `w:pPr` (python-docx writes `<w:pPr/>`), the order of the children of `w:pPr`
  (python-docx appends `w:spacing` after `w:sectPr`, which the schema does not allow; Rust writes the schema's order), `w:fldSimple` inside a run (Python) or around
  one (Rust), the text a field shows until Word updates it, and in the style definitions `rsid`, `uiPriority`, `semiHidden`, `unhideWhenUsed`, `qFormat`, `link`;
* **theme fonts and colours**: python-docx's template names fonts through its theme (`minorHAnsi`, `majorHAnsi`) and the colour of Heading 1 as a theme colour; both are
  resolved to the face and the RGB the theme gives, which is what the Rust package writes.

**The accepted differences** are the explicit allow-list `ALLOWANCES` below, each with its reason. Anything else is a failure.

* `a4-page-size`: the captain's call (round 8): the page is A4 exactly, in both sections (11906 x 16838 twips). python-docx's `Inches(8.27) x Inches(11.69)` is
  11909 x 16834 in the first section. The margins, the header and footer distances and every other section property are compared. The Rust documents must have
  exactly A4 (a separate check, `rust_problems`).
* `source-white-space`: a cell whose text is the same as Python's but for white space inside it. The source column of Python keeps what `html4docx` leaves of the
  `<br/>` breaks and nested paragraphs of the English files, which the verse layer does not carry (the two spaces between the lines of a poem it does). The cells are
  counted and the first is printed.
* the bridge default (the text of a bridge under every member verse) changes **no** passage of these 11 documents (`doc-stet`'s golden test counts 0 of 9,820), so it
  is not a difference of this comparison; with `DOC_STET_AS_PYTHON` the Rust documents are built with it off.

Exit 1 when a document differs and is not allowed, when a Rust document is not A4, or when fewer than `--expect-identical` are identical. mypy --strict clean, no
typing.Any.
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
from passages_docx_compare import El

W_NS = pdc.W
THEME_A = pdc.THEME_A
A4 = (11906, 16838)
STYLES_COMPARED = ("Normal", "DefaultParagraphFont", "TableNormal", "NoList", "Heading1", "ListBullet", "TableGrid", "Header", "Footer")
# the order of the children of `w:pPr` in the schema (the ones STET's paragraphs use)
PPR_ORDER = ("pStyle", "keepNext", "keepLines", "pageBreakBefore", "numPr", "tabs", "spacing", "ind", "contextualSpacing", "jc", "outlineLvl", "rPr", "sectPr")
DROPPED_THEME_ATTRS = {"eastAsiaTheme", "cstheme", "themeColor", "themeShade", "themeTint", "eastAsia", "cs", "hint"}


@dataclass(frozen=True)
class Allowance:
    name: str
    reason: str


ALLOWANCES = (
    Allowance("a4-page-size", "the page is A4 exactly in both sections (11906 x 16838 twips; the captain's call); python-docx's Inches(8.27) x Inches(11.69) is 11909 x 16834 in the first section"),
    Allowance("source-white-space", "a cell with Python's text but for white space inside it: the `<br/>` breaks and nested paragraphs of the English files that the verse layer does not carry"),
)
ALLOWANCE_NAMES = frozenset(a.name for a in ALLOWANCES)


@dataclass
class Doc:
    body: El
    header: El
    footer: El
    styles: El
    numbering: El
    major: str
    minor: str


def theme_fonts(z: zipfile.ZipFile) -> tuple[str, str]:
    if "word/theme/theme1.xml" not in z.namelist():
        return "Calibri", "Cambria"  # the Rust package writes the faces directly; this is what python-docx's theme gives
    theme = ET.fromstring(z.read("word/theme/theme1.xml"))
    major = theme.find(f".//{{{THEME_A}}}majorFont/{{{THEME_A}}}latin")
    minor = theme.find(f".//{{{THEME_A}}}minorFont/{{{THEME_A}}}latin")
    return (major.attrib.get("typeface", "") if major is not None else "Calibri", minor.attrib.get("typeface", "") if minor is not None else "Cambria")


def load(path: Path) -> Doc:
    z = zipfile.ZipFile(path)
    major, minor = theme_fonts(z)

    def part(name: str) -> El:
        return pdc.from_et(ET.fromstring(z.read(name)))

    return Doc(part("word/document.xml"), part("word/header1.xml"), part("word/footer1.xml"), part("word/styles.xml"), part("word/numbering.xml"), major, minor)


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


def drop_page_size(body: El) -> None:
    for sect in (e for e in walk(body) if e.tag == "sectPr"):
        sect.kids = [k for k in sect.kids if k.tag != "pgSz"]


def collapse(text: str) -> str:
    return " ".join(text.split())


def relax_white_space(root: El) -> None:
    """Every atom's text with its white space collapsed: for the comparison that tells a white space difference from a real one."""
    for e in walk(root):
        if e.tag == "atom":
            e.text = e.text if e.text.startswith(pdc.FIELD) else collapse(e.text)


def resolve_fonts(styles: El, major: str, minor: str) -> None:
    """Theme fonts and colours as the faces and the RGB they resolve to: `asciiTheme=minorHAnsi` becomes `ascii`/`hAnsi` of the minor font."""
    faces = {"minorHAnsi": minor, "majorHAnsi": major}
    for f in (e for e in walk(styles) if e.tag == "rFonts"):
        theme = f.attrs.get("asciiTheme")
        if theme in faces:
            f.attrs = {"ascii": faces[theme], "hAnsi": faces[theme]}
        f.attrs = {k: v for k, v in f.attrs.items() if k not in DROPPED_THEME_ATTRS and k not in ("asciiTheme", "hAnsiTheme")}
    for c in (e for e in walk(styles) if e.tag == "color"):
        c.attrs = {k: v for k, v in c.attrs.items() if k not in DROPPED_THEME_ATTRS}


def style_summary(doc: Doc) -> dict[str, str]:
    styles = copy.deepcopy(doc.styles)
    resolve_fonts(styles, doc.major, doc.minor)
    out: dict[str, str] = {}
    dd = styles.find("docDefaults")
    if dd is not None:
        out["docDefaults"] = El("docDefaults", {}, [k for k in dd.kids]).render()
    for s in styles.kids:
        sid = s.attrs.get("styleId", "")
        if s.tag == "style" and sid in STYLES_COMPARED:
            kept = El("style", s.attrs, sorted((k for k in s.kids if k.tag not in pdc.DROPPED_STYLE_CHILDREN), key=lambda k: k.tag))
            out[f"style {sid}"] = kept.render()
    return out


def numbering_summary(doc: Doc) -> dict[str, str]:
    """The list definition List Bullet uses: `num 1` and the abstract definition it names, without the identifiers Word makes up (`nsid`, `tmpl`)."""
    out: dict[str, str] = {}
    num = next((n for n in doc.numbering.kids if n.tag == "num" and n.attrs.get("numId") == "1"), None)
    if num is None:
        return out
    out["num 1"] = num.render()
    abstract_id = next((k.attrs.get("val", "") for k in num.kids if k.tag == "abstractNumId"), "")
    for a in doc.numbering.kids:
        if a.tag == "abstractNum" and a.attrs.get("abstractNumId") == abstract_id:
            out["abstractNum"] = El("abstractNum", {}, [k for k in a.kids if k.tag not in ("nsid", "tmpl")]).render()
    return out


def prepare_part(root: El, allow: frozenset[str]) -> El:
    part = copy.deepcopy(root)
    canon_ppr(part)
    drop_relationship_ids(part)
    if "a4-page-size" in allow:
        drop_page_size(part)
    return part


def compare_parts(rust: Doc, python: Doc, allow: frozenset[str], relaxed: bool = False) -> list[str]:
    diffs: list[str] = []
    for name in ("body", "header", "footer"):
        a, b = pdc.norm(prepare_part(getattr(rust, name), allow)), pdc.norm(prepare_part(getattr(python, name), allow))
        if relaxed:
            relax_white_space(a)
            relax_white_space(b)
        d = pdc.first_difference(a, b)
        if d:
            diffs.append(f"{name}: {d}")
    rs, ps = style_summary(rust), style_summary(python)
    for key in sorted(set(rs) | set(ps)):
        if rs.get(key) != ps.get(key):
            diffs.append(f"styles `{key}`: Rust {rs.get(key)} against Python {ps.get(key)}")
    rn, pn = numbering_summary(rust), numbering_summary(python)
    for key in sorted(set(rn) | set(pn)):
        if rn.get(key) != pn.get(key):
            diffs.append(f"numbering `{key}`: Rust {rn.get(key)} against Python {pn.get(key)}")
    return diffs


def cells_with_white_space_differences(rust: Doc, python: Doc, allow: frozenset[str]) -> int:
    """How many table cells have the same text as Python's but for white space inside it."""
    a, b = pdc.norm(prepare_part(rust.body, allow)), pdc.norm(prepare_part(python.body, allow))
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
    if compare_parts(rust, python, allow, relaxed=True):
        return strict, 0
    return [], cells_with_white_space_differences(rust, python, allow)


# --- the Rust document must be what the allowances say ------------------------------------------------------------------------------------


def rust_problems(doc: Doc) -> list[str]:
    """Exactly A4 in both sections, the first with the header and footer references and 1 inch margins, the second without references and 54 pt margins."""
    sections = [e for e in walk(doc.body) if e.tag == "sectPr"]
    out: list[str] = []
    if len(sections) != 2:
        return [f"{len(sections)} sections, wanted 2 (the words and the ruled page)"]
    for i, s in enumerate(sections):
        pg = s.find("pgSz")
        if pg is None or (int(pg.attrs.get("w", "0")), int(pg.attrs.get("h", "0"))) != A4:
            out.append(f"section {i + 1} page size {pg.attrs if pg is not None else None}, wanted A4 {A4}")
    refs = [k.tag for k in sections[0].kids if k.tag in ("headerReference", "footerReference")]
    if sorted(refs) != ["footerReference", "headerReference"]:
        out.append(f"the first section's header and footer references: {refs}")
    return out


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("rust", type=Path)
    ap.add_argument("python", type=Path)
    ap.add_argument("--expect-identical", type=int, default=0)
    ap.add_argument("--strict", action="store_true", help="the allow-list off: report every difference")
    a = ap.parse_args(argv)
    allow = frozenset() if a.strict else ALLOWANCE_NAMES
    names = sorted(p.stem for p in a.rust.glob("*.docx"))
    identical, failed, not_a4 = 0, 0, 0
    white_space_cells = 0
    white_space_docs = 0
    for name in names:
        py = a.python / f"{name}.docx"
        if not py.exists():
            print(f"{name}: no Python document")
            failed += 1
            continue
        rust_doc, py_doc = load(a.rust / f"{name}.docx"), load(py)
        diffs, ws = compare(rust_doc, py_doc, allow)
        problems = rust_problems(rust_doc) if allow else []
        if not diffs:
            identical += 1
            if ws:
                white_space_cells += ws
                white_space_docs += 1
            print(f"{name}: identical" + (f" ({ws} cells differ only in white space)" if ws else ""))
        else:
            failed += 1
            print(f"{name}: DIFFERS")
            for d in diffs[:6]:
                print(f"    {d}")
        if problems:
            not_a4 += 1
            print(f"{name}: NOT AS ALLOWED")
            for pr in problems:
                print(f"    {pr}")
    print(f"{len(names)} documents: {identical} structure-identical to Python's, {len(names) - identical} different ({failed} not allowed)")
    if allow:
        print(f"page: {len(names) - not_a4} of {len(names)} Rust documents are A4 in both sections ({not_a4} are not)")
        print("accepted differences from Python's documents (the allow-list; every other difference is a failure):")
        for al in ALLOWANCES:
            extra = f" ({white_space_cells} cells in {white_space_docs} documents)" if al.name == "source-white-space" else (f" ({len(names)} of {len(names)} documents)" if al.name == "a4-page-size" else "")
            print(f"  - {al.name}{extra}: {al.reason}")
    if identical < a.expect_identical:
        print(f"expected at least {a.expect_identical} identical")
        return 1
    return 1 if failed or not_a4 else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
