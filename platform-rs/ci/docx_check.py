"""Checks on a finished docx, from its XML alone (no Word needed): the four things the captain asked to look at in Word.

    python ci/docx_check.py FILE.docx [--json]

Checks (each returns a list of problems; empty means it passed):
  title_page    the second language string on the title page has the same style, bold and size as the first (item 2)
  no_blank_page the text "Page left intentionally blank" is not in the document (item 8)
  headers       every body page's running header is three fields: the full book name (left), the current resource (center) and the chapter (right).
                The center is static text and is exactly the resource of the page's section: the last Heading 1 of the titles that open the section
                (a book-name title directly followed by the resource title is not a resource; an empty center before the first Heading 1), so a
                resource is never reported on pages before its own title and the center is never the book name (item 9; the captain's running
                header of `proposed doc format.docx`)
  links         every w:hyperlink has somewhere to go (a bookmark of that name, or an external relationship), and the document has some (item 10)

Standard library only. mypy --strict clean, no typing.Any.
"""

from __future__ import annotations

import json
import re
import sys
import zipfile
from dataclasses import dataclass, field
from pathlib import Path
from xml.etree import ElementTree as ET

W = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"
R = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}"
PKG = "{http://schemas.openxmlformats.org/package/2006/relationships}"


def text_of(el: ET.Element) -> str:
    return "".join(t.text or "" for t in el.iter(f"{W}t"))


@dataclass
class Section:
    header_rid: str
    continuous: bool
    first_h1: str  # text of the first Heading 1 paragraph in the section ("" if none)
    h1s: list[str] = field(default_factory=list)
    # the resource the section's pages belong to: the last Heading 1 before the section's first text paragraph ("" if the text comes first)
    label: str = ""
    has_text: bool = False


