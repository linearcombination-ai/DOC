"""Compare the structure of Passages Word documents: the Rust writer's (`doc-passages-handler`, over `doc-wordtable`) against DOC's Python (`generate_docx`).

    python ci/passages_docx_compare.py RUST_DIR PYTHON_DIR [--python-dumps] [--expect-identical N] [--allow NAME,...] [--strict]

`RUST_DIR/<name>.docx` and `PYTHON_DIR/<name>.docx` (or, with `--python-dumps`, `PYTHON_DIR/<name>.json.gz`: the canonical dumps of the core experiment's
`docx_dump.py`, the same documents made by the same Python on the same inputs). Standard library only; CI-only Python (the oracle).

"Structure" is everything a reader of the file can see in the body, the header and the footer: the table and its grid, every row, cell and paragraph with its
properties, every run with its properties and its text, the section; and the definitions of the styles the document uses and its defaults. What is **not**
compared is what legitimately differs between two writers or two runs, and is listed so nothing is hidden:

* `w:rsid*` attributes, `xml:space`, `mc:Ignorable`, relationship ids (the part a header or footer reference points to is compared by its content, not its id);
* parts the Rust package does not have (theme, font table, web settings, thumbnail, custom XML, `stylesWithEffects`): python-docx's template carries them; the
  styles it uses are compared (below), and the body font is resolved through the theme (Cambria);
* **run boundaries and edge white space**: adjacent runs with the same properties are merged, `w:br` and `w:tab` count as the characters `\\n` and `\\t`, and
  the white space at the edges of a run's text is dropped (the Rust job carries text without the spaces `html4docx` keeps at the edges of a paragraph; the
  writer puts one back before a verse number, which this comparison cannot see);
* `w:fldSimple`: Python puts it inside a `w:r` (not where the schema allows it), Rust writes it as a child of `w:p` around the run; both are compared as
  "a PAGE field with these run properties", the text it shows until Word updates it is ignored;
* in the style definitions: `rsid`, `uiPriority`, `semiHidden`, `unhideWhenUsed`, `qFormat`, `link`, and the order of a style's children (python-docx writes
  `basedOn` before `name`).

**The look (stage 3b).** The captain's call: Passages takes DOC's look (`doc-look`), so fonts, sizes, page, the verse-number style and the footer's tab stops
now differ from Python's *on purpose*. Those differences are the explicit allow-list `ALLOWANCES` below, each with its reason; nothing else is allowed to differ,
so the table, the keep-together properties (`cantSplit`, `pageBreakBefore`, `keepNext`, `keepLines`), the paragraphs, the runs and the reference styles stay
proven identical. An allowance is not a blanket: the Rust side must have exactly what DOC's look says (read from `crates/doc-look/tests/golden/look.json`, the
golden CI proves equal to the Rust table), and the footer must have the page number on the centre stop and the time on the right one; a Rust document that does
not fails the comparison as a look problem. `--strict` switches the allow-list off (every difference is then reported, as in stage 3).

Exit 1 when a document differs and is not in `--allow`, when a Rust document does not have DOC's look, or when fewer than `--expect-identical` are identical.
mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import copy
import gzip
import json
import re
import sys
import zipfile
from dataclasses import dataclass, field
from pathlib import Path
from xml.etree import ElementTree as ET

import text_allowances as ta

W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
THEME_A = "http://schemas.openxmlformats.org/drawingml/2006/main"
DROPPED_ATTRS = {"space", "Ignorable"}
DROPPED_STYLE_CHILDREN = {"rsid", "uiPriority", "semiHidden", "unhideWhenUsed", "qFormat", "link"}
FIELD = "\x00field:"
LOOK_GOLDEN = Path(__file__).resolve().parent.parent / "crates" / "doc-look" / "tests" / "golden" / "look.json"
TWIPS_PER_INCH = 1440
STYLES_COMPARED = ("Normal", "DefaultParagraphFont", "TableNormal", "NoList", "Header", "Footer", "AvailableReference", "UnavailableReference")


@dataclass
class El:
    tag: str
    attrs: dict[str, str] = field(default_factory=dict)
    kids: list[El] = field(default_factory=list)
    text: str = ""

    def find(self, tag: str) -> El | None:
        return next((k for k in self.kids if k.tag == tag), None)

    def render(self) -> str:
        a = "".join(f' {k}="{v}"' for k, v in sorted(self.attrs.items()))
        inner = "".join(k.render() for k in self.kids) + self.text
        return f"<{self.tag}{a}>{inner}</{self.tag}>" if (self.kids or self.text) else f"<{self.tag}{a}/>"


def local(name: str) -> str:
    return name.split("}", 1)[1] if name.startswith("{") else name


def from_et(el: ET.Element) -> El:
    attrs = {local(k): v for k, v in el.attrib.items() if not local(k).startswith("rsid") and local(k) not in DROPPED_ATTRS}
    kids = [from_et(c) for c in el if isinstance(c.tag, str)]
    return El(local(el.tag), attrs, kids, "" if kids else (el.text or ""))


def from_dump(node: list[object]) -> El:
    """The experiment's `docx_dump.canon`: `[tag, {attrs}, children-or-text]`."""
    tag, attrs = node[0], node[1]
    assert isinstance(tag, str) and isinstance(attrs, dict)
    clean = {str(k): str(v) for k, v in attrs.items() if not str(k).startswith("rsid") and str(k) not in DROPPED_ATTRS}
    if len(node) < 3:
        return El(tag, clean)
    rest = node[2]
    if isinstance(rest, str):
        return El(tag, clean, [], rest)
    assert isinstance(rest, list)
    return El(tag, clean, [from_dump(k) for k in rest if isinstance(k, list)])


