"""Compare the structure of Passages Word documents: the Rust writer's (`doc-passages-handler`, over `doc-wordtable`) against DOC's Python (`generate_docx`).

    python ci/passages_docx_compare.py RUST_DIR PYTHON_DIR [--python-dumps] [--expect-identical N] [--allow NAME,...]

`RUST_DIR/<name>.docx` and `PYTHON_DIR/<name>.docx` (or, with `--python-dumps`, `PYTHON_DIR/<name>.json.gz`: the canonical dumps of the core experiment's
`docx_dump.py`, the same documents made by the same Python on the same inputs). Standard library only; CI-only Python (the oracle).

"Structure" is everything a reader of the file can see in the body, the header and the footer: the table and its grid, every row, cell and paragraph with its
properties, every run with its properties and its text, the section; and the definitions of the styles the document uses and its defaults. What is **not**
compared is what legitimately differs between two writers or two runs, and is listed so nothing is hidden:

* `w:rsid*` attributes, `xml:space`, `mc:Ignorable`, relationship ids (the part a header or footer reference points to is compared by its content, not its id);
* parts the Rust package does not have (theme, font table, web settings, numbering, thumbnail, custom XML, `stylesWithEffects`): python-docx's template carries
  them; the styles it uses are compared (below), and the body font is resolved through the theme (Cambria);
* **run boundaries and edge white space**: adjacent runs with the same properties are merged, `w:br` and `w:tab` count as the characters `\\n` and `\\t`, and
  the white space at the edges of a run's text is dropped (the Rust job carries text without the spaces `html4docx` keeps at the edges of a paragraph; the
  writer puts one back before a verse number, which this comparison cannot see);
* `w:fldSimple`: Python puts it inside a `w:r` (not where the schema allows it), Rust writes it as a child of `w:p` around the run; both are compared as
  "a PAGE field with these run properties", the text it shows until Word updates it is ignored;
* in the style definitions: `rsid`, `uiPriority`, `semiHidden`, `unhideWhenUsed`, `qFormat`, `link`, and the order of a style's children (python-docx writes
  `basedOn` before `name`).

Exit 1 when a document differs and is not in `--allow`, or when fewer than `--expect-identical` are identical. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import gzip
import json
import sys
import zipfile
from dataclasses import dataclass, field
from pathlib import Path
from xml.etree import ElementTree as ET

W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
THEME_A = "http://schemas.openxmlformats.org/drawingml/2006/main"
DROPPED_ATTRS = {"space", "Ignorable"}
DROPPED_STYLE_CHILDREN = {"rsid", "uiPriority", "semiHidden", "unhideWhenUsed", "qFormat", "link"}
FIELD = "\x00field:"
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
    body: El
    header: El
    footer: El
    styles: dict[str, str]


def load_docx(path: Path) -> Doc:
    z = zipfile.ZipFile(path)
    theme_minor: str | None = None
    if "word/theme/theme1.xml" in z.namelist():
        theme = ET.fromstring(z.read("word/theme/theme1.xml"))
        minor = theme.find(f".//{{{THEME_A}}}minorFont/{{{THEME_A}}}latin")
        theme_minor = minor.attrib.get("typeface") if minor is not None else None
    return Doc(norm(from_et(ET.fromstring(z.read("word/document.xml")))), norm(from_et(ET.fromstring(z.read("word/header1.xml")))), norm(from_et(ET.fromstring(z.read("word/footer1.xml")))), style_summary(from_et(ET.fromstring(z.read("word/styles.xml"))), theme_minor))


def load_dump(path: Path) -> Doc:
    data = json.loads(gzip.open(path, "rt", encoding="utf-8").read())
    parts = data["parts"]
    # the dump has no theme: the body font is the theme's minor font, which python-docx's default template sets to Cambria (read from the template once, in CI)
    return Doc(norm(from_dump(parts["word/document.xml"])), norm(from_dump(parts["word/header1.xml"])), norm(from_dump(parts["word/footer1.xml"])), style_summary(from_dump(parts["word/styles.xml"]), "Cambria"))


def compare(rust: Doc, python: Doc) -> list[str]:
    diffs: list[str] = []
    for name in ("body", "header", "footer"):
        d = first_difference(getattr(rust, name), getattr(python, name))
        if d:
            diffs.append(f"{name}: {d}")
    for key in sorted(set(rust.styles) | set(python.styles)):
        r, p = rust.styles.get(key), python.styles.get(key)
        if r != p:
            diffs.append(f"styles `{key}`: Rust {r} against Python {p}")
    return diffs


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("rust", type=Path)
    ap.add_argument("python", type=Path)
    ap.add_argument("--python-dumps", action="store_true", help="PYTHON_DIR holds <name>.json.gz structure dumps instead of docx files")
    ap.add_argument("--expect-identical", type=int, default=0)
    ap.add_argument("--allow", default="", help="comma list of names that may differ (their differences are printed all the same)")
    a = ap.parse_args(argv)
    allowed = {n for n in a.allow.split(",") if n}
    names = sorted(p.stem for p in a.rust.glob("*.docx"))
    identical, failed = 0, 0
    for name in names:
        py = a.python / (f"{name}.json.gz" if a.python_dumps else f"{name}.docx")
        if not py.exists():
            print(f"{name}: no Python document ({py.name})")
            failed += 1
            continue
        diffs = compare(load_docx(a.rust / f"{name}.docx"), load_dump(py) if a.python_dumps else load_docx(py))
        if not diffs:
            identical += 1
            print(f"{name}: identical")
        else:
            tag = "differs (allowed)" if name in allowed else "DIFFERS"
            print(f"{name}: {tag}")
            for d in diffs[:6]:
                print(f"    {d}")
            failed += 0 if name in allowed else 1
    print(f"{len(names)} documents: {identical} structure-identical to Python's, {len(names) - identical} different ({failed} not allowed)")
    if identical < a.expect_identical:
        print(f"expected at least {a.expect_identical} identical")
        return 1
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
