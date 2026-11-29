"""Template-free docx from the core's proposed-look parts (P3b).

    python gen_docx.py PARTS.json OUT.docx [--book Matthew] [--title1 ...] [--title2 ...]

The base document (styles, numbering, front matter, header and footer parts) is written from the style
table in `profile_look.py` by `base_docx.build_base`, with no template file and no docxtpl; the body is built
here from the semantic classes the core emits (`h1.resource-title`, `p.indented`, `p.ulb-text`, ...), mapped
to styles by one table (`STYLE_FOR`). The same table drives the PDF CSS (`style_table.css`).
Links: `<a href="#id">` becomes an internal hyperlink to a bookmark written where an element carries that `id` (the way the PDF's
internal anchors work: Translation Words entries, cross-references); `<a href="https://...">` becomes an external hyperlink. An internal
link whose target is not in the document is left as plain text and reported as a warning.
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


REL_HYPERLINK = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink"
REL_HEADER = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header"
HEADER_CT = "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"
LINK_RPR = '<w:rPr><w:rStyle w:val="PlainHyperlinkChar0"/></w:rPr>'
ID_RE = re.compile(r"""\bid\s*=\s*(?:"([^"]*)"|'([^']*)')""")


def bookmark_name(anchor: str) -> str:
    """A Word bookmark name for an HTML id: letters, digits and underscores, starts with a letter, at most 40 characters, and the same id always
    gives the same name (a hash suffix keeps two ids that differ only in punctuation or length apart)."""
    safe = re.sub(r"[^A-Za-z0-9_]", "_", anchor)[:20]
    return f"doc_{safe}_{hashlib.sha1(anchor.encode('utf-8')).hexdigest()[:10]}"


def known_ids(parts: list[dict[str, object]]) -> set[str]:
    """Every `id` attribute value in the parts' HTML: the targets an internal link can point at."""
    found: set[str] = set()
    for part in parts:
        c = part.get("content")
        if isinstance(c, str):
            for m in ID_RE.finditer(c):
                found.add(m.group(1) or m.group(2) or "")
    found.discard("")
    return found


class Body(HTMLParser):
    def __init__(self, anchors: set[str] | None = None) -> None:
        super().__init__(convert_charrefs=True)
        self.anchors = anchors or set()
        self.cur_ids: list[str] = []  # ids seen inside the open block (and before it, when they sat on a wrapper element)
        self.bookmarked: set[str] = set()
        self.next_bookmark_id = 100
        self.link: tuple[str, str] | None = None  # ("anchor", bookmark name) or ("rid", relationship id) while inside an <a>
        self.link_runs: list[str] = []
        self.rels: list[tuple[str, str]] = []  # (relationship id, external URL)
        self.links_internal = 0
        self.links_external = 0
        self.xml: list[str] = []
        self.kinds: list[tuple[str, str]] = []  # per paragraph in `xml`: ("title", resource title) | ("space", "") | ("content", "")
        self.plain = ""
        self.cur: tuple[str, str] | None = None
        self.runs: list[str] = []
        self.sup = False
        self.list_num_id = 0
        self.next_num_id = 20
        self.nums: list[int] = []
        self.list_kind = ""
        self.warnings: list[str] = []

    # numbering: every <ol> gets its own w:num so numbering restarts at 1
    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        cls = next((v or "" for k, v in attrs if k == "class"), "")
        element_id = next((v or "" for k, v in attrs if k == "id"), "")
        if tag == "a":
            self._open_link(next((v or "" for k, v in attrs if k == "href"), ""))
        if tag in ("ol", "ul"):
            self.list_kind = tag
            if tag == "ol":
                self.list_num_id = self.next_num_id
                self.nums.append(self.list_num_id)
                self.next_num_id += 1
        elif tag in BLOCKS:
            self.cur = (tag, cls.split()[0] if cls else "")
            self.runs = []
            self.plain = ""
        elif tag == "sup":
            self.sup = True
        elif tag == "br":
            self._add("<w:r><w:br/></w:r>")
        if element_id:
            self.cur_ids.append(element_id)

    def _open_link(self, href: str) -> None:
        self.link = None
        if self.cur is None:
            return
        if href.startswith("#"):
            target = href[1:]
            if target in self.anchors:
                self.link = ("anchor", bookmark_name(target))
            else:
                self.warnings.append(f"internal link to #{target} has no target in the document; left as text")
        elif href.startswith(("http://", "https://", "mailto:")):
            rid = f"rIdLink{len(self.rels) + 1}"
            self.rels.append((rid, href))
            self.link = ("rid", rid)
        self.link_runs = []

    def _close_link(self) -> None:
        if self.link is not None:
            kind, value = self.link
            attr = "w:anchor" if kind == "anchor" else "r:id"
            if self.link_runs:
                self.runs.append(f'<w:hyperlink {attr}="{value}" w:history="1">{"".join(self.link_runs)}</w:hyperlink>')
                if kind == "anchor":
                    self.links_internal += 1
                else:
                    self.links_external += 1
        self.link = None
        self.link_runs = []

    def _add(self, run: str) -> None:
        (self.link_runs if self.link is not None else self.runs).append(run)

    def handle_endtag(self, tag: str) -> None:
        if tag == "a":
            self._close_link()
        elif tag == "sup":
            self.sup = False
        elif tag in ("ol", "ul"):
            self.list_kind = ""
        elif tag in BLOCKS and self.cur and self.cur[0] == tag:
            self._close_link()
            self._emit()
            self.cur = None

    def handle_data(self, data: str) -> None:
        if self.cur is None:
            return
        for i, piece in enumerate(re.split(r"(\t)", data)):
            if piece == "\t":
                self._add("<w:r><w:tab/></w:r>")
            elif piece:
                text = piece.replace("\n", " ")
                if not text.strip() and not self.runs and not self.link_runs:
                    continue
                rpr = LINK_RPR if self.link is not None else ('<w:rPr><w:rStyle w:val="VerseNumber"/></w:rPr>' if self.sup else "")
                self._add(f'<w:r>{rpr}<w:t xml:space="preserve">{escape(text)}</w:t></w:r>')
                self.plain += text
            _ = i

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
        if style == "Heading1" or runs.strip() or style in ("LineSpace",):
            self.xml.append(f"<w:p><w:pPr>{ppr}</w:pPr>{self._bookmarked(runs)}</w:p>")
            self.kinds.append(("title", self.plain.strip()) if style == "Heading1" else ("space", "") if style == "LineSpace" else ("content", ""))
        self.cur_ids = []

    def _bookmarked(self, runs: str) -> str:
        """The runs wrapped in one bookmark per `id` of the element (the target of an internal link), the first holder of an id wins."""
        starts, ends = "", ""
        for element_id in self.cur_ids:
            if element_id in self.bookmarked or element_id not in self.anchors:
                continue
            self.bookmarked.add(element_id)
            n = self.next_bookmark_id
            self.next_bookmark_id += 1
            starts += f'<w:bookmarkStart w:id="{n}" w:name="{bookmark_name(element_id)}"/>'
            ends += f'<w:bookmarkEnd w:id="{n}"/>'
        return f"{starts}{runs}{ends}"