# --- normalisation -------------------------------------------------------------------------------------------------------------------------------


def rpr_key(r: El) -> str:
    pr = r.find("rPr")
    return pr.render() if pr is not None else ""


def atoms(p: El) -> list[tuple[str, str]]:
    """A paragraph's content as (run properties, text) with the runs merged, `w:br`/`w:tab` as characters and a field as a marker."""
    out: list[tuple[str, str]] = []

    def add(key: str, text: str) -> None:
        if out and out[-1][0] == key and not text.startswith(FIELD) and not out[-1][1].startswith(FIELD):
            out[-1] = (key, out[-1][1] + text)
            return
        out.append((key, text))

    for item in p.kids:
        if item.tag == "pPr":
            continue
        if item.tag == "fldSimple":
            inner = next((k for k in item.kids if k.tag == "r"), El("r"))
            add(rpr_key(inner), FIELD + item.attrs.get("instr", ""))
            continue
        for k in item.kids:
            if k.tag == "t":
                add(rpr_key(item), k.text)
            elif k.tag == "tab":
                add(rpr_key(item), "\t")
            elif k.tag == "br":
                add(rpr_key(item), "\n")
            elif k.tag == "fldSimple":
                add(rpr_key(item), FIELD + k.attrs.get("instr", ""))
    merged = [(k, t if t.startswith(FIELD) else t.strip()) for k, t in out]
    return [(k, t) for k, t in merged if t]


def norm(el: El) -> El:
    """The element with its paragraphs reduced to (properties, atoms) and relationship ids dropped."""
    if el.tag == "p":
        ppr = el.find("pPr")
        kids = [El("pPr", ppr.attrs, ppr.kids)] if ppr is not None else []
        kids += [El("atom", {"rpr": k}, [], t) for k, t in atoms(el)]
        return El("p", {}, kids)
    attrs = {k: v for k, v in el.attrs.items() if not (el.tag in ("headerReference", "footerReference") and k == "id")}
    return El(el.tag, attrs, [norm(k) for k in el.kids], el.text)


def first_difference(a: El, b: El, path: str = "") -> str | None:
    here = f"{path}/{a.tag}"
    if a.tag != b.tag:
        return f"{here}: <{a.tag}> against <{b.tag}>"
    if a.attrs != b.attrs:
        return f"{here}: attributes {a.attrs} against {b.attrs}"
    if a.text != b.text:
        return f"{here}: text {a.text!r} against {b.text!r}"
    for i, (x, y) in enumerate(zip(a.kids, b.kids)):
        d = first_difference(x, y, f"{here}[{i}]")
        if d:
            return d
    if len(a.kids) != len(b.kids):
        longer = a if len(a.kids) > len(b.kids) else b
        extra = longer.kids[min(len(a.kids), len(b.kids))]
        return f"{here}: {len(a.kids)} children against {len(b.kids)} (first extra: {extra.render()[:160]})"
    return None


# --- the allow-list: what differs from Python's document on purpose (the look of DOC, stage 3b) -----------------------------------------------------


@dataclass(frozen=True)
class Allowance:
    name: str
    reason: str


ALLOWANCES: tuple[Allowance, ...] = (
    Allowance("page-setup", "the margins are DOC's (doc-look, Proposed DOC format.docx: 1 inch all round, header and footer 0.5 inch) on an A4 page; Python's Passages page is A4 with 54 pt margins"),
    Allowance("column-widths", "the columns share the usable width of DOC's page (A4 less 2 inches of margins), not Python's (A4 less 108 pt); the proportions (50/50, or one column) are the planner's and are compared"),
    Allowance("body-font-and-size", "the body font and size are DOC's (Noto Sans 12 pt, doc-look); Python's are python-docx's template (Cambria 11 pt)"),
    Allowance("paragraph-defaults", "the paragraph defaults are DOC's (4 pt after, single spacing); Python's are the template's (10 pt after, 1.15)"),
    Allowance("header-footer-styles", "the Header and Footer styles are DOC's look (its tab stops and spacing, 12 pt Noto Sans); Python's are the template's"),
    Allowance("header-footer-colour", "the header text, the page number and the footer time carry no colour of their own, so they take DOC's text colour (DOC's own header and footer: no grey chrome); Python colours them grey A9A9A9"),
    Allowance("verse-number-style", "a verse number is a run of DOC's VerseNumber character style (superscript, doc-look); Python writes direct superscript formatting"),
    Allowance("script-fonts", "a run of a complex or East Asian script (Arabic, Gujarati, Thai, Han, ...) names a font that has the script and its language (cs or eastAsia font, `w:lang bidi`, `w:rtl` for right-to-left), so it shows in Word; "
              "Python's run has none of these and shows empty boxes where the default font lacks the script (stage 7)"),
    Allowance("footer-tab-stops", "the footer paragraph has no tab stops of its own: the Footer style's centre and right stops are the page number's and the time's (Python's paragraph "
              "adds a second pair at A4 positions, and the time lands on a centre stop next to the number: the defect fixed in stage 3b); the stops are checked on their own"),
)
NO_TEXT_LINE = "No text is available for this passage."
ALLOWANCES = ALLOWANCES + (
    Allowance("no-text-line", f"a cell of an available passage with no text carries one quiet line, 9 pt grey italic, \"{NO_TEXT_LINE}\", under its reference (and the reference line is kept with it); "
              "Python's cell has the reference line only. Only that exact paragraph is dropped from the Rust side (with the `keepNext` of the line above it); a document whose cells all have text has none"),
)
ALLOWANCE_NAMES = frozenset(a.name for a in ALLOWANCES)