@dataclass
class Docx:
    document: ET.Element
    styles: ET.Element
    rels: dict[str, tuple[str, str, bool]]  # id -> (type suffix, target, external)
    parts: dict[str, bytes]

    @staticmethod
    def open(path: Path) -> Docx:
        with zipfile.ZipFile(path) as z:
            parts = {n: z.read(n) for n in z.namelist()}
        rels: dict[str, tuple[str, str, bool]] = {}
        for rel in ET.fromstring(parts["word/_rels/document.xml.rels"]).iter(f"{PKG}Relationship"):
            rels[rel.get("Id", "")] = (rel.get("Type", "").rsplit("/", 1)[-1], rel.get("Target", ""), rel.get("TargetMode") == "External")
        return Docx(ET.fromstring(parts["word/document.xml"]), ET.fromstring(parts["word/styles.xml"]), rels, parts)

    def body(self) -> ET.Element:
        body = self.document.find(f"{W}body")
        assert body is not None
        return body

    def paragraphs(self) -> list[ET.Element]:
        return list(self.body().iter(f"{W}p"))

    def style_of(self, p: ET.Element) -> str:
        s = p.find(f"{W}pPr/{W}pStyle")
        return s.get(f"{W}val", "") if s is not None else ""

    def style_props(self, style_id: str) -> tuple[bool, float]:
        """(bold, size in points) of a paragraph style, following basedOn."""
        bold, size = False, 11.0
        chain: list[ET.Element] = []
        wanted: str | None = style_id
        while wanted:
            found = next((s for s in self.styles.iter(f"{W}style") if s.get(f"{W}styleId") == wanted), None)
            if found is None:
                break
            chain.append(found)
            based = found.find(f"{W}basedOn")
            wanted = based.get(f"{W}val") if based is not None else None
        for st in reversed(chain):  # base first, derived last
            b = st.find(f"{W}rPr/{W}b")
            if b is not None:
                bold = b.get(f"{W}val", "1") not in ("0", "false")
            sz = st.find(f"{W}rPr/{W}sz")
            if sz is not None:
                size = int(sz.get(f"{W}val", "22")) / 2
        return bold, size

    def sections(self) -> list[Section]:
        """The sections of the document in order: those closed by a paragraph's sectPr and the final one."""
        out: list[Section] = []
        cur = Section("", False, "")

        def close(sect_pr: ET.Element) -> None:
            nonlocal cur
            ref = sect_pr.find(f"{W}headerReference")
            cur.header_rid = ref.get(f"{R}id", "") if ref is not None else ""
            typ = sect_pr.find(f"{W}type")
            cur.continuous = typ is not None and typ.get(f"{W}val") == "continuous"
            out.append(cur)
            cur = Section("", False, "")

        for p in self.body().findall(f"{W}p"):
            if self.style_of(p) == "Heading1":
                title = text_of(p).strip()
                cur.h1s.append(title)
                if not cur.first_h1:
                    cur.first_h1 = title
                if not cur.has_text:
                    cur.label = title
            elif text_of(p).strip():
                cur.has_text = True
            sp = p.find(f"{W}pPr/{W}sectPr")
            if sp is not None:
                close(sp)
        final = self.body().find(f"{W}sectPr")
        assert final is not None
        close(final)
        return out

    def header_text(self, rid: str) -> str:
        target = self.rels[rid][1]
        root = ET.fromstring(self.parts["word/" + target])
        return text_of(root)

    def is_running_header(self, rid: str) -> bool:
        """Whether the header part is a running header (book, tab, resource, tab, chapter slot) and not the title page's empty one. The chapter slot holds a STYLEREF field only
        when the document has a Bible chapter paragraph, so the field cannot tell the two apart: the two tabs do."""
        return "<w:tab/>" in self.parts["word/" + self.rels[rid][1]].decode("utf-8")

    def header_fields(self, rid: str) -> list[str]:
        """The running header's text split at its tabs: [left, center, right] (the chapter field's cached text is the right one)."""
        root = ET.fromstring(self.parts["word/" + self.rels[rid][1]])
        fields = [""]
        for el in root.iter():
            if el.tag == f"{W}tab":
                fields.append("")
            elif el.tag == f"{W}t":
                fields[-1] += el.text or ""
        return fields

    def heading_labels(self) -> list[tuple[str, str]]:
        """Every Heading 1 as (its text, the resource its page header names): a title directly followed by another (only empty paragraphs between), a
        book name before its resource title, shares the section of the title after it, so its label is that title's."""
        texts: list[str] = []
        joined: list[bool] = []  # joined[i]: no text paragraph between heading i and heading i + 1
        gap_has_text = False
        for p in self.paragraphs():
            if self.style_of(p) == "Heading1":
                if texts:
                    joined.append(not gap_has_text)
                texts.append(text_of(p).strip())
                gap_has_text = False
            elif text_of(p).strip():
                gap_has_text = True
        joined.append(False)
        labels: list[str] = [""] * len(texts)
        for i in range(len(texts) - 1, -1, -1):
            labels[i] = labels[i + 1] if joined[i] else texts[i]
        return list(zip(texts, labels, strict=True))

    def resource_titles(self) -> list[str]:
        """The Heading 1 texts that name a resource (a book name before its resource title is not one)."""
        return [text for text, label in self.heading_labels() if text == label]


def title_page(doc: Docx) -> list[str]:
    """The paragraphs before the first page break: Title-style paragraphs must agree (item 2)."""
    problems: list[str] = []
    titles: list[ET.Element] = []
    for p in doc.body().findall(f"{W}p"):
        if p.find(f"{W}r/{W}br") is not None:
            break
        if text_of(p).strip() and doc.style_of(p) in ("Title", "Subtitle"):
            titles.append(p)
    if not titles:
        return ["no title paragraph found"]
    first = titles[0]
    if doc.style_of(first) != "Title":
        problems.append(f"first title string has style {doc.style_of(first)!r}, not Title")
    ref = (doc.style_of(first), doc.style_props(doc.style_of(first)), first.find(f"{W}r/{W}rPr") is None)
    for later in titles[1:]:
        got = (doc.style_of(later), doc.style_props(doc.style_of(later)), later.find(f"{W}r/{W}rPr") is None)
        if got != ref:
            problems.append(f"title string {text_of(later)[:40]!r} differs from the first: {got} vs {ref}")
    return problems