def plan_sections(kinds: list[tuple[str, str]]) -> tuple[list[str], list[int]]:
    """Cut the body into continuous sections at the resource titles, so the running header can name the resource in force at the top of a page.

    `kinds` has one entry per body paragraph: ("title", the Heading 1 text), ("space", "") for a line-space paragraph, ("content", "") for the rest.
    Returns (the header label of every section, the index of the last paragraph of every section but the last). Rules:
    * a title that follows content starts a new section labelled with its text, unless the section already has that label (two runs of one resource
      are one section);
    * titles that follow each other with nothing but line spaces between (a book name, then the resource title) share one section, labelled with the
      last of them, so a page never carries a title that has no content of its own;
    * content before the first title belongs to a first section with the label "".
    """
    labels = [""]
    ends: list[int] = []
    has_content = False
    for i, (kind, label) in enumerate(kinds):
        if kind == "content":
            has_content = True
        elif kind == "title":
            if not has_content:
                labels[-1] = label
            elif label != labels[-1]:
                ends.append(i - 1)
                labels.append(label)
                has_content = False
    return labels, ends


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


def build(parts: list[dict[str, object]], book: str, title1: str, title2: str) -> tuple[bytes, list[str]]:
    base = base_docx.build_base(LOOK, title1, title2, "", book)
    p = Body(known_ids(parts))
    for part in parts:
        c = part.get("content")
        if isinstance(c, str):
            p.feed(c)
    p.close()
    labels, ends = plan_sections(p.kinds)
    header_ids: dict[str, str] = {}
    for label in labels:
        if label and label not in header_ids:
            header_ids[label] = f"rIdHL{len(header_ids) + 1}"

    def sect_for(index: int, continuous: bool) -> str:
        """The body section properties for section `index`: its resource's header part (header2 when it has no resource), the shared footer."""
        header = header_ids.get(labels[index], "rIdH2")
        return base_docx.sect(LOOK, False, header, "rIdF2", continuous)

    paragraphs = list(p.xml)
    for n, end in enumerate(ends):
        # the section that ends at paragraph `end` is section n; the first body section starts on a new page (after the cover), the others are continuous
        sect = sect_for(n, continuous=n > 0)
        paragraphs[end] = paragraphs[end].replace("</w:pPr>", f"{sect}</w:pPr>", 1)
    zin = zipfile.ZipFile(io.BytesIO(base))
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        for info in zin.infolist():
            data = zin.read(info.filename)
            if info.filename == "word/document.xml":
                s = data.decode("utf-8")
                cut = s.rindex("<w:sectPr>")
                s = s[:cut] + "".join(paragraphs) + sect_for(len(labels) - 1, len(labels) > 1) + s[cut:].split("</w:sectPr>", 1)[1]
                data = s.encode("utf-8")
            elif info.filename == "word/styles.xml":
                data = styles_xml(LOOK).encode("utf-8")
            elif info.filename == "word/numbering.xml":
                data = numbering_patch(data.decode("utf-8"), p.nums).encode("utf-8")
            elif info.filename == "word/_rels/document.xml.rels" and (p.rels or header_ids):
                rels = "".join(f'<Relationship Id="{rid}" Type="{REL_HYPERLINK}" Target="{escape(url, {chr(34): "&quot;"})}" TargetMode="External"/>' for rid, url in p.rels)
                rels += "".join(f'<Relationship Id="{rid}" Type="{REL_HEADER}" Target="headerL{n}.xml"/>' for n, rid in enumerate(header_ids.values(), 1))
                data = data.decode("utf-8").replace("</Relationships>", rels + "</Relationships>").encode("utf-8")
            elif info.filename == "[Content_Types].xml" and header_ids:
                overrides = "".join(f'<Override PartName="/word/headerL{n}.xml" ContentType="{HEADER_CT}"/>' for n in range(1, len(header_ids) + 1))
                data = data.decode("utf-8").replace("</Types>", overrides + "</Types>").encode("utf-8")
            z.writestr(info.filename, data)
        for n, label in enumerate(header_ids, 1):
            z.writestr(f"word/headerL{n}.xml", base_docx.running_header(book, label))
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