# Not a look allowance but a measured difference of one document: the Rust planner estimates a row's height on the page the writer really lays (A4, DOC's
# 1 inch margins: columns of 4513 twips) while Python plans on its own page (columns of 4873); a row the estimate puts over 90 % of the page is then not kept
# whole (`cantSplit`) and starts a fresh page (`pageBreakBefore`) where Python's does not. Only the documents of `PAGE_PLANNED` may differ in those two
# properties, and `crates/doc-passages/tests/passages.rs` (`doc_look_columns_move_decisions_...`) lists every row that changes: all 14 are in the NT survey.
KEEP_TOGETHER_PAGE = Allowance(
    "keep-together-page",
    "the keep-together plan (`cantSplit`, `pageBreakBefore`) is estimated on DOC's real A4 columns, Python's on its own page; only the documents of PAGE_PLANNED, "
    "and only these two properties (`keepLines` and `keepNext` stay compared)",
)
PAGE_PLANNED = frozenset({"f7_nt_survey"})

# A right-to-left document differs from Python's (which writes no right-to-left markup at all) by exactly three things, and only the documents of a run started with
# `--rtl-markup` may differ by them: `w:bidi` in a paragraph's properties (its base direction), `w:bidiVisual` in a table's (the columns run right to left, the first at
# the right margin), and the script's language and face on its runs (`script-fonts`, already allowed). Nothing else: the table, the grid, the rows, the cells, the
# paragraphs, the runs and their text, the keep-together properties are all still compared, and the run must find the markup in every document it is given (a document
# with none would be a left-to-right document, whose differences this allowance would only hide). The left-to-right run (no flag) has no such allowance: any `bidi` in
# its documents is a failure, which is how CI proves left-to-right output byte for byte unchanged.
RTL_MARKUP = Allowance(
    "rtl-markup",
    "`w:bidi` on the paragraphs of a right-to-left language's text and `w:bidiVisual` on the table of a document whose first language reads right to left (Python writes "
    "neither); only in a run started with `--rtl-markup`, and only if the document has the markup",
)

# The verse number of a right-to-left column is written by the Rust side with `w:rtl` on its run (right after the VerseNumber style) and a right-to-left mark (U+200F) on each side
# of its text, so that Word 2013 puts it on the right side of a Latin word that begins the verse (the Bible's Word body does the same); Python writes neither. Exactly that, and
# only in a run started with `--rtl-markup`: in a paragraph with `w:bidi`, in a run of the VerseNumber style, the run's own `w:rtl` and the marks at the two ends of its text
# are dropped from the Rust side before comparing. `rtl_verse_number_problems` fails a bidi paragraph's number run that lacks either, and any such property or mark anywhere else
# (a left-to-right paragraph, another style, a mark inside the text), in every run, so the allowance cannot hide a number that is missing its fix or a fix in the wrong place.
RTL_VERSE_NUMBER = Allowance(
    "rtl-verse-number",
    "the run of a verse number in a `w:bidi` paragraph (a right-to-left column) has `w:rtl` after the VerseNumber style and a right-to-left mark U+200F before and after its text, "
    "so Word 2013 puts the number on the right side of a Latin word that begins the verse (Python writes neither); only in a run started with `--rtl-markup`, and only in "
    "VerseNumber runs of `w:bidi` paragraphs: a number there without them, or either of them anywhere else, is a failure",
)
RLM = "\u200f"

# The names of a language in a right-to-left document's own words (`اردو (Urdu)`) and the occurrence badge of a STET reference cell are written by the Rust side with a right-to-left
# mark (U+200F) outside each parenthesis of a left-to-right name, so that both parentheses stand on either side of the name and not on one (the header, the no-verse-text notice), and
# the badge (` (1/3)`) as one run of its own, right to left (`w:rtl`) and fenced by a mark on each side, so that its leading space stands between the reference and the badge in
# Word 2013. Python writes none of it. Exactly that, in a `w:bidi` paragraph, and only in a run started with `--rtl-markup`: the marks next to a parenthesis (before `(`, after
# `)`, in a run or across two runs) and the badge run's own marks and `w:rtl` are dropped from the Rust side before comparing; a mark anywhere else stays and is a failure.
RTL_PAREN_FENCE = Allowance(
    "rtl-paren-fence",
    "a right-to-left mark U+200F directly before `(` or after `)` in a `w:bidi` paragraph (the parenthesised Latin name of a language: both parentheses stay on either side of it), and "
    "the occurrence badge of a reference cell in a right-to-left column as a run with `w:rtl` and a mark on each side of ` (1/3)` (the space then stands between the reference and "
    "the badge in Word 2013); Python writes neither; only in a run started with `--rtl-markup`, and a mark anywhere else is a failure",
)
BADGE_RUN = re.compile("^" + RLM + r"( \(\d+/\d+\))" + RLM + "$")


@dataclass
class Look:
    """DOC's look as the golden `look.json` has it: what a Rust Passages document must carry."""

    font: str
    size_half_points: int
    after: int
    line: int
    width: int
    height: int
    top: int
    right: int
    bottom: int
    left: int
    header: int
    footer: int
    tabs: dict[str, list[tuple[str, int]]]

    @property
    def usable(self) -> int:
        return self.width - self.left - self.right


def round_half_even(x: float) -> int:
    return round(x)  # Python's round() is half to even, which is how the Rust and DOC's Python write twips