def title_strings(doc: Docx) -> list[str]:
    """The text of the Title-style paragraphs before the first page break (the title page's language lines)."""
    out: list[str] = []
    for p in doc.body().findall(f"{W}p"):
        if p.find(f"{W}r/{W}br") is not None:
            break
        text = text_of(p).strip()
        if text and doc.style_of(p) == "Title":
            out.append(text)
    return out


def no_blank_page(doc: Docx) -> list[str]:
    return [f"found {t!r}" for t in ["intentionally blank"] if t in "".join(text_of(p) for p in doc.paragraphs())]


def headers(doc: Docx) -> list[str]:
    problems: list[str] = []
    secs = doc.sections()
    # the cover section(s) come first (title page, licence): those are the sections before the first one that has a
    # chapter-number field in its header; only body sections are checked
    body_secs = [s for s in secs if doc.is_running_header(s.header_rid)]
    if not body_secs:
        return ["no body section with a running header"]
    later = {h for t in body_secs for h in t.h1s}
    for i, s in enumerate(body_secs):
        raw = doc.parts["word/" + doc.rels[s.header_rid][1]].decode("utf-8")
        if 'STYLEREF  "heading 1"' in raw:
            problems.append(f"section {i}: the header still uses a STYLEREF field for the resource")
        fields = doc.header_fields(s.header_rid)
        if len(fields) != 3:
            problems.append(f"section {i}: header {fields!r} is not three fields (book, resource, chapter)")
            continue
        book, resource, _chapter = fields
        if not book:
            problems.append(f"section {i}: the header names no book on the left")
        if resource != s.label:
            problems.append(f"section {i}: header resource {resource!r} is not {s.label!r}, the resource of the section")
        if resource and resource == book:
            problems.append(f"section {i}: the header's resource {resource!r} is the book name")
        if not s.label and (named := [h for h in later if h and h in resource]):
            problems.append(f"section {i}: header {resource!r} names {named} before their first title")
        if i > 0 and not s.continuous:
            problems.append(f"section {i} does not start continuously (it would start a new page)")
    return problems


CHAPTER_STYLE = "ULB Chapter Number"


def chapter_field(doc: Docx) -> list[str]:
    """The running header's chapter slot is a `STYLEREF "ULB Chapter Number"` field if and only if the document has a paragraph in that style (the Bible's chapter numbers).
    Without one Word prints "Error! No text of specified style in document." in the header on every page (a document of Translation Words, Notes, Questions or the Bible
    Commentary alone); with one the field must be there (the chapter shown in the header). Also: the style the field names exists in styles.xml, whichever case."""
    problems: list[str] = []
    ids = {el.get(f"{W}styleId", "") for el in ET.fromstring(doc.parts["word/styles.xml"]).iter(f"{W}style") if (n := el.find(f"{W}name")) is not None and n.get(f"{W}val") == CHAPTER_STYLE}
    has_paragraph = any(doc.style_of(p) in ids for p in doc.paragraphs()) if ids else False
    refs = 0
    running = 0
    for name, data in sorted(doc.parts.items()):
        if not (name.startswith("word/header") and name.endswith(".xml")):
            continue
        raw = data.decode("utf-8")
        if f'STYLEREF  "{CHAPTER_STYLE}"' in raw:
            refs += 1
        if "<w:tab/>" in raw:
            running += 1
            if f'STYLEREF  "{CHAPTER_STYLE}"' not in raw and has_paragraph:
                problems.append(f"{name}: the document has chapter paragraphs but the header has no chapter field")
    if refs and not ids:
        problems.append(f'a header has STYLEREF "{CHAPTER_STYLE}" and styles.xml has no such style')
    if refs and not has_paragraph:
        problems.append(f'{refs} header parts have STYLEREF "{CHAPTER_STYLE}" and the document has no paragraph in that style: Word shows "Error! No text of specified style in document."')
    if not running:
        problems.append("no running header part found")
    return problems


