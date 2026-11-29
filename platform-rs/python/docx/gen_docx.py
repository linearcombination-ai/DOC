"""Template-free docx from the core's proposed-look parts (P3b).

    python gen_docx.py PARTS.json OUT.docx [--book Matthew] [--title1 ...] [--title2 ...]

The base document (styles, numbering, front matter, header and footer parts) is written from the style
table in `profile_look.py` by `base_docx.build_base`, with no template file and no docxtpl; the body is built
here from the semantic classes the core emits (`h1.resource-title`, `p.indented`, `p.ulb-text`, ...), mapped
to styles by one table (`STYLE_FOR`). The same table drives the PDF CSS (`style_table.css`).
Links: `<a href="#id">` becomes an internal hyperlink to a bookmark written at the element carrying that `id` (the way the PDF links),
`<a href="https://...">` an external one. One section per resource run (`h1.resource-title`), each with a static running header naming its resource.
What it does not do is listed in the report (no highlights).
mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import argparse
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
    ("p", "ulb-text"): "UlbText", ("p", "ulb-poetry-1"): "UlbPoetry1", ("p", "ulb-poetry-2"): "UlbPoetry2",
    ("p", "ulb-chapter-num"): "UlbChapterNumber",
    ("li", "num-2"): "ListNumber2", ("li", "num-3"): "ListNumber3", ("li", "bullet-3"): "ListBullet3",
}
BLOCKS = {"h1", "h2", "h3", "h4", "h5", "h6", "p", "li"}
FRAME = '<w:framePr w:dropCap="drop" w:lines="2" w:hSpace="72" w:wrap="around" w:vAnchor="text" w:hAnchor="text"/>'


LINK_RPR = '<w:rStyle w:val="PlainHyperlinkChar0"/>'


def bookmark_name(anchor: str) -> str:
    """A Word bookmark name for an HTML id: letters, digits and underscores only, at most 40 characters, unique per id."""
    return "b_" + re.sub(r"[^A-Za-z0-9]", "_", anchor)[:24] + "_" + hashlib.sha1(anchor.encode("utf-8")).hexdigest()[:8]


class Body(HTMLParser):
    """Turns the parts' HTML into body paragraphs. Run it twice: the first run (no arguments) only finds the ids and the anchors that are
    linked to; the second (with both) writes bookmarks for the linked ids and hyperlinks for the links that have somewhere to go."""

    def __init__(self, known_ids: frozenset[str] = frozenset(), linked: frozenset[str] = frozenset()) -> None:
        super().__init__(convert_charrefs=True)
        self.xml: list[str] = []
        self.cur: tuple[str, str] | None = None
        self.runs: list[str] = []
        self.sup = False
        self.list_num_id = 0
        self.next_num_id = 20
        self.nums: list[int] = []
        self.list_kind = ""
        self.warnings: list[str] = []
        self.known_ids = known_ids
        self.linked = linked
        self.ids: set[str] = set()  # every id seen
        self.anchors: set[str] = set()  # every "#id" link target seen
        self.externals: dict[str, str] = {}  # url -> relationship id
        self.cur_ids: list[str] = []
        self.pending_ids: list[str] = []
        self.cur_text: list[str] = []
        self.bookmark_id = 100
        self.link_start = -1
        self.link_target = ""
        self.sections: list[tuple[int, str]] = []  # (index in xml of the Heading 1 paragraph, its text): where a resource run starts

    def _note_id(self, value: str) -> None:
        self.ids.add(value)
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
            self.cur = (tag, cls.split()[0] if cls else "")
            self.runs = []
            self.cur_text = []
            self.cur_ids, self.pending_ids = self.pending_ids, []
        elif tag == "sup":
            self.sup = True
        elif tag == "br":
            self.runs.append("<w:r><w:br/></w:r>")
        elif tag == "a" and self.cur is not None:
            self.link_start = len(self.runs)
            self.link_target = self._link_target(next((v or "" for k, v in attrs if k == "href"), ""))
        for key, value in attrs:
            if key == "id" and value:
                self._note_id(value)

    def _link_target(self, href: str) -> str:
        """`#id` stays as it is (checked later), an external URL is registered; anything else has no target (plain text)."""
        if href.startswith("#") and len(href) > 1:
            self.anchors.add(href[1:])
            return href
        if re.match(r"(https?://|mailto:)", href):
            return self.externals.setdefault(href, f"rIdX{len(self.externals) + 1}")
        return ""

    def handle_endtag(self, tag: str) -> None:
        if tag == "sup":
            self.sup = False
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
        start, target = self.link_start, self.link_target
        self.link_start = -1
        self.link_target = ""
        inner = self.runs[start:]
        if not inner or not target:
            return
        if target.startswith("#"):
            name = target[1:]
            if name not in self.known_ids:
                if self.known_ids:
                    self.warnings.append(f"link to #{name} has no target in the document (the PDF's link is dead too)")
                return
            open_tag = f'<w:hyperlink w:anchor="{bookmark_name(name)}" w:history="1">'
        else:
            open_tag = f'<w:hyperlink r:id="{target}" w:history="1">'
        self.runs[start:] = [open_tag + "".join(inner) + "</w:hyperlink>"]

    def handle_data(self, data: str) -> None:
        if self.cur is None:
            return
        for piece in re.split(r"(\t)", data):
            if piece == "\t":
                self.runs.append("<w:r><w:tab/></w:r>")
            elif piece:
                text = piece.replace("\n", " ")
                if not text.strip() and not self.runs:
                    continue
                rpr = ""
                if self.sup:
                    rpr += '<w:rStyle w:val="VerseNumber"/>'
                elif self.link_start >= 0 and self.link_target:
                    rpr += LINK_RPR
                rpr = f"<w:rPr>{rpr}</w:rPr>" if rpr else ""
                self.runs.append(f'<w:r>{rpr}<w:t xml:space="preserve">{escape(text)}</w:t></w:r>')
                self.cur_text.append(text)

    def _bookmarks(self) -> str:
        out = ""
        for anchor in self.cur_ids:
            if anchor in self.linked:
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
        if style == "UlbChapterNumber":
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
                self.sections.append((len(self.xml), "".join(self.cur_text).strip()))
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


def header_rid(title: str, titles: list[str]) -> str:
    return f"rIdHR{titles.index(title)}" if title else "rIdH2"


def with_section_break(paragraph: str, sect_pr: str) -> str:
    """The paragraph, now also the last one of its section (the section's properties live in its paragraph properties)."""
    return paragraph.replace("</w:pPr>", sect_pr + "</w:pPr>", 1)


def build(parts: list[dict[str, object]], book: str, title1: str, title2: str) -> tuple[bytes, list[str]]:
    contents = [c for c in (part.get("content") for part in parts) if isinstance(c, str)]
    probe = Body()
    for c in contents:
        probe.feed(c)
    probe.close()
    p = Body(frozenset(probe.ids), frozenset(probe.anchors & probe.ids))
    for c in contents:
        p.feed(c)
    p.close()

    # one section per resource run (a Heading 1 starts one); the pages before the first Heading 1 keep the default (empty) resource name
    starts: list[tuple[int, str]] = list(p.sections)
    if not starts or starts[0][0] > 0:
        starts.insert(0, (0, ""))
    else:
        starts[0] = (0, starts[0][1])
    titles = list(dict.fromkeys(t for _, t in starts if t))
    xml = list(p.xml)
    for i in range(len(starts) - 1):
        last = starts[i + 1][0] - 1
        xml[last] = with_section_break(xml[last], base_docx.sect(LOOK, False, header_rid(starts[i][1], titles), "rIdF2", continuous=i > 0))
    final_sect = base_docx.sect(LOOK, False, header_rid(starts[-1][1], titles), "rIdF2", continuous=len(starts) > 1)

    base = base_docx.build_base(LOOK, title1, title2, "", book, titles)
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
    return out.getvalue(), p.warnings


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("parts")
    ap.add_argument("out")
    ap.add_argument("--book", default="Matthew")
    ap.add_argument("--title1", default="English (English): Bible Commentary, Translation Notes, Translation Words, Unlocked Literal Bible")
    ap.add_argument("--title2", default="Matthew 1-2")
    a = ap.parse_args(argv)
    parts = json.loads(Path(a.parts).read_text(encoding="utf-8"))
    data, warnings = build(parts, a.book, a.title1, a.title2)
    Path(a.out).write_bytes(data)
    for w in sorted(set(warnings)):
        print("warning:", w, file=sys.stderr)
    print(f"wrote {a.out} ({len(data)} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