def load_look(path: Path = LOOK_GOLDEN) -> Look:
    d = json.loads(path.read_text(encoding="utf-8"))
    page = d["page"]

    def tw(inches: object) -> int:
        return round_half_even(float(str(inches)) * TWIPS_PER_INCH)

    tabs: dict[str, list[tuple[str, int]]] = {}
    for st in d["styles"]:
        if st["id"] in ("Header", "Footer"):
            tabs[st["id"]] = [(str(a), int(pos)) for a, pos in st["tabs"]]
    return Look(
        font=str(d["font"]),
        size_half_points=round_half_even(float(d["size_pt"]) * 2),
        after=round_half_even(float(d["after_pt"]) * 20),
        line=round_half_even(float(d["line"][1]) * 240),
        width=tw(page["width_in"]),
        height=tw(page["height_in"]),
        top=tw(page["top_in"]),
        right=tw(page["right_in"]),
        bottom=tw(page["bottom_in"]),
        left=tw(page["left_in"]),
        header=tw(page["header_in"]),
        footer=tw(page["footer_in"]),
        tabs=tabs,
    )


# --- the documents ---------------------------------------------------------------------------------------------------------------------------


def style_summary(styles: El, theme_minor: str | None) -> dict[str, str]:
    out: dict[str, str] = {}
    dd = styles.find("docDefaults")
    if dd is not None:
        rpr = dd.find("rPrDefault")
        rp = rpr.find("rPr") if rpr is not None else None
        if rp is not None:
            for k in rp.kids:
                if k.tag in ("sz", "szCs", "lang"):
                    out[f"defaults/{k.tag}"] = k.render()
                if k.tag == "rFonts":
                    ascii_face = k.attrs.get("ascii") or (theme_minor if k.attrs.get("asciiTheme") == "minorHAnsi" else None) or k.attrs.get("asciiTheme", "")
                    out["defaults/body font"] = ascii_face or ""
        ppr = dd.find("pPrDefault")
        pp = ppr.find("pPr") if ppr is not None else None
        if pp is not None:
            out["defaults/pPr"] = pp.render()
    for s in styles.kids:
        sid = s.attrs.get("styleId", "")
        if s.tag == "style" and sid in STYLES_COMPARED:
            kept = El("style", s.attrs, sorted((k for k in s.kids if k.tag not in DROPPED_STYLE_CHILDREN), key=lambda k: k.tag))
            out[f"style {sid}"] = kept.render()
    return out


@dataclass
class Doc:
    """A document as read: the parts' element trees, not yet normalised (`compare` applies the allow-list, then `norm`)."""

    body: El
    header: El
    footer: El
    styles: El
    theme_minor: str | None


def load_docx(path: Path) -> Doc:
    z = zipfile.ZipFile(path)
    theme_minor: str | None = None
    if "word/theme/theme1.xml" in z.namelist():
        theme = ET.fromstring(z.read("word/theme/theme1.xml"))
        minor = theme.find(f".//{{{THEME_A}}}minorFont/{{{THEME_A}}}latin")
        theme_minor = minor.attrib.get("typeface") if minor is not None else None
    return Doc(from_et(ET.fromstring(z.read("word/document.xml"))), from_et(ET.fromstring(z.read("word/header1.xml"))), from_et(ET.fromstring(z.read("word/footer1.xml"))), from_et(ET.fromstring(z.read("word/styles.xml"))), theme_minor)


def load_dump(path: Path) -> Doc:
    data = json.loads(gzip.open(path, "rt", encoding="utf-8").read())
    parts = data["parts"]
    # the dump has no theme: the body font is the theme's minor font, which python-docx's default template sets to Cambria (read from the template once, in CI)
    return Doc(from_dump(parts["word/document.xml"]), from_dump(parts["word/header1.xml"]), from_dump(parts["word/footer1.xml"]), from_dump(parts["word/styles.xml"]), "Cambria")


# --- applying the allowances ---------------------------------------------------------------------------------------------------------------


def walk(el: El) -> list[El]:
    out = [el]
    for k in el.kids:
        out += walk(k)
    return out


def widths_to_proportions(body: El) -> None:
    """`gridCol` and `tcW` widths as fractions of their grid's and their row's total (`w` becomes e.g. `0.500`)."""
    for grid in (e for e in walk(body) if e.tag == "tblGrid"):
        cols = [k for k in grid.kids if k.tag == "gridCol"]
        total = sum(int(c.attrs.get("w", "0")) for c in cols)
        for c in cols:
            c.attrs["w"] = f"{int(c.attrs.get('w', '0')) / total:.3f}" if total else "0"
    for tr in (e for e in walk(body) if e.tag == "tr"):
        tcws = [w for tc in tr.kids if tc.tag == "tc" for pr in tc.kids if pr.tag == "tcPr" for w in pr.kids if w.tag == "tcW"]
        total = sum(int(w.attrs.get("w", "0")) for w in tcws)
        for w in tcws:
            w.attrs["w"] = f"{int(w.attrs.get('w', '0')) / total:.3f}" if total else "0"


def verse_style_to_superscript(root: El) -> None:
    """A run property `rStyle VerseNumber` (doc-look: vertAlign superscript) as the direct `vertAlign superscript` Python writes."""
    for rpr in (e for e in walk(root) if e.tag == "rPr"):
        if any(k.tag == "rStyle" and k.attrs.get("val") == "VerseNumber" for k in rpr.kids):
            rpr.kids = [k for k in rpr.kids if k.tag != "rStyle"] + [El("vertAlign", {"val": "superscript"})]


SCRIPT_FONT_TAGS = frozenset({"rFonts", "rtl", "cs", "lang", "bCs", "iCs", "szCs"})


def drop_script_fonts(part: El) -> None:
    """The script font, language and right-to-left properties of runs, and the run properties that were only those."""
    for run in (e for e in walk(part) if e.tag == "r"):
        for rpr in (k for k in run.kids if k.tag == "rPr"):
            rpr.kids = [k for k in rpr.kids if k.tag not in SCRIPT_FONT_TAGS]
        run.kids = [k for k in run.kids if not (k.tag == "rPr" and not k.kids and not k.attrs)]


