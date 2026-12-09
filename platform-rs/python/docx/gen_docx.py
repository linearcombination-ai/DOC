"""Template-free docx from the core's proposed-look parts (P3b).

    python gen_docx.py PARTS.json OUT.docx [--book Matthew] [--title1 ...] [--title2 ...]

The base document (styles, numbering, front matter, header and footer parts) is written from the style
table in `profile_look.py` by `base_docx.build_base`, with no template file and no docxtpl; the body is built
here from the semantic classes the core emits (`h1.resource-title`, `p.indented`, `p.ulb-text`, ...), mapped
to styles by one table (`STYLE_FOR`). The same table drives the PDF CSS (`style_table.css`).
Links: `<a href="#id">` becomes an internal hyperlink to a bookmark written at the element carrying that `id` (the way the PDF links; a link whose
target is not in the document, or is not written, is plain text and a warning), `<a href="https://...">` an external one (one relationship per distinct URL).
Sections are cut at the resource titles by `plan_sections` (a book-name title directly followed by the resource title shares its section, adjacent runs of
one resource are one section), each with a static running header naming its resource: the full book name (left), the resource (center), the chapter (right).
What it does not do is listed in the report (no highlights).
mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
import datetime
import hashlib
import io
import json
import re
import sys
import zipfile
from html.parser import HTMLParser
from pathlib import Path
from xml.sax.saxutils import escape

sys.path.insert(0, str(Path(__file__).parent))
import base_docx  # noqa: E402
from profile_look import LOOK  # noqa: E402
from style_table import styles_xml  # noqa: E402

# (tag, class) -> style id. One table; the CSS selectors in profile_look.py are the same keys.
STYLE_FOR: dict[tuple[str, str], str] = {
    ("h1", "resource-title"): "Heading1",
    ("h2", ""): "Heading2", ("h2", "tn-verse-ref"): "Heading2",
    ("h3", ""): "Heading3",
    ("h4", ""): "Heading4", ("h4", "tn-note"): "Heading4", ("h4", "bc-question"): "Heading4",
    ("h5", ""): "Heading5",
    ("p", ""): "Normal", ("p", "indented"): "IndentedDefinitionText", ("p", "tw-list"): "Normal", ("p", "line-space"): "LineSpace",
    ("p", "verse-notice"): "Normal",
    ("p", "ulb-text"): "UlbText", ("p", "ulb-poetry-1"): "UlbPoetry1", ("p", "ulb-poetry-2"): "UlbPoetry2",
    ("p", "ulb-chapter-num"): "UlbChapterNumber",
    ("p", "doc-note"): "NoteText",
    ("li", "num-2"): "ListNumber2", ("li", "num-3"): "ListNumber3", ("li", "bullet-3"): "ListBullet3",
}
BLOCKS = {"h1", "h2", "h3", "h4", "h5", "h6", "p", "li"}
PAGE_BREAK_CLASS = "page-break-before"  # a title that starts a page (doc_model::model::PAGE_BREAK_CLASS)
FRAME = '<w:framePr w:dropCap="drop" w:lines="2" w:hSpace="72" w:wrap="around" w:vAnchor="text" w:hAnchor="text"/>'


LINK_RPR = '<w:rStyle w:val="PlainHyperlinkChar0"/>'
# a cross-reference link (a Translation Notes reference to another note, a Translation Words link in a note) is a real internal hyperlink with no character style
# (captain: no underline and no colour on these in Word)
XREF_CLASS = "doc-xref"
# a footnote or cross reference of a Bible chapter: its paragraph (`p.doc-note`, style NoteText), its caller (`sup.doc-note-caller`, character style NoteCaller, in the text
# and at the head of the note) and, inside a note's paragraph only, `b` (the reference at its head) and `i` (a quotation or alternate translation)
NOTE_CLASS = "doc-note"
NOTE_CALLER_CLASS = "doc-note-caller"


def bookmark_name(anchor: str) -> str:
    """A Word bookmark name for an HTML id: letters, digits and underscores only, at most 40 characters, unique per id."""
    return "b_" + re.sub(r"[^A-Za-z0-9]", "_", anchor)[:24] + "_" + hashlib.sha1(anchor.encode("utf-8")).hexdigest()[:8]


class Body(HTMLParser):
    """Turns the parts' HTML into body paragraphs. Run it twice: the first run (`linked=None`: every id is bookmarked) finds the ids that a bookmark can
    be written for (`written`) and the anchors that are linked to; the second writes bookmarks for the linked ids and hyperlinks only for the links
    whose bookmark it writes."""

    def __init__(self, known_ids: frozenset[str] = frozenset(), linked: frozenset[str] | None = frozenset()) -> None:
        super().__init__(convert_charrefs=True)
        self.xml: list[str] = []
        self.cur: tuple[str, str] | None = None
        self.page_break = False  # the open block's class has the page break word (a title that starts a page: the Translation Words definitions block)
        self.implicit = False  # the open paragraph is the one that text outside any block opened (`_open_implicit`), not one a block tag opened
        self.runs: list[str] = []
        self.sup = False
        self.sup_caller = False  # the sup being read is a note caller
        self.bold = False  # inside a note paragraph: the text is in a `b`
        self.italic = False  # ... or in an `i`
        self.list_num_id = 0
        self.next_num_id = 20
        self.nums: list[int] = []
        self.list_kind = ""
        self.warnings: list[str] = []
        self.known_ids = known_ids
        self.linked = linked  # None: every id counts as linked (the first run)
        self.written: set[str] = set()  # the ids that got a bookmark (the first holder of an id wins: one bookmark per name)
        self.anchors: set[str] = set()  # every "#id" link target seen
        self.externals: dict[str, str] = {}  # url -> relationship id
        self.cur_ids: list[str] = []
        self.pending_ids: list[str] = []
        self.cur_text: list[str] = []
        self.bookmark_id = 100
        self.link_start = -1
        self.link_target = ""
        self.link_plain = False
        self.link_dead = ""  # the id of an internal link that has no bookmark to go to
        self.dead: set[str] = set()  # the ids of the internal links left as text (reported by `dead_link_warnings`, never one line per link)
        # one entry per body paragraph written: ("title", the resource title), ("space", "") for a line space, ("content", "") for the rest
        self.kinds: list[tuple[str, str]] = []
        self.has_chapter = False  # a paragraph in the chapter style was written: the running header's STYLEREF field has something to read
        self.cur_book = ""  # the book name of the part being fed (the running header's left text); set by the caller before each part
        self.books: list[str] = []  # the book name of each entry of `kinds`

    def _note_id(self, value: str) -> None:
        (self.cur_ids if self.cur is not None else self.pending_ids).append(value)

    # numbering: every <ol> gets its own w:num so numbering restarts at 1
    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        cls = next((v or "" for k, v in attrs if k == "class"), "")
        if tag in ("ol", "ul"):
            self.list_kind = tag
            if tag == "ol":
                self.list_num_id = self.next_num_id
                self.nums.append(self.list_num_id)
                self.next_num_id += 1
        elif tag in BLOCKS:
            self.end_implicit()
            self.cur = (tag, cls.split()[0] if cls else "")
            self.page_break = PAGE_BREAK_CLASS in cls.split()
            self.runs = []
            self.cur_text = []
            self.cur_ids, self.pending_ids = self.pending_ids, []
        elif tag == "sup":
            self.sup = True
            self.sup_caller = NOTE_CALLER_CLASS in cls.split()
        elif tag in ("b", "i") and self.cur == ("p", NOTE_CLASS):
            if tag == "b":
                self.bold = True
            else:
                self.italic = True
        elif tag == "br":
            self.runs.append("<w:r><w:br/></w:r>")
        elif tag == "a" and self.cur is not None:
            self.link_start = len(self.runs)
            self.link_dead = ""
            self.link_plain = XREF_CLASS in cls.split()
            self.link_target = self._link_target(next((v or "" for k, v in attrs if k == "href"), ""))
        for key, value in attrs:
            if key == "id" and value:
                self._note_id(value)

    def _link_target(self, href: str) -> str:
        """`#id` stays as it is (checked later), an external URL is registered; anything else has no target (plain text)."""
        if href.startswith("#") and len(href) > 1:
            self.anchors.add(href[1:])
            if href[1:] not in self.known_ids:
                self.link_dead = href[1:]  # no bookmark will be written for it: plain text, not a link
                return ""
            return href
        if re.match(r"(https?://|mailto:)", href):
            return self.externals.setdefault(href, f"rIdX{len(self.externals) + 1}")
        return ""

    def handle_endtag(self, tag: str) -> None:
        if tag == "sup":
            self.sup = False
            self.sup_caller = False
        elif tag == "b":
            self.bold = False
        elif tag == "i":
            self.italic = False
        elif tag == "a":
            self._end_link()
        elif tag in ("ol", "ul"):
            self.list_kind = ""
        elif tag in BLOCKS and self.cur and self.cur[0] == tag:
            self._end_link()
            self._emit()
            self.cur = None

    def _end_link(self) -> None:
        if self.link_start < 0:
            return
        start, target, dead = self.link_start, self.link_target, self.link_dead
        self.link_start = -1
        self.link_target = ""
        self.link_dead = ""
        inner = self.runs[start:]
        if not inner:
            return
        if dead:
            self.dead.add(dead)
            return
        if not target:
            return
        if target.startswith("#"):
            open_tag = f'<w:hyperlink w:anchor="{bookmark_name(target[1:])}" w:history="1">'
        else:
            open_tag = f'<w:hyperlink r:id="{target}" w:history="1">'
        self.runs[start:] = [open_tag + "".join(inner) + "</w:hyperlink>"]

    def _open_implicit(self) -> None:
        """Text outside any block (the verse layouts' `<span class="verse"><span class="verse">text</span></span>` is a part of its own) opens a Normal paragraph, as
        html4docx does (`add_paragraph` when text arrives and no paragraph is open); it takes the ids waiting for the next block, as a block would."""
        self.cur = ("p", "")
        self.implicit = True
        self.runs = []
        self.cur_text = []
        self.cur_ids, self.pending_ids = self.pending_ids, []

    def end_part(self) -> None:
        """Call after feeding each part (a part is one `add_html_to_document` call of DOC's Python): text at the end of the part that the parser still holds is handed
        over, and the paragraph that text outside a block opened ends; html4docx writes it stripped, so the white space the part has around the text is not in it."""
        self.close()
        self.end_implicit()

    def end_implicit(self) -> None:
        if not self.implicit:
            return
        self.implicit = False
        end = "</w:t></w:r>"
        while self.runs and self.runs[-1].endswith(end):
            body = self.runs[-1][: -len(end)]
            at = body.rfind(">")
            text = body[at + 1 :]
            kept = text.rstrip()
            if kept == text:
                break
            if not kept:
                self.runs.pop()
                continue
            self.runs[-1] = body[: at + 1] + kept + end
            break
        self._end_link()
        self._emit()
        self.cur = None

    def handle_data(self, data: str) -> None:
        if self.cur is None:
            if not data.strip():
                return
            self._open_implicit()
        for piece in re.split(r"(\t)", data):
            if piece == "\t":
                self.runs.append("<w:r><w:tab/></w:r>")
            elif piece:
                text = piece.replace("\n", " ")
                if not text.strip() and not self.runs:
                    continue
                if self.implicit and not self.runs:
                    text = text.lstrip()
                rpr = ""
                if self.sup and self.sup_caller:
                    rpr += '<w:rStyle w:val="NoteCaller"/>'
                elif self.sup:
                    rpr += '<w:rStyle w:val="VerseNumber"/>'
                elif self.link_start >= 0 and self.link_target and not self.link_plain:
                    rpr += LINK_RPR
                if self.bold:
                    rpr += "<w:b/>"
                if self.italic:
                    rpr += "<w:i/>"
                if self.cur == ("p", "verse-notice"):
                    # the notice for a language with no verse text: Normal, with the quiet look on its runs (no style of its own, so no other document changes)
                    rpr += '<w:i/><w:color w:val="767676"/><w:sz w:val="18"/>'
                rpr = f"<w:rPr>{rpr}</w:rPr>" if rpr else ""
                self.runs.append(f'<w:r>{rpr}<w:t xml:space="preserve">{escape(text)}</w:t></w:r>')
                self.cur_text.append(text)

    def _bookmarks(self) -> str:
        out = ""
        for anchor in self.cur_ids:
            if (self.linked is None or anchor in self.linked) and anchor not in self.written:
                self.written.add(anchor)
                self.bookmark_id += 1
                out += f'<w:bookmarkStart w:id="{self.bookmark_id}" w:name="{bookmark_name(anchor)}"/><w:bookmarkEnd w:id="{self.bookmark_id}"/>'
        return out

    def _emit(self) -> None:
        assert self.cur
        tag, cls = self.cur
        style = STYLE_FOR.get((tag, cls)) or STYLE_FOR.get((tag, ""))
        if style is None:
            self.warnings.append(f"no style for <{tag} class={cls!r}>")
            style = "Normal"
        ppr = f'<w:pStyle w:val="{style}"/>'
        if self.page_break and style == "Heading1":
            ppr += "<w:pageBreakBefore/>"  # after w:pStyle (and w:keepNext), before w:framePr, w:numPr and w:bidi: the schema's order
        if style == "UlbChapterNumber":
            self.has_chapter = True
            ppr += f'<w:keepNext/>{FRAME}'
        if tag == "li":
            num = self.list_num_id if self.list_kind == "ol" else (3 if cls == "bullet-3" else 3)
            ppr += f'<w:numPr><w:ilvl w:val="0"/><w:numId w:val="{num}"/></w:numPr>'
        runs = "".join(self.runs)
        if style == "LineSpace":
            runs = ""
        marks = self._bookmarks()
        if style == "Heading1" or runs.strip() or marks or style in ("LineSpace",):
            if style == "Heading1" and cls == "resource-title":
                self.kinds.append(("title", "".join(self.cur_text).strip()))
            else:
                self.kinds.append(("space" if style == "LineSpace" else "content", ""))
            self.books.append(self.cur_book)
            self.xml.append(f"<w:p><w:pPr>{ppr}</w:pPr>{marks}{runs}</w:p>")


def numbering_patch(xml: str, nums: list[int]) -> str:
    """Add abstractNums for List Number 2/3 (and a bullet at level 3) and one w:num per ordered list."""
    def lvl(fmt: str, text: str, left: int, font: str = "") -> str:
        rpr = f'<w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}" w:hint="default"/></w:rPr>' if font else ""
        return (f'<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="{fmt}"/><w:lvlText w:val="{text}"/>'
                f'<w:lvlJc w:val="left"/><w:pPr><w:ind w:left="{left}" w:hanging="360"/></w:pPr>{rpr}</w:lvl>')
    abstract = (
        f'<w:abstractNum w:abstractNumId="10"><w:nsid w:val="5A00000A"/><w:multiLevelType w:val="singleLevel"/>{lvl("decimal", "%1.", 720)}</w:abstractNum>'
    )
    nums_xml = "".join(f'<w:num w:numId="{n}"><w:abstractNumId w:val="10"/></w:num>' for n in nums)
    first_num = xml.index("<w:num ")
    return xml[:first_num] + abstract + xml[first_num:].replace("</w:numbering>", nums_xml + "</w:numbering>")


MAX_DEAD_LINK_WARNINGS = 3


def dead_link_warnings(dead: set[str]) -> list[str]:
    """One warning for each of the first few (sorted) ids that a link points at and the document does not have, then one line for the rest: a whole
    Bible has thousands, and the report (the worker's one-line answer, the findings) must stay small."""
    ids = sorted(dead)
    out = [f"internal link to #{i} has no target in the document; left as text" for i in ids[:MAX_DEAD_LINK_WARNINGS]]
    if len(ids) > MAX_DEAD_LINK_WARNINGS:
        out.append(f"{len(ids) - MAX_DEAD_LINK_WARNINGS} more internal links have no target in the document; left as text")
    return out


def header_rid(book: str, title: str, headers: list[tuple[str, str]]) -> str:
    return f"rIdHR{headers.index((book, title))}" if title else "rIdH2"


def with_section_break(paragraph: str, sect_pr: str) -> str:
    """The paragraph, now also the last one of its section (the section's properties live in its paragraph properties)."""
    return paragraph.replace("</w:pPr>", sect_pr + "</w:pPr>", 1)


def plan_sections(kinds: list[tuple[str, str]], books: list[str] | None = None) -> tuple[list[str], list[int]]:
    """Cut the body into continuous sections at the resource titles, so the running header names the resource of the page, never a later one.

    `kinds` has one entry per body paragraph: ("title", the Heading 1 text), ("space", "") for a line-space paragraph, ("content", "") for the rest.
    Returns (the header label of every section, the index of the last paragraph of every section but the last). Rules:
    * a title that follows content starts a new section labelled with its text, unless the section already has that label (two runs of one resource
      are one section);
    * titles that follow each other with nothing but line spaces between (a book name, then the resource title) share one section, labelled with the
      last of them, so a page never carries a title that has no content of its own;
    * content before the first title belongs to a first section with the label "" (the header names no resource).
    """
    labels, _books, ends = plan_sections_by_book(kinds, books)
    return labels, ends


def plan_sections_by_book(kinds: list[tuple[str, str]], books: list[str] | None = None) -> tuple[list[str], list[str], list[int]]:
    """[`plan_sections`] when the running header also names a book: `books` has the book name of every entry of `kinds` (None: one book throughout).
    Returns (the label of every section, the book name of every section, the index of the last paragraph of every section but the last).
    A section has one book: it is the book of its title (of its first content when it has no title yet), and content of another book after content
    ends the section and starts one with the same label and the new book (a chapter of the next language); a title of another book than the section's
    does the same. A section before the first title has no label and the header of the document's own book."""
    labels = [""]
    sbooks = [books[0] if books else ""]
    ends: list[int] = []
    has_content = False
    for i, (kind, label) in enumerate(kinds):
        b = books[i] if books else ""
        if kind == "content":
            if not has_content:
                if labels[-1]:
                    sbooks[-1] = b
            elif labels[-1] and b != sbooks[-1]:
                ends.append(i - 1)
                labels.append(labels[-1])
                sbooks.append(b)
            has_content = True
        elif kind == "title":
            if not has_content:
                labels[-1] = label
                sbooks[-1] = b
            elif label != labels[-1] or b != sbooks[-1]:
                ends.append(i - 1)
                labels.append(label)
                sbooks.append(b)
                has_content = False
    return labels, sbooks, ends


def build(parts: list[dict[str, object]], book: str, title1: str, title2: str, year: int, generated_on: str | None = None) -> tuple[bytes, list[str]]:
    """The package and its warnings. `year` is the copyright year of the license line: the year of the generation date, given by the caller.
    `generated_on` is the footer's "Generated on ..." line as printed (None: no such line).

    `book` is the book of the document as a whole (the cover's running header). A part may carry `book_name`, the book's name in the language the part is
    made for: the running header of its page names that book (a part without one keeps the name of the part before it, the first the document's `book`)."""
    contents: list[str] = []
    part_books: list[str] = []
    current = book
    for part in parts:
        c = part.get("content")
        if not isinstance(c, str):
            continue
        named = part.get("book_name")
        if isinstance(named, str) and named:
            current = named
        contents.append(c)
        part_books.append(current)
    probe = Body(frozenset(), None)
    for c in contents:
        probe.feed(c)
        probe.end_part()
    probe.close()
    p = Body(frozenset(probe.written), frozenset(probe.anchors & probe.written))
    for c, b in zip(contents, part_books):
        p.cur_book = b
        p.feed(c)
        p.end_part()
    p.close()

    labels, label_books, ends = plan_sections_by_book(p.kinds, p.books)
    # one header per (book, resource title): the same resource of another language's book has its own
    headers = list(dict.fromkeys((b, t) for b, t in zip(label_books, labels) if t))
    xml = list(p.xml)
    for i, last in enumerate(ends):
        xml[last] = with_section_break(xml[last], base_docx.sect(LOOK, False, header_rid(label_books[i], labels[i], headers), "rIdF2", continuous=i > 0))
    final_sect = base_docx.sect(LOOK, False, header_rid(label_books[-1], labels[-1], headers), "rIdF2", continuous=len(labels) > 1)

    base = base_docx.build_base(LOOK, title1, title2, "", book, [t for _, t in headers], year, [b for b, _ in headers], generated_on, p.has_chapter)
    zin = zipfile.ZipFile(io.BytesIO(base))
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        for info in zin.infolist():
            data = zin.read(info.filename)
            if info.filename == "word/document.xml":
                s = data.decode("utf-8")
                cut = s.rindex("<w:sectPr>")
                end = s.index("</w:sectPr>", cut) + len("</w:sectPr>")
                s = s[:cut] + "".join(xml) + final_sect + s[end:]
                data = s.encode("utf-8")
            elif info.filename == "word/styles.xml":
                data = styles_xml(LOOK).encode("utf-8")
            elif info.filename == "word/numbering.xml":
                data = numbering_patch(data.decode("utf-8"), p.nums).encode("utf-8")
            elif info.filename == "word/_rels/document.xml.rels" and p.externals:
                rels = "".join(
                    f'<Relationship Id="{rid}" Type="{base_docx.REL}/hyperlink" Target="{escape(url, {chr(34): "&quot;"})}" TargetMode="External"/>'
                    for url, rid in p.externals.items()
                )
                data = data.decode("utf-8").replace("</Relationships>", rels + "</Relationships>").encode("utf-8")
            z.writestr(info.filename, data)
    return out.getvalue(), p.warnings + dead_link_warnings(p.dead)


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("parts")
    ap.add_argument("out")
    ap.add_argument("--book", default="Matthew")
    ap.add_argument("--title1", default="English (English): Bible Commentary, Translation Notes, Translation Words, Unlocked Literal Bible")
    ap.add_argument("--title2", default="Matthew 1-2")
    ap.add_argument("--year", type=int, default=datetime.date.today().year, help="the copyright year (default: this year)")
    ap.add_argument("--generated-on", default=None, help='the footer\'s "Generated on ..." line as printed (default: none)')
    a = ap.parse_args(argv)
    parts = json.loads(Path(a.parts).read_text(encoding="utf-8"))
    data, warnings = build(parts, a.book, a.title1, a.title2, a.year, a.generated_on)
    Path(a.out).write_bytes(data)
    for w in sorted(set(warnings)):
        print("warning:", w, file=sys.stderr)
    print(f"wrote {a.out} ({len(data)} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
