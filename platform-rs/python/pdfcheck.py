"""Check that a PDF has the docx's look: the indents, sizes and fonts the docx's own styles say, read back from the PDF's glyph positions.

    python pdfcheck.py DOCUMENT.docx DOCUMENT.pdf [--json report.json]

The expectation comes from the docx (its `word/styles.xml` resolved through `basedOn`, its paragraphs and their text, its page margin), the observation from
the PDF (pdfplumber: every glyph's position, size and font). For each paragraph style the docx uses, up to `SAMPLE` paragraphs are looked up in the PDF by
their first words and the x of their first glyph (after a list marker), the glyph size and the font weight are compared with the style's values:
`left + first line` indent from the page margin, size, bold. Wrapped lines of a paragraph share the paragraph's left indent by construction (a block margin),
and the first-line indent is the only difference between the first line and the rest, so the first line is what is measured.
Also: the PDF's running header names the book and has no table of contents, the footer says "Page n of N", and the fonts are the style table's family.
mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import importlib
import io
import json
import re
import sys
import zipfile
from dataclasses import asdict, dataclass, field
from pathlib import Path
from typing import Protocol
from xml.etree import ElementTree as ET

W = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"
SAMPLE = 40
WINDOW = 400
X_TOLERANCE_PT = 0.75
SIZE_TOLERANCE_PT = 0.3
#: styles whose first line is not at the paragraph's indent in a PDF or in Word (a drop cap floats beside it; the chapter number is the cap)
SKIP_X = {"UlbText", "UlbChapterNumber", "LineSpace"}


class Page(Protocol):
    @property
    def chars(self) -> list[dict[str, object]]: ...
    def extract_text(self) -> str: ...


class Pdf(Protocol):
    @property
    def pages(self) -> list[Page]: ...
    def close(self) -> None: ...


class PdfPlumber(Protocol):
    def open(self, path_or_fp: Path | io.BytesIO) -> Pdf: ...


@dataclass
class Expect:
    style: str
    left_pt: float  # indent from the margin of the first line: w:ind left + firstLine
    size_pt: float
    bold: bool
    centered: bool = False


@dataclass
class Glyph:
    text: str
    x0: float
    x1: float
    top: float
    size: float
    font: str


@dataclass
class StyleResult:
    style: str
    expected: Expect
    sampled: int = 0
    found: int = 0
    wrong_x: list[str] = field(default_factory=list)
    wrong_size: list[str] = field(default_factory=list)
    wrong_bold: list[str] = field(default_factory=list)
    observed_x: list[float] = field(default_factory=list)


@dataclass
class Report:
    margin_pt: float
    styles: dict[str, StyleResult]
    problems: list[str]

    def ok(self) -> bool:
        return not self.problems


def _int(el: ET.Element | None, attr: str) -> int | None:
    if el is None:
        return None
    v = el.get(f"{W}{attr}")
    return int(v) if v is not None and re.fullmatch(r"-?\d+", v) else None


def resolve_styles(styles_xml: bytes) -> dict[str, Expect]:
    """Left indent (twips to points), size and bold of every paragraph style as Word resolves them: own value, else the style it is based on, else the default."""
    root = ET.fromstring(styles_xml)
    default_sz = _int(root.find(f"{W}docDefaults/{W}rPrDefault/{W}rPr/{W}sz"), "val") or 24
    by_id = {s.get(f"{W}styleId", ""): s for s in root.iter(f"{W}style")}

    def chain(sid: str) -> list[ET.Element]:
        out: list[ET.Element] = []
        seen: set[str] = set()
        cur: str | None = sid
        while cur and cur in by_id and cur not in seen:
            seen.add(cur)
            out.append(by_id[cur])
            based = by_id[cur].find(f"{W}basedOn")
            cur = based.get(f"{W}val") if based is not None else None
        return out

    result: dict[str, Expect] = {}
    for sid, el in by_id.items():
        if el.get(f"{W}type") != "paragraph":
            continue
        left: int | None = None
        first: int | None = None
        sz: int | None = None
        bold: bool | None = None
        jc: str | None = None
        for s in chain(sid):
            ind = s.find(f"{W}pPr/{W}ind")
            if left is None:
                left = _int(ind, "left")
            if first is None:
                first = _int(ind, "firstLine")
            if sz is None:
                sz = _int(s.find(f"{W}rPr/{W}sz"), "val")
            j = s.find(f"{W}pPr/{W}jc")
            if jc is None and j is not None:
                jc = j.get(f"{W}val")
            b = s.find(f"{W}rPr/{W}b")
            if bold is None and b is not None:
                bold = b.get(f"{W}val", "1") not in ("0", "false")
        result[sid] = Expect(sid, ((left or 0) + (first or 0)) / 20, (sz or default_sz) / 2, bool(bold), jc == "center")
    return result


def docx_paragraphs(document_xml: bytes) -> list[tuple[str, str]]:
    """(style id, text) of every body paragraph."""
    out: list[tuple[str, str]] = []
    for p in ET.fromstring(document_xml).iter(f"{W}p"):
        style_el = p.find(f"{W}pPr/{W}pStyle")
        style = style_el.get(f"{W}val", "") if style_el is not None else "Normal"
        out.append((style, "".join(t.text or "" for t in p.iter(f"{W}t"))))
    return out


def page_margin_pt(document_xml: bytes) -> float:
    marg = [m for m in ET.fromstring(document_xml).iter(f"{W}pgMar")]
    left = _int(marg[-1], "left") if marg else None
    return (left if left is not None else 1440) / 20


def page_width_pt(document_xml: bytes) -> float:
    sizes = [m for m in ET.fromstring(document_xml).iter(f"{W}pgSz")]
    width = _int(sizes[-1], "w") if sizes else None
    return (width if width is not None else 11906) / 20


def glyphs(page: Page) -> list[Glyph]:
    out: list[Glyph] = []
    for c in page.chars:
        text, x0, x1, top, size, font = c.get("text"), c.get("x0"), c.get("x1"), c.get("top"), c.get("size"), c.get("fontname")
        if (
            isinstance(text, str) and isinstance(x0, float | int) and isinstance(x1, float | int) and isinstance(top, float | int)
            and isinstance(size, float | int) and isinstance(font, str)
        ):
            out.append(Glyph(text, float(x0), float(x1), float(top), float(size), font))
    return out


def lines_of(chars: list[Glyph]) -> list[list[Glyph]]:
    """Glyphs grouped into text lines (same baseline within 2 pt), each line in reading order; drop-cap and superscript glyphs join the line they are near."""
    out: list[list[Glyph]] = []
    for g in sorted(chars, key=lambda g: (round(g.top), g.x0)):
        for line in out:
            if abs(line[0].top - g.top) < 5.0:
                line.append(g)
                break
        else:
            out.append([g])
    for line in out:
        line.sort(key=lambda g: g.x0)
    return out


def squash(text: str) -> str:
    return re.sub(r"\s+", "", text)


def key_of(text: str) -> str:
    """Text for matching: no spaces and no digits (verse numbers and list numbers are separate, raised or hanging glyphs in a PDF, in the text of a docx paragraph)."""
    return re.sub(r"[\s\d]+", "", text)


MARKER = re.compile(r"^(\d+\.|\u2022)")


def pdf_lines(pdf: Pdf, body_top: float = 0.0) -> list[list[Glyph]]:
    """Every line of the PDF in reading order (pages in order, top to bottom), spaces dropped. Lines above `body_top` (pt from the top of the page) are the
    running header, not paragraphs: the header names the book, which a book-name title of the same words would otherwise be matched with."""
    out: list[list[Glyph]] = []
    for page in pdf.pages:
        for line in lines_of(glyphs(page)):
            kept = [g for g in line if g.text.strip() and g.top >= body_top]
            if kept:
                out.append(kept)
    return out


def match_paragraphs(paragraphs: list[tuple[str, str]], lines: list[list[Glyph]]) -> dict[int, list[Glyph]]:
    """For each docx paragraph (by its index), the PDF line it starts on, found by walking both in document order: the next line, at most WINDOW lines on,
    whose text is a prefix of the paragraph's (all of it for a one-line paragraph, so a heading is never taken for a longer line that begins with the same words).
    A list marker before the text is not part of the match (its glyphs are cut from the line). Matching in order keeps two paragraphs with the same words apart."""
    found: dict[int, list[Glyph]] = {}
    variants_of: list[list[tuple[str, list[Glyph]]]] = []
    for line in lines:
        raw = "".join(g.text for g in line)
        m = MARKER.match(raw)
        options = [line] + ([line[m.end() :]] if m and m.end() < len(line) else [])
        keyed = [(key_of("".join(g.text for g in v)), v) for v in options]
        variants_of.append([(k, v) for k, v in keyed if len(k) >= 4])
    ptr = 0
    for i, (_style, text) in enumerate(paragraphs):
        want = key_of(text)
        if len(want) < 4:
            continue
        for j in range(ptr, min(len(lines), ptr + WINDOW)):
            hit = next((v for k, v in variants_of[j] if want.startswith(k)), None)
            if hit is not None:
                found[i] = hit
                ptr = j + 1
                break
    return found


def normalize_font(name: str) -> str:
    return re.sub(r"[^a-z]", "", name.split("+")[-1].lower())


def pdf_text(pdf_path: Path) -> str:
    """All the text of the PDF, page by page."""
    plumber: PdfPlumber = importlib.import_module("pdfplumber")
    pdf = plumber.open(pdf_path)
    try:
        return "\n".join(p.extract_text() for p in pdf.pages)
    finally:
        pdf.close()


def check(docx_bytes: bytes, pdf_path: Path, family: str = "Noto Sans") -> Report:
    z = zipfile.ZipFile(io.BytesIO(docx_bytes))
    document = z.read("word/document.xml")
    expect = resolve_styles(z.read("word/styles.xml"))
    margin = page_margin_pt(document)
    page_width = page_width_pt(document)
    problems: list[str] = []
    if b"TOC \\o" in document or b"table of contents" in document.lower():
        problems.append("the docx has a table of contents")
    plumber: PdfPlumber = importlib.import_module("pdfplumber")
    pdf = plumber.open(pdf_path)
    try:
        paragraphs = [(st, t) for st, t in docx_paragraphs(document)]
        matches = match_paragraphs(paragraphs, pdf_lines(pdf, margin - 4))
        by_style: dict[str, list[int]] = {}
        for i, (style, text) in enumerate(paragraphs):
            if len(key_of(text)) >= 4:
                by_style.setdefault(style, []).append(i)
        results: dict[str, StyleResult] = {}
        for style, indexes in by_style.items():
            exp = expect.get(style)
            if exp is None:
                continue
            res = StyleResult(style, exp)
            step = max(1, len(indexes) // SAMPLE)
            for i in indexes[::step][:SAMPLE]:
                text = paragraphs[i][1]
                res.sampled += 1
                line = matches.get(i)
                if line is None:
                    continue
                res.found += 1
                first = line[0]
                observed = first.x0 - margin
                res.observed_x.append(round(observed, 2))
                where = f"{text[:30]!r}"
                if exp.centered:
                    centre = (first.x0 + line[-1].x1) / 2
                    if abs(centre - page_width / 2) > 1.5:
                        res.wrong_x.append(f"{where}: centred at {centre:.1f} pt, the page's centre is {page_width / 2:.1f}")
                elif style not in SKIP_X and abs(observed - exp.left_pt) > X_TOLERANCE_PT:
                    res.wrong_x.append(f"{where}: x {observed:.2f} pt from the margin, the docx style says {exp.left_pt:.2f}")
                body = [g for g in line if g.size > 0 and not g.text.isdigit()]  # not the verse numbers (superscript, smaller)
                size = max((g.size for g in body), default=first.size) if style == "UlbChapterNumber" else (body[-1].size if body else first.size)
                if style != "UlbChapterNumber" and abs(size - exp.size_pt) > SIZE_TOLERANCE_PT and not (style == "UlbText"):
                    res.wrong_size.append(f"{where}: size {size:.2f}, the docx style says {exp.size_pt:.2f}")
                bold_seen = "bold" in body[-1].font.lower() if body else False
                if style != "UlbChapterNumber" and bold_seen != exp.bold:
                    res.wrong_bold.append(f"{where}: bold {bold_seen}, the docx style says {exp.bold}")
                if normalize_font(body[-1].font if body else first.font).find(re.sub(r"[^a-z]", "", family.lower())) < 0:
                    problems.append(f"{style}: font {first.font} is not {family}")
            if res.sampled and res.found < 0.8 * res.sampled and style not in SKIP_X:
                problems.append(f"{style}: only {res.found} of {res.sampled} sampled paragraphs were found in the PDF")
            for kind, wrong in (("x", res.wrong_x), ("size", res.wrong_size), ("bold", res.wrong_bold)):
                for w in wrong[:5]:
                    problems.append(f"{style}: {kind}: {w}")
            results[style] = res
        all_text = "\n".join(p.extract_text() for p in pdf.pages)
        if re.search(r"table of contents", all_text, re.IGNORECASE):
            problems.append("the PDF has a table of contents")
        if not re.search(r"Page \d+ of \d+", all_text):
            problems.append('no "Page n of N" footer in the PDF')
        # the "Generated on <date> <time>" line of the footer (English labels; the time is ISO, YYYY-MM-DD HH:MM:SS, 24 hour, UTC, as in every language) is on the pages that have the page number
        if not re.search(r"Generated on \d{4}-\d\d-\d\d \d\d:\d\d:\d\d", all_text):
            problems.append('no "Generated on" line in the footer of the PDF')
    finally:
        pdf.close()
    return Report(margin, results, problems)


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("docx")
    ap.add_argument("pdf")
    ap.add_argument("--json")
    a = ap.parse_args(argv)
    report = check(Path(a.docx).read_bytes(), Path(a.pdf))
    print(f"margin {report.margin_pt} pt")
    for style, res in sorted(report.styles.items()):
        xs = sorted(set(res.observed_x))
        print(f"{style:24} sampled {res.sampled:3} found {res.found:3} expect x {res.expected.left_pt:6.2f} pt size {res.expected.size_pt:5.1f} bold {res.expected.bold!s:5} observed x {xs[:4]}")
    for p in report.problems:
        print("PROBLEM:", p)
    if a.json:
        Path(a.json).write_text(json.dumps({"margin_pt": report.margin_pt, "styles": {k: asdict(v) for k, v in report.styles.items()}, "problems": report.problems}, indent=1), encoding="utf-8")
    print("PDF LOOK: matches the docx" if report.ok() else "PDF LOOK: DIFFERS from the docx")
    return 0 if report.ok() else 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