def is_verse_run(run: El) -> bool:
    rpr = run.find("rPr")
    return rpr is not None and any(k.tag == "rStyle" and k.attrs.get("val") == "VerseNumber" for k in rpr.kids)


def run_text(run: El) -> str:
    return "".join(k.text for k in run.kids if k.tag == "t")


def is_bidi(p: El) -> bool:
    ppr = p.find("pPr")
    return ppr is not None and any(k.tag == "bidi" for k in ppr.kids)


def drop_rtl_verse_number(part: El) -> None:
    """The `w:rtl` of the verse-number run and the marks around its text, in a `w:bidi` paragraph, only where both are there (`rtl_verse_number_problems` fails the rest)."""
    for p in (e for e in walk(part) if e.tag == "p" and is_bidi(e)):
        for run in (k for k in p.kids if k.tag == "r" and is_verse_run(k)):
            text = run_text(run)
            rpr = run.find("rPr")
            ts = [k for k in run.kids if k.tag == "t"]
            if rpr is None or not ts or not any(k.tag == "rtl" for k in rpr.kids) or not (len(text) > 2 and text.startswith(RLM) and text.endswith(RLM)):
                continue
            ts[0].text = ts[0].text.removeprefix(RLM)
            ts[-1].text = ts[-1].text.removesuffix(RLM)
            rpr.kids = [k for k in rpr.kids if k.tag != "rtl"]


def drop_rtl_paren_fence(part: El) -> None:
    """The marks next to a parenthesis, and a badge run's marks and `w:rtl`, in a `w:bidi` paragraph (`RTL_PAREN_FENCE`); any other mark stays."""
    for p in (e for e in walk(part) if e.tag == "p" and is_bidi(e)):
        runs = [k for k in p.kids if k.tag == "r"]
        texts = [[k for k in r.kids if k.tag == "t"] for r in runs]
        for r, ts in zip(runs, texts):
            if len(ts) == 1 and (m := BADGE_RUN.match(ts[0].text)):
                rpr = r.find("rPr")
                if rpr is not None and any(k.tag == "rtl" for k in rpr.kids):
                    ts[0].text = m.group(1)
                    rpr.kids = [k for k in rpr.kids if k.tag != "rtl"]
                continue
            for t in ts:
                t.text = re.sub(RLM + r"(?=\()", "", t.text)
                t.text = re.sub(r"(?<=\))" + RLM, "", t.text)
        for i in range(len(runs) - 1):
            # (the marks of a verse-number run are the `rtl-verse-number` allowance's, not this one's: a number whose text is followed by a run that starts with `(` keeps its closing mark)
            if texts[i] and texts[i + 1] and not is_verse_run(runs[i]) and texts[i][-1].text.endswith(RLM) and texts[i + 1][0].text.startswith("("):
                texts[i][-1].text = texts[i][-1].text.removesuffix(RLM)
            if texts[i] and texts[i + 1] and not is_verse_run(runs[i + 1]) and texts[i][-1].text.endswith(")") and texts[i + 1][0].text.startswith(RLM):
                texts[i + 1][0].text = texts[i + 1][0].text.removeprefix(RLM)


def unfenced(part: El, allow: frozenset[str]) -> El:
    """A copy of the part with the `rtl-paren-fence` allowance applied when the run has it (so the verse-number check sees only the marks that are not covered by it)."""
    out = copy.deepcopy(part)
    if RTL_PAREN_FENCE.name in allow:
        drop_rtl_paren_fence(out)
    return out


def rtl_verse_number_problems(part: El) -> list[str]:
    """What the `rtl-verse-number` allowance does not cover: a verse-number run of a `w:bidi` paragraph without `w:rtl` or without its two marks, a verse-number run of any other
    paragraph with the marks (or with `w:rtl` and no script of its own), and a mark in any other run or inside the text of a number run."""
    out: list[str] = []
    for p in (e for e in walk(part) if e.tag == "p"):
        bidi = is_bidi(p)
        for run in (k for k in p.kids if k.tag == "r"):
            text = run_text(run)
            rpr = run.find("rPr")
            has_rtl = rpr is not None and any(k.tag == "rtl" for k in rpr.kids)
            if is_verse_run(run):
                fenced = len(text) > 2 and text.startswith(RLM) and text.endswith(RLM)
                if bidi and not (has_rtl and fenced):
                    out.append(f"the number {text!r} of a right-to-left paragraph lacks " + ("w:rtl" if not has_rtl else "") + (" and " if not has_rtl and not fenced else "") + ("its two marks (U+200F)" if not fenced else ""))
                elif not bidi and (RLM in text or (rpr is not None and has_rtl and not any(k.tag == "rFonts" for k in rpr.kids))):
                    out.append(f"the number {text!r} of a left-to-right paragraph has w:rtl or a mark (U+200F)")
                elif bidi and RLM in text[1:-1]:
                    out.append(f"the number {text!r} has a mark inside its text")
            elif RLM in text:
                out.append(f"a mark (U+200F) in a run that is not a verse number: {text[:40]!r}")
    return out


def drop_footer_tabs(footer: El) -> None:
    for p in (e for e in walk(footer) if e.tag == "p"):
        for ppr in (k for k in p.kids if k.tag == "pPr"):
            ppr.kids = [k for k in ppr.kids if k.tag != "tabs"]


def drop_chrome_colour(part: El) -> None:
    """The colour of the runs of a header or footer (and the run properties that were only a colour)."""
    for run in (e for e in walk(part) if e.tag == "r"):
        for rpr in (k for k in run.kids if k.tag == "rPr"):
            rpr.kids = [k for k in rpr.kids if k.tag != "color"]
        run.kids = [k for k in run.kids if not (k.tag == "rPr" and not k.kids and not k.attrs)]