def header_books(doc: Docx) -> list[str]:
    """The book names the body sections' headers show on the left, in the order of the sections, without repeats (one per language and book: each language's
    section names the book as that language writes it)."""
    names: list[str] = []
    for s in doc.sections():
        if not doc.is_running_header(s.header_rid):
            continue
        fields = doc.header_fields(s.header_rid)
        if fields and fields[0] not in names:
            names.append(fields[0])
    return names


def header_books_problems(doc: Docx, expected: set[str]) -> list[str]:
    """`expected`: the localized names of the book, one for each language of the document (what the book list of each language reports). Every name a
    header shows must be one of them, and every one of them must be shown."""
    shown = set(header_books(doc))
    problems = [f"a header shows {n!r}, which is no language's name for the book {sorted(expected)}" for n in sorted(shown - expected)]
    problems += [f"no header shows {n!r}, a language's name for the book" for n in sorted(expected - shown)]
    return problems


def links(doc: Docx) -> list[str]:
    problems: list[str] = []
    bookmarks = {b.get(f"{W}name", "") for b in doc.body().iter(f"{W}bookmarkStart")}
    hyper = list(doc.body().iter(f"{W}hyperlink"))
    if not hyper:
        problems.append("the document has no hyperlinks")
    for h in hyper:
        anchor, rid = h.get(f"{W}anchor"), h.get(f"{R}id")
        if anchor is not None and anchor not in bookmarks:
            problems.append(f"hyperlink to bookmark {anchor!r} has no bookmark")
        elif anchor is None and (rid is None or rid not in doc.rels or not doc.rels[rid][2]):
            problems.append(f"hyperlink {text_of(h)[:30]!r} has neither an anchor nor an external relationship")
        if not text_of(h).strip():
            problems.append("a hyperlink without text")
    return problems


def link_counts(doc: Docx) -> dict[str, int]:
    hyper = list(doc.body().iter(f"{W}hyperlink"))
    internal = sum(1 for h in hyper if h.get(f"{W}anchor") is not None)
    return {"internal": internal, "external": len(hyper) - internal, "bookmarks": len(list(doc.body().iter(f"{W}bookmarkStart")))}


# `Luke 1:1`, `Lucas 1:1-3`, `ལུཀཱ 1:1`: a book name, a space, chapter:verse (a range or a list after it)
VERSE_REF = re.compile(r"^.+ \d+:\d+(?:[-,\u2013]\d+)*$")


def style_counts(doc: Docx) -> dict[str, int]:
    """Paragraphs by style id."""
    counts: dict[str, int] = {}
    for p in doc.paragraphs():
        style = doc.style_of(p) or "Normal"
        counts[style] = counts.get(style, 0) + 1
    return counts


def tn_look(doc: Docx) -> list[str]:
    """The Proposed doc format's levels for the verse notes, in a document made of Translation Notes (alone or with a Bible, no Translation Questions: those keep DOC's own
    levels by decision): the verse reference is a Heading 2 and never a Heading 4, the note title a Heading 4 (so no Heading 5 is left), the note text Indented definition text.
    This is the check that fails when the look is not applied to the notes (it was not, whenever the verse heading carried an `id`, which is how the product writes it by default)."""
    problems: list[str] = []
    h2 = h4 = 0
    for p in doc.paragraphs():
        style, text = doc.style_of(p), text_of(p).strip()
        if style == "Heading2" and VERSE_REF.match(text):
            h2 += 1
        elif style == "Heading4" and VERSE_REF.match(text):
            h4 += 1
    counts = style_counts(doc)
    if h2 == 0:
        problems.append("no verse reference is a Heading 2")
    if h4:
        problems.append(f"{h4} verse references are Heading 4, DOC's own level: the Translation Notes look was not applied")
    if counts.get("Heading5", 0):
        problems.append(f"{counts['Heading5']} paragraphs are Heading 5 (the note titles should be Heading 4)")
    if counts.get("IndentedDefinitionText", 0) == 0:
        problems.append("no note text is Indented definition text")
    return problems


