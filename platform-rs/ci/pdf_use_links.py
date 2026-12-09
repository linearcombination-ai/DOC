"""The "Used in" links of the Translation Words definitions in a PDF: do the internal link annotations go to the right place? (task `doc-rs-tw-backlinks`)

    python3 ci/pdf_use_links.py DOCUMENT.pdf LOOK.html            read one PDF against the HTML it was made from; exit 1 on a problem

`LOOK.html` is the HTML document the worker made the PDF from (`<key>.look.html`, kept with `DOC_JOBD_DUMP_PARTS`). In it each definition's paragraph of uses holds links
`<a href="#use-en-luk-3-grace">3</a>` to a word link's `<span id="use-en-luk-3-grace">` in a chapter's word list. In the PDF those are link annotations (Prince and WeasyPrint both
write them) with a destination page and a point. The check, for each such link in reading order:

  * the annotation is there (the PDF has exactly as many such annotations as the HTML has use links) and its text is the link's text (the chapter number);
  * it has a destination, on a page before the definitions (the lists are before the block);
  * the word of the entry is printed on the destination page within `NEAR_PT` points of the destination point, that is, the link lands on the chapter's word list at the word;
  * the links of one entry go to pages that do not go back (the chapters of a book ascend, the books are in the order of the document).

Needs pymupdf. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import importlib
import re
import sys
from dataclasses import dataclass, field
from html.parser import HTMLParser
from pathlib import Path

NEAR_PT = 120.0  # how far above or below the destination point the word may be (the point is the top of the element's box; the word is on a line of the list)
SAMPLE = 400  # the most links whose destination is read (a document has thousands; every one is counted, a sample is read)


@dataclass
class Expected:
    """A use link in the HTML: the entry it is in, its text, the id it points at and the word that id's list link shows."""

    entry: str
    text: str
    target: str
    word: str = ""


@dataclass
class HtmlLinks(HTMLParser):
    """The use links of a look HTML document, in order, and the word each target id shows."""

    entry: str = ""
    links: list[Expected] = field(default_factory=list)
    words: dict[str, str] = field(default_factory=dict)
    _in_h2: bool = False
    _h2_text: str = ""
    _span_id: str = ""
    _href: str = ""
    _link_text: str = ""
    _word_text: str = ""

    def __post_init__(self) -> None:
        HTMLParser.__init__(self, convert_charrefs=True)

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        a = {k: v or "" for k, v in attrs}
        if tag == "h2":
            self._in_h2, self._h2_text = True, ""
        elif tag == "span" and a.get("id", "").startswith("use-"):
            self._span_id, self._word_text = a["id"], ""
        elif tag == "a" and a.get("href", "").startswith("#use-"):
            self._href, self._link_text = a["href"][1:], ""

    def handle_endtag(self, tag: str) -> None:
        if tag == "h2":
            self._in_h2 = False
            self.entry = self._h2_text.strip()
        elif tag == "span" and self._span_id:
            self.words[self._span_id] = self._word_text.strip()
            self._span_id = ""
        elif tag == "a" and self._href:
            self.links.append(Expected(self.entry, self._link_text.strip(), self._href))
            self._href = ""

    def handle_data(self, data: str) -> None:
        if self._in_h2:
            self._h2_text += data
        if self._span_id:
            self._word_text += data
        if self._href:
            self._link_text += data


@dataclass
class Report:
    expected: int = 0
    found: int = 0
    checked: int = 0
    max_gap_pt: float = 0.0
    problems: list[str] = field(default_factory=list)

    def ok(self) -> bool:
        return not self.problems


def expected_links(html: str) -> list[Expected]:
    parser = HtmlLinks()
    parser.feed(html)
    for e in parser.links:
        e.word = parser.words.get(e.target, "")
    return parser.links


def clean(word: str) -> str:
    return re.sub(r"[^\w]", "", word, flags=re.UNICODE).lower()


