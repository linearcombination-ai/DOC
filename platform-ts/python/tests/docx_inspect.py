"""Helpers that read a generated docx the way a checker would: the XML parts, paragraphs with their style and text, resolved style properties."""

from __future__ import annotations

import io
import re
import sys
import zipfile
from dataclasses import dataclass
from pathlib import Path
from xml.etree import ElementTree as ET

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "docxgen"))
import gen_docx  # noqa: E402

W = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"
R = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}"


@dataclass(frozen=True)
class Para:
    style: str
    text: str
    run_overrides: int  # runs that carry their own bold, size, italic or font (they would differ from the paragraph style)
    has_page_break: bool
    has_section_break: bool


def build(parts: list[dict[str, object]], title1: str = "Cebuano (Cebuano): Translation Notes for Luke", title2: str = "English (English): Translation Notes for Luke") -> zipfile.ZipFile:
    data, _warnings = gen_docx.build(parts, "Luke", title1, title2)
    return zipfile.ZipFile(io.BytesIO(data))


def xml(z: zipfile.ZipFile, name: str) -> ET.Element:
    return ET.fromstring(z.read(name))


def paragraphs(z: zipfile.ZipFile) -> list[Para]:
    out: list[Para] = []
    for p in xml(z, "word/document.xml").iter(f"{W}p"):
        ppr = p.find(f"{W}pPr")
        style_el = ppr.find(f"{W}pStyle") if ppr is not None else None
        style = style_el.get(f"{W}val", "") if style_el is not None else ""
        text = "".join(t.text or "" for t in p.iter(f"{W}t"))
        overrides = 0
        for r in p.iter(f"{W}r"):
            rpr = r.find(f"{W}rPr")
            if rpr is not None and any(rpr.find(f"{W}{n}") is not None for n in ("b", "sz", "i", "rFonts")):
                overrides += 1
        breaks = [b.get(f"{W}type") for b in p.iter(f"{W}br")]
        out.append(Para(style, text, overrides, "page" in breaks, ppr is not None and ppr.find(f"{W}sectPr") is not None))
    return out


def style_props(z: zipfile.ZipFile, style_id: str) -> dict[str, str]:
    """Bold and size of a paragraph style as Word resolves them (own value, else the style it is based on)."""
    styles = {s.get(f"{W}styleId", ""): s for s in xml(z, "word/styles.xml").iter(f"{W}style")}
    props: dict[str, str] = {}
    sid: str | None = style_id
    while sid and sid in styles:
        s = styles[sid]
        rpr = s.find(f"{W}rPr")
        if rpr is not None:
            if "bold" not in props and rpr.find(f"{W}b") is not None:
                b = rpr.find(f"{W}b")
                props["bold"] = "false" if b is not None and b.get(f"{W}val") in ("0", "false") else "true"
            sz = rpr.find(f"{W}sz")
            if "size" not in props and sz is not None:
                props["size"] = sz.get(f"{W}val", "")
        based = s.find(f"{W}basedOn")
        sid = based.get(f"{W}val") if based is not None else None
    return props


def hyperlinks(z: zipfile.ZipFile) -> list[tuple[str, str, str]]:
    """(kind, target, text) per w:hyperlink in the body: kind `anchor` (internal bookmark) or `external` (URL looked up in the relationships)."""
    rels = {r.get("Id", ""): r.get("Target", "") for r in xml(z, "word/_rels/document.xml.rels")}
    out: list[tuple[str, str, str]] = []
    for h in xml(z, "word/document.xml").iter(f"{W}hyperlink"):
        text = "".join(t.text or "" for t in h.iter(f"{W}t"))
        anchor = h.get(f"{W}anchor")
        rid = h.get(f"{R}id")
        if anchor is not None:
            out.append(("anchor", anchor, text))
        elif rid is not None:
            out.append(("external", rels.get(rid, f"MISSING:{rid}"), text))
    return out


def bookmark_names(z: zipfile.ZipFile) -> list[str]:
    return [b.get(f"{W}name", "") for b in xml(z, "word/document.xml").iter(f"{W}bookmarkStart")]


def part(content: str) -> dict[str, object]:
    return {"content": content}


_ = re


@dataclass(frozen=True)
class BodyPara:
    style: str
    text: str
    header_label: str  # the resource name in the header of the section this paragraph is in ("" when the header has none)
    section: int


def header_label_text(z: zipfile.ZipFile, part_name: str, book: str = "") -> str:
    """The resource name of a header part: its text without the book (first run) and the chapter field result."""
    root = xml(z, part_name)
    texts = [t.text or "" for t in root.iter(f"{W}t")]
    texts = [t for t in texts if t != book]
    return texts[0] if texts and not texts[0].isdigit() else ""


def body_paragraphs(z: zipfile.ZipFile, book: str = "luk") -> list[BodyPara]:
    """Every paragraph after the cover section, each with the header label of the section it belongs to."""
    rels = {r.get("Id", ""): r.get("Target", "") for r in xml(z, "word/_rels/document.xml.rels")}
    body = xml(z, "word/document.xml").find(f"{W}body")
    assert body is not None
    sections: list[tuple[list[tuple[str, str]], str]] = []  # (paragraphs, header part) per section, in order
    current: list[tuple[str, str]] = []

    def close(sect: ET.Element) -> None:
        nonlocal current
        ref = sect.find(f"{W}headerReference")
        assert ref is not None
        sections.append((current, rels[ref.get(f"{R}id", "")]))
        current = []

    for child in body:
        if child.tag == f"{W}p":
            ppr = child.find(f"{W}pPr")
            style_el = ppr.find(f"{W}pStyle") if ppr is not None else None
            style = style_el.get(f"{W}val", "") if style_el is not None else ""
            text = "".join(t.text or "" for t in child.iter(f"{W}t"))
            current.append((style, text))
            sect = ppr.find(f"{W}sectPr") if ppr is not None else None
            if sect is not None:
                close(sect)
        elif child.tag == f"{W}sectPr":
            close(child)
    out: list[BodyPara] = []
    for n, (paras, part_name) in enumerate(sections[1:], 1):  # section 0 is the cover
        label = header_label_text(z, f"word/{part_name}", book)
        out.extend(BodyPara(style, text, label, n) for style, text in paras)
    return out