def tw_link_page(doc: Docx, url: str) -> list[str]:
    """A document of Translation Words only, in link mode, is not empty: a Heading 1 (the resource title) and a paragraph with a working external hyperlink to `url`, printed as its text."""
    problems: list[str] = []
    if not any(doc.style_of(p) == "Heading1" and text_of(p).strip() for p in doc.paragraphs()):
        problems.append("no Heading 1: the document has no resource title")
    found = False
    for h in doc.body().iter(f"{W}hyperlink"):
        rid = h.get(f"{R}id")
        if rid in doc.rels and doc.rels[rid][2] and doc.rels[rid][1] == url:
            found = True
            if url not in text_of(h):
                problems.append(f"the link to {url} does not print the address as its text: {text_of(h)!r}")
    if not found:
        problems.append(f"no hyperlink to {url}")
    return problems


def tw_block_styles(doc: Docx) -> dict[str, int]:
    """Paragraphs by style id in the definitions block (after the last Heading 1): printed by `ci/docx_looks.py` so a language whose articles have another shape is visible."""
    paragraphs = doc.paragraphs()
    titles = [i for i, p in enumerate(paragraphs) if doc.style_of(p) == "Heading1"]
    counts: dict[str, int] = {}
    for p in paragraphs[(titles[-1] + 1) if titles else 0 :]:
        style = doc.style_of(p) or "Normal"
        counts[style] = counts.get(style, 0) + 1
    return dict(sorted(counts.items()))


def tw_definitions(doc: Docx, page_break: bool) -> list[str]:
    """A document with the Translation Words definitions in it (`tw_mode` include or include_used): the block is the part of the body that starts at the LAST Heading 1 (the
    resource title the block has, after the chapters' word lists when the document has a Bible) and holds every entry: a Heading 2 each (the word), Heading 4 for the entry's
    sections, the bullets in the list style (a list item with no style is a plain paragraph with no bullet: the look Words-only requests used to have, where every entry was a
    Heading 3 and no bullet was drawn), Heading 4 sections with their text indented when the articles have sections, no Heading 3, and, with other content before it (`page_break`), the page break before the title (`w:pageBreakBefore`): a block that
    is the first title of the document has none to make."""
    problems: list[str] = []
    paragraphs = doc.paragraphs()
    titles = [i for i, p in enumerate(paragraphs) if doc.style_of(p) == "Heading1"]
    if not titles:
        return ["no Heading 1: the definitions have no resource title"]
    start = titles[-1]
    title = paragraphs[start]
    if not text_of(title).strip():
        problems.append("the Heading 1 of the definitions has no text")
    has_break = title.find(f"{W}pPr/{W}pageBreakBefore") is not None
    if page_break and not has_break:
        problems.append("the definitions' Heading 1 does not start a page (no w:pageBreakBefore)")
    if not page_break and has_break:
        problems.append("the definitions' Heading 1 starts a page although nothing comes before it")
    counts = tw_block_styles(doc)
    if counts.get("Heading2", 0) == 0:
        problems.append("no entry is a Heading 2")
    if counts.get("Heading3", 0):
        problems.append(f"{counts['Heading3']} paragraphs of the block are Heading 3 (the old level of an entry): the definitions' look was not applied")
    # the sections of an article are Heading 4 and the text under one is Indented definition text: a language's articles may have no section headings at all (a short article is a
    # paragraph), so this is asked only when there are Heading 4; the entry's own heading and the bullets are asked always
    if counts.get("Heading4", 0) and counts.get("IndentedDefinitionText", 0) == 0:
        problems.append(f"{counts['Heading4']} Heading 4 and no text of an entry is Indented definition text")
    if counts.get("ListBullet3", 0) == 0:
        problems.append("no bullet in the block: the list items have no style")
    return problems


MAX_USE_LINKS = 24  # `doc_interleave::tw::MAX_USE_LINKS`: the most links a definition's "Used in" paragraph carries
USE_BOOKMARK = "b_use_"  # what the writer's bookmark name of an id `use-...` starts with (`doc_docx::body::bookmark_name`)
WORD_BOOKMARK_MAX = 40  # Word's limit on a bookmark's name