def drop_page_planned(body: El) -> None:
    """The two properties the planner decides from an estimate: `cantSplit` of a row, `pageBreakBefore` of a paragraph."""
    for e in walk(body):
        if e.tag in ("trPr", "pPr"):
            e.kids = [k for k in e.kids if k.tag not in ("cantSplit", "pageBreakBefore")]
    for e in walk(body):
        e.kids = [k for k in e.kids if not (k.tag in ("trPr", "pPr") and not k.kids and not k.attrs)]


def drop_no_text_line(body: El) -> None:
    """The quiet line of a cell with no text (exactly `NO_TEXT_LINE`, italic, grey 767676, 9 pt) and the `keepNext` it gave the line above it."""
    for tc in (e for e in walk(body) if e.tag == "tc"):
        keep: list[El] = []
        for p in tc.kids:
            at = atoms(p) if p.tag == "p" else []
            line = len(at) == 1 and at[0][1] == NO_TEXT_LINE and "<i/>" in at[0][0] and 'val="767676"' in at[0][0] and '<sz val="18"/>' in at[0][0]
            if line:
                above = keep[-1] if keep else None
                ppr = above.find("pPr") if above is not None else None
                if ppr is not None:
                    ppr.kids = [k for k in ppr.kids if k.tag != "keepNext"]
                continue
            keep.append(p)
        tc.kids = keep
    for e in walk(body):
        e.kids = [k for k in e.kids if not (k.tag == "pPr" and not k.kids and not k.attrs)]


def drop_rtl_markup(part: El) -> None:
    """`w:bidi` of paragraphs and `w:bidiVisual` of tables (and the property blocks that were only those)."""
    for e in walk(part):
        if e.tag in ("pPr", "tblPr"):
            e.kids = [k for k in e.kids if k.tag not in ("bidi", "bidiVisual")]
    for e in walk(part):
        e.kids = [k for k in e.kids if not (k.tag == "pPr" and not k.kids and not k.attrs)]


def has_rtl_markup(doc: Doc) -> bool:
    """Whether the document has a right-to-left table (`w:bidiVisual`) and a right-to-left paragraph (`w:bidi`) in its body."""
    tags = {e.tag for e in walk(doc.body)}
    return "bidiVisual" in tags and "bidi" in tags


def drop_page_setup(body: El) -> None:
    for sect in (e for e in walk(body) if e.tag == "sectPr"):
        sect.kids = [k for k in sect.kids if k.tag not in ("pgSz", "pgMar")]


STYLE_KEYS_OF = {
    "body-font-and-size": ("defaults/body font", "defaults/sz", "defaults/szCs"),
    "paragraph-defaults": ("defaults/pPr",),
    "header-footer-styles": ("style Header", "style Footer"),
}


@dataclass
class Prepared:
    body: El
    header: El
    footer: El
    styles: dict[str, str]


def prepare(doc: Doc, allow: frozenset[str], rust_side: bool) -> Prepared:
    """The document with the allowances applied (on a copy): what `compare` compares. Python's side gets the same transformations where they are about what
    is dropped (the page, the widths as proportions, the footer's own tab stops); the verse style only exists on the Rust side."""
    body, header, footer = copy.deepcopy(doc.body), copy.deepcopy(doc.header), copy.deepcopy(doc.footer)
    if "page-setup" in allow:
        drop_page_setup(body)
    if "column-widths" in allow:
        widths_to_proportions(body)
    if RTL_VERSE_NUMBER.name in allow and rust_side:
        for part in (body, header, footer):
            drop_rtl_verse_number(part)
    if RTL_PAREN_FENCE.name in allow and rust_side:
        for part in (body, header, footer):
            drop_rtl_paren_fence(part)
    if "verse-number-style" in allow and rust_side:
        for part in (body, header, footer):
            verse_style_to_superscript(part)
    if "no-text-line" in allow and rust_side:
        drop_no_text_line(body)
    if KEEP_TOGETHER_PAGE.name in allow:
        drop_page_planned(body)
    if "script-fonts" in allow and rust_side:
        for part in (body, header, footer):
            drop_script_fonts(part)
    if RTL_MARKUP.name in allow and rust_side:
        for part in (body, header, footer):
            drop_rtl_markup(part)
    if "footer-tab-stops" in allow:
        drop_footer_tabs(footer)
    if "header-footer-colour" in allow:
        drop_chrome_colour(header)
        drop_chrome_colour(footer)
    styles = style_summary(doc.styles, doc.theme_minor)
    for name, keys in STYLE_KEYS_OF.items():
        if name in allow:
            for k in keys:
                styles.pop(k, None)
    return Prepared(norm(body), norm(header), norm(footer), styles)


def compare(rust: Doc, python: Doc, allow: frozenset[str] = frozenset()) -> list[str]:
    """The structural differences, with the allowances (names of `ALLOWANCES`) applied; no allowance: every difference."""
    r, p = prepare(rust, allow, True), prepare(python, allow, False)
    ta.apply(r.body, p.body, allow)
    diffs: list[str] = []
    for name in ("body", "header", "footer"):
        d = first_difference(getattr(r, name), getattr(p, name))
        if d:
            diffs.append(f"{name}: {d}")
    for key in sorted(set(r.styles) | set(p.styles)):
        rs, ps = r.styles.get(key), p.styles.get(key)
        if rs != ps:
            diffs.append(f"styles `{key}`: Rust {rs} against Python {ps}")
    return diffs


def text_counts(rust: Doc, python: Doc, allow: frozenset[str]) -> ta.TextCounts:
    """What the text allowances of `ta` explained in this pair (cells per allowance)."""
    return ta.apply(prepare(rust, allow, True).body, prepare(python, allow, False).body, allow)