def check(pdf: Path, html: str, heading: str = "Used in") -> Report:
    """`heading` is the words of the heading of the paragraph of uses in the document's language (English here): the links before the first page that has it are not looked at
    (a footnote's number links back to the note's place too)."""
    mu = importlib.import_module("pymupdf")
    report = Report()
    want = expected_links(html)
    report.expected = len(want)
    if not want:
        report.problems.append("the HTML has no use link: nothing to check")
        return report
    doc = mu.open(str(pdf))
    # the use links in the PDF: internal links whose text is a number (or chapter:verse) on a page that has the words of a paragraph of uses, going to an earlier page
    found: list[tuple[int, float, float, str, int, float, str]] = []  # page, y, x, text, destination page, destination y, the destination's name (named destinations)
    first = next((n for n in range(len(doc)) if heading in doc[n].get_text()), None)
    if first is None:
        report.problems.append(f"no page has the heading {heading!r}")
        return report
    for n in range(first, len(doc)):
        page = doc[n]
        for link in page.get_links():
            # Prince writes explicit destinations (a page and a point), WeasyPrint named ones (the id of the element), which pymupdf resolves to a page and a point too
            if link.get("kind") not in (mu.LINK_GOTO, mu.LINK_NAMED) or link.get("page", -1) < 0 or link["page"] >= n:
                continue
            rect = link["from"]
            # the words whose centre is in the annotation's box (a box is as tall as its line, and a clip would bring in the glyph parts of the lines above and below)
            inside = [w for w in page.get_text("words") if rect.x0 <= (w[0] + w[2]) / 2 <= rect.x1 and rect.y0 <= (w[1] + w[3]) / 2 <= rect.y1]
            text = " ".join(str(w[4]) for w in sorted(inside, key=lambda w: (w[1], w[0]))).strip(",;. ")  # the separator after a link is part of the word the text layer reads
            if re.fullmatch(r"\d+(:\d+)?", text):
                name = str(link.get("nameddest") or "")
                to_y = float(link["to"].y)
                if name:
                    to_y = float(doc[int(link["page"])].rect.height) - to_y  # a named destination's point is in the PDF's own coordinates (from the bottom edge), an explicit one's is pymupdf's (from the top)
                found.append((n, rect.y0, rect.x0, text, int(link["page"]), to_y, name))
    found.sort(key=lambda f: (f[0], round(f[1]), f[2]))
    report.found = len(found)
    if len(found) != len(want):
        report.problems.append(f"the HTML has {len(want)} use links and the PDF has {len(found)} link annotations that go back to an earlier page with a number as text")
        return report
    step = max(1, len(want) // SAMPLE)
    last_page: dict[str, int] = {}
    for i, (exp, got) in enumerate(zip(want, found)):
        _, _, _, text, dest_page, dest_y, name = got
        if name and name != exp.target:
            report.problems.append(f"{exp.entry!r} {exp.text!r}: the link goes to {name!r}, the HTML's is {exp.target!r}")
        if text != exp.text:
            report.problems.append(f"link {i + 1} of {exp.entry!r}: the annotation's text is {text!r}, the HTML's is {exp.text!r}")
        if exp.entry in last_page and dest_page < last_page[exp.entry]:
            report.problems.append(f"{exp.entry!r}: the link {exp.text!r} goes to page {dest_page + 1}, before the page {last_page[exp.entry] + 1} of the link before it")
        last_page[exp.entry] = dest_page
        if i % step:
            continue
        report.checked += 1
        needle = clean(exp.word.split()[0]) if exp.word.split() else ""
        page = doc[dest_page]
        gaps = [abs(float(w[1]) - dest_y) for w in page.get_text("words") if clean(str(w[4])) == needle]
        if not needle:
            report.problems.append(f"{exp.target}: the HTML has no word at the target")
        elif not gaps:
            report.problems.append(f"{exp.entry!r} {exp.text!r}: the word {exp.word!r} is not on the destination page {dest_page + 1}")
        elif min(gaps) > NEAR_PT:
            report.problems.append(f"{exp.entry!r} {exp.text!r}: the destination point is {min(gaps):.0f} pt from the word {exp.word!r} on page {dest_page + 1}")
        else:
            report.max_gap_pt = max(report.max_gap_pt, min(gaps))
    return report


def main(argv: list[str]) -> int:
    report = check(Path(argv[0]), Path(argv[1]).read_text(encoding="utf-8"))
    print(f"use links: {report.expected} in the HTML, {report.found} annotations in the PDF, {report.checked} destinations read, the farthest {report.max_gap_pt:.0f} pt from its word")
    for p in report.problems[:20]:
        print("PROBLEM:", p)
    return 0 if report.ok() else 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