def tw_backlinks(doc: Docx, expect_uses: bool = True) -> list[str]:
    """The backlinks of a document with the Translation Words definitions in it: every link to a word's place in a chapter's list (a `w:hyperlink` whose anchor starts
    `b_use_`) has its bookmark (a dead link would be plain text and a warning, and the reader would have no way back), no bookmark name is over Word's 40 characters or is written twice,
    each paragraph of such links is the indented text under a Heading 4 that follows an entry's Heading 2 (the "Used in" of that entry: asked by the structure, so it is the same in
    every language), holds at most `MAX_USE_LINKS` of them, and no paragraph of the block is Heading 3. With `expect_uses` the document has at least one such paragraph; without (a
    request with no Bible text) it has no link of the kind at all."""
    problems: list[str] = []
    paragraphs = doc.paragraphs()
    names = [b.get(f"{W}name", "") for b in doc.body().iter(f"{W}bookmarkStart")]
    if len(set(names)) != len(names):
        problems.append(f"{len(names) - len(set(names))} bookmark names are written twice")
    for n in names:
        if len(n) > WORD_BOOKMARK_MAX:
            problems.append(f"bookmark {n} is {len(n)} characters, over Word's {WORD_BOOKMARK_MAX}")
    anchors = [h.get(f"{W}anchor", "") for h in doc.body().iter(f"{W}hyperlink") if h.get(f"{W}anchor", "").startswith(USE_BOOKMARK)]
    dead = sorted({a for a in anchors if a not in set(names)})
    if dead:
        problems.append(f"{len(dead)} use links have no bookmark (first: {dead[0]})")
    if not expect_uses:
        if anchors or any(n.startswith(USE_BOOKMARK) for n in names):
            problems.append("the document has no Bible text and still has use links or bookmarks")
        return problems
    if not anchors:
        return problems + ["no use link: no definition says where its word is used"]
    titles = [i for i, p in enumerate(paragraphs) if doc.style_of(p) == "Heading1"]
    block = range((titles[-1] + 1) if titles else 0, len(paragraphs))
    used = 0
    for i in block:
        p = paragraphs[i]
        links = [h for h in p.iter(f"{W}hyperlink") if h.get(f"{W}anchor", "").startswith(USE_BOOKMARK)]
        if doc.style_of(p) == "Heading3":
            problems.append("a Heading 3 in the definitions block")
        if not links:
            continue
        used += 1
        if doc.style_of(p) != "IndentedDefinitionText":
            problems.append(f"the use links are in a {doc.style_of(p) or 'Normal'} paragraph, not the indented text of a 'Used in' ({text_of(p)[:40]!r})")
        if len(links) > MAX_USE_LINKS:
            problems.append(f"{len(links)} use links in one paragraph, the cap is {MAX_USE_LINKS} ({text_of(p)[:40]!r})")
        if i < 2 or doc.style_of(paragraphs[i - 1]) != "Heading4" or doc.style_of(paragraphs[i - 2]) != "Heading2":
            problems.append(f"the paragraph of use links is not under a Heading 4 under an entry's Heading 2 ({text_of(p)[:40]!r})")
    if used == 0:
        problems.append("the use links are not in the definitions block")
    return problems


CHECKS = {"title_page": title_page, "no_blank_page": no_blank_page, "headers": headers, "chapter_field": chapter_field, "links": links}


def run_all(path: Path) -> dict[str, list[str]]:
    doc = Docx.open(path)
    return {name: fn(doc) for name, fn in CHECKS.items()}


def main(argv: list[str]) -> int:
    path = Path(argv[0])
    results = run_all(path)
    doc = Docx.open(path)
    summary = {"checks": results, "links": link_counts(doc), "sections": len(doc.sections())}
    if "--json" in argv:
        print(json.dumps(summary, indent=2))
    else:
        for name, problems in results.items():
            print(("PASS " if not problems else "FAIL ") + name)
            for pr in problems[:20]:
                print("   ", pr)
        print("links:", summary["links"], "sections:", summary["sections"])
    return 1 if any(results.values()) else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