def count_cells(doc: Doc) -> int:
    return sum(1 for e in walk(doc.body) if e.tag == "tc")


def allowances_used(rust: Doc, python: Doc, names: frozenset[str] = ALLOWANCE_NAMES) -> list[str]:
    """The allowances that matter for this pair: the ones whose removal makes `compare` report a difference the others do not explain."""
    full = compare(rust, python, names)
    if full:
        return []
    return [n for n in sorted(names) if compare(rust, python, names - {n})]


# --- DOC's look on the Rust side -------------------------------------------------------------------------------------------------------------


def attr_int(el: El | None, name: str) -> int | None:
    return int(el.attrs[name]) if el is not None and name in el.attrs else None


def effective_tabs(styles: El, p: El) -> list[tuple[str, int]]:
    """A paragraph's tab stops in the end: its style's and its own, `clear` removing a stop, in position order."""

    def stops(ppr: El | None) -> list[tuple[str, int]]:
        tabs = ppr.find("tabs") if ppr is not None else None
        return [(t.attrs.get("val", ""), int(t.attrs.get("pos", "0"))) for t in tabs.kids if t.tag == "tab"] if tabs is not None else []

    ppr = p.find("pPr")
    pstyle = ppr.find("pStyle") if ppr is not None else None
    style = next((s for s in styles.kids if s.tag == "style" and pstyle is not None and s.attrs.get("styleId") == pstyle.attrs.get("val")), None)
    out = stops(style.find("pPr") if style is not None else None)
    for kind, pos in stops(ppr):
        out = [t for t in out if t[1] != pos]
        if kind != "clear":
            out.append((kind, pos))
    return sorted(out, key=lambda t: t[1])


def style_tab_stops(styles: El, sid: str) -> list[tuple[str, int]]:
    style = next((e for e in styles.kids if e.tag == "style" and e.attrs.get("styleId") == sid), None)
    ppr = style.find("pPr") if style is not None else None
    tabs = ppr.find("tabs") if ppr is not None else None
    return [(t.attrs.get("val", ""), int(t.attrs.get("pos", "0"))) for t in tabs.kids] if tabs is not None else []


def footer_layout(doc: Doc) -> tuple[list[tuple[str, int]], list[str]]:
    """The footer paragraph's effective tab stops and its content in order (`tab`, `field:PAGE`, `text:...`)."""
    p = next((e for e in walk(doc.footer) if e.tag == "p"), El("p"))
    items: list[str] = []
    for item in p.kids:
        if item.tag == "fldSimple":
            items.append("field:" + item.attrs.get("instr", ""))
        elif item.tag == "r":
            for k in item.kids:
                if k.tag == "tab":
                    items.append("tab")
                elif k.tag == "fldSimple":
                    items.append("field:" + k.attrs.get("instr", ""))
                elif k.tag == "t" and k.text.strip():
                    items.append("text:" + k.text.strip())
    return effective_tabs(doc.styles, p), items


def rust_look_problems(doc: Doc, look: Look) -> list[str]:
    """What a Rust Passages document must have for the look: DOC's font, size and defaults, its page, Header and Footer styles, the columns filling the text
    width, and the footer's two stops with the number between them and the time after the right one."""
    out: list[str] = []
    s = style_summary(doc.styles, doc.theme_minor)
    if s.get("defaults/body font") != look.font:
        out.append(f"body font {s.get('defaults/body font')!r}, DOC's look has {look.font!r}")
    for k in ("defaults/sz", "defaults/szCs"):
        if f'val="{look.size_half_points}"' not in s.get(k, ""):
            out.append(f"{k} is {s.get(k)}, DOC's look has {look.size_half_points} half-points")
    ppr = s.get("defaults/pPr", "")
    if f'after="{look.after}"' not in ppr or f'line="{look.line}"' not in ppr:
        out.append(f"paragraph defaults {ppr}, DOC's look has after={look.after} line={look.line}")
    sect = next((e for e in walk(doc.body) if e.tag == "sectPr"), None)
    pg_sz = sect.find("pgSz") if sect is not None else None
    pg_mar = sect.find("pgMar") if sect is not None else None
    want = {"w": look.width, "h": look.height}
    if any(attr_int(pg_sz, k) != v for k, v in want.items()):
        out.append(f"page size {pg_sz.attrs if pg_sz else None}, DOC's look has {look.width} x {look.height}")
    want_mar = {"top": look.top, "right": look.right, "bottom": look.bottom, "left": look.left, "header": look.header, "footer": look.footer}
    if any(attr_int(pg_mar, k) != v for k, v in want_mar.items()):
        out.append(f"margins {pg_mar.attrs if pg_mar else None}, DOC's look has {want_mar}")
    for grid in (e for e in walk(doc.body) if e.tag == "tblGrid"):
        total = sum(int(c.attrs.get("w", "0")) for c in grid.kids if c.tag == "gridCol")
        if total != look.usable:
            out.append(f"the columns are {total} twips wide, the text width of DOC's page is {look.usable}")
    for sid, want_tabs in look.tabs.items():
        got = style_tab_stops(doc.styles, sid)
        if got != want_tabs:
            out.append(f"style {sid} tab stops {got}, DOC's look has {want_tabs}")
    stops, items = footer_layout(doc)
    want_stops = [("center", look.usable // 2), ("right", look.usable)]
    if stops != want_stops:
        out.append(f"footer tab stops {stops}, wanted exactly {want_stops} (the page number centred, the time at the right)")
    if not (len(items) == 4 and items[0] == "tab" and items[1].startswith("field:PAGE") and items[2] == "tab" and items[3].startswith("text:Generated on")):
        out.append(f"footer content {items}, wanted tab, PAGE field, tab, the time")
    for part_name, part in (("header", doc.header), ("footer", doc.footer)):
        if any(e.tag == "color" for e in walk(part)):
            out.append(f"the {part_name} sets a colour: DOC's own header and footer take the text colour (no grey chrome)")
    if any(e.tag == "vertAlign" for e in walk(doc.body)):
        out.append("a direct superscript in the body: verse numbers are DOC's VerseNumber style")
    return out


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("rust", type=Path)
    ap.add_argument("python", type=Path)
    ap.add_argument("--python-dumps", action="store_true", help="PYTHON_DIR holds <name>.json.gz structure dumps instead of docx files")
    ap.add_argument("--expect-identical", type=int, default=0)
    ap.add_argument("--allow", default="", help="comma list of document names that may differ (their differences are printed all the same)")
    ap.add_argument("--strict", action="store_true", help="the look allow-list off: report every difference, as in stage 3")
    ap.add_argument("--rtl-markup", action="store_true", help="the documents are right-to-left variants: `w:bidi` and `w:bidiVisual` are allowed (and required) on the Rust side")
    ap.add_argument(
        "--text-allowances",
        action="store_true",
        help="the Rust documents are made with the product default (the corrected text flags): the named text allowances of `text_allowances.py` apply, each counted in cells; "
        "without it the text must be Python's (the as_built pin)",
    )
    a = ap.parse_args(argv)
    allowed = {n for n in a.allow.split(",") if n}
    allow = frozenset() if a.strict else ALLOWANCE_NAMES
    look = load_look()
    names = sorted(p.stem for p in a.rust.glob("*.docx"))
    identical, failed, look_failed = 0, 0, 0
    used: dict[str, int] = {}
    text_total = ta.TextCounts()
    cells_total = 0
    python_tabs: list[tuple[str, int]] = []
    for name in names:
        py = a.python / (f"{name}.json.gz" if a.python_dumps else f"{name}.docx")
        if not py.exists():
            print(f"{name}: no Python document ({py.name})")
            failed += 1
            continue
        rust_doc = load_docx(a.rust / f"{name}.docx")
        py_doc = load_dump(py) if a.python_dumps else load_docx(py)
        doc_allow = allow | {KEEP_TOGETHER_PAGE.name} if allow and name in PAGE_PLANNED else allow
        if a.rtl_markup:
            doc_allow = doc_allow | {RTL_MARKUP.name}
        if a.rtl_markup:
            doc_allow = doc_allow | {RTL_VERSE_NUMBER.name, RTL_PAREN_FENCE.name}
        if a.text_allowances:
            # Passages: no `text-more-verses` (that is STET's: an extra verse here is a middle chapter or a bridge, or it is not allowed)
            doc_allow = doc_allow | (ta.TEXT_ALLOWANCE_NAMES - {ta.MORE_VERSES.name} - ta.STET_READING_NAMES)
        diffs = compare(rust_doc, py_doc, doc_allow)
        if allow:
            diffs += [f"{part}: {m}" for part, el in (("body", rust_doc.body), ("header", rust_doc.header), ("footer", rust_doc.footer)) for m in rtl_verse_number_problems(unfenced(el, doc_allow))]
        if a.rtl_markup and not has_rtl_markup(rust_doc):
            diffs.append("no right-to-left markup (`w:bidiVisual` and `w:bidi`) in a document of an `--rtl-markup` run: it is a left-to-right document")
        problems = rust_look_problems(rust_doc, look) if allow else []
        if not python_tabs:
            python_tabs = footer_layout(py_doc)[0]
        if a.text_allowances:
            tc_counts = text_counts(rust_doc, py_doc, doc_allow)
            text_total.differing += tc_counts.differing
            cells_total += count_cells(rust_doc)
            for k, v in tc_counts.cells.items():
                text_total.cells[k] = text_total.cells.get(k, 0) + v
            if tc_counts.differing:
                print(f"{name}: {tc_counts.differing} cells differ in text as allowed: {dict(sorted(tc_counts.cells.items()))}")
        if not diffs:
            identical += 1
            for n in allowances_used(rust_doc, py_doc, doc_allow) if allow else []:
                used[n] = used.get(n, 0) + 1
            print(f"{name}: identical" + (" (look differences as allowed)" if allow else ""))
        else:
            tag = "differs (allowed)" if name in allowed else "DIFFERS"
            print(f"{name}: {tag}")
            for d in diffs[:6]:
                print(f"    {d}")
            failed += 0 if name in allowed else 1
        if problems:
            look_failed += 1
            print(f"{name}: NOT DOC's LOOK")
            for pr in problems:
                print(f"    {pr}")
    print(f"{len(names)} documents: {identical} structure-identical to Python's, {len(names) - identical} different ({failed} not allowed)")
    if allow:
        print(f"look: {len(names) - look_failed} of {len(names)} Rust documents have DOC's look and the footer on its two stops ({look_failed} do not)")
        print("expected look differences from Python's documents (the allow-list; every other difference is a failure):")
        for al in (*ALLOWANCES, KEEP_TOGETHER_PAGE, *((RTL_MARKUP, RTL_VERSE_NUMBER, RTL_PAREN_FENCE) if a.rtl_markup else ())):
            print(f"  - {al.name} ({used.get(al.name, 0)} of {len(names)} documents differ here): {al.reason}")
        if a.text_allowances:
            for line in ta.report(cells_total, text_total):
                print(line)
        if python_tabs:
            print(f"Python's footer tab stops, for the record: {python_tabs} (Rust's: centre {look.usable // 2}, right {look.usable})")
    if identical < a.expect_identical:
        print(f"expected at least {a.expect_identical} identical")
        return 1
    return 1 if failed or look_failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
