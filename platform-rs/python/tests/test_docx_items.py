"""Tests of the docx writer for the captain's items 2, 8, 9 and 10 (title page, blank page, running header, links). They build documents
from `docx_fixture` and inspect the XML with `ci/docx_check.py`; run from platform-rs: `python -m pytest python/tests`.
mypy --strict clean, no typing.Any."""

from __future__ import annotations

import sys
import zipfile
from pathlib import Path
from xml.etree import ElementTree as ET

import pytest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "docx"))
sys.path.insert(0, str(HERE.parent.parent / "ci"))
import docx_check  # noqa: E402
import docx_fixture  # noqa: E402
import gen_docx  # noqa: E402

TITLE1 = "Cebuano (Sinugboanon): Unlocked Literal Bible, Translation Notes for Luke"
TITLE2 = "English (English): Unlocked Literal Bible, Translation Notes for Luke"
W = docx_check.W
YEAR = 2026
LICENCE_LINKS = {"http://creativecommons.org/licenses/by-sa/4.0/", "https://BibleInEveryLanguage.org"}  # the two on the licence page, there since P3b


@pytest.fixture(scope="module")
def built(tmp_path_factory: pytest.TempPathFactory) -> Path:
    data, warnings = gen_docx.build(docx_fixture.two_languages(), "Luke", TITLE1, TITLE2, YEAR)
    path = tmp_path_factory.mktemp("docx") / "two.docx"
    path.write_bytes(data)
    assert not [w for w in warnings if "no style" in w], warnings
    return path


def test_every_part_is_well_formed_xml(built: Path) -> None:
    with zipfile.ZipFile(built) as z:
        for name in z.namelist():
            if name.endswith((".xml", ".rels")):
                ET.fromstring(z.read(name))


def test_title_page_second_string_has_the_first_ones_style(built: Path) -> None:
    doc = docx_check.Docx.open(built)
    assert docx_check.title_page(doc) == []
    paras = [p for p in doc.body().findall(f"{W}p") if docx_check.text_of(p) in (TITLE1, TITLE2)]
    assert [doc.style_of(p) for p in paras] == ["Title", "Title"]
    assert doc.style_props("Title")[0] is True  # bold


def test_title_page_check_catches_the_old_layout(built: Path) -> None:
    """The check itself works: with the second string back in Subtitle (14 pt) it reports a difference."""
    doc = docx_check.Docx.open(built)
    for p in doc.body().findall(f"{W}p"):
        if docx_check.text_of(p) == TITLE2:
            style = p.find(f"{W}pPr/{W}pStyle")
            assert style is not None
            style.set(f"{W}val", "Subtitle")
    assert docx_check.title_page(doc) != []


def test_no_page_left_intentionally_blank(built: Path) -> None:
    doc = docx_check.Docx.open(built)
    assert docx_check.no_blank_page(doc) == []
    # the front matter ends with the license block and then the section break: exactly one hard page break (the license block's own) before it,
    # so no page exists only to place something that is gone
    xml = doc.parts["word/document.xml"].decode("utf-8")
    first_section_break = xml.index("<w:sectPr>")
    assert xml.count('w:type="page"', 0, first_section_break) == 1


def test_no_table_of_contents_anywhere_in_the_package(built: Path) -> None:
    """Item 11 of the second round: no TOC field, no TOC text, no table-of-contents content control, no setting that makes Word ask to build one."""
    doc = docx_check.Docx.open(built)
    for name, raw in doc.parts.items():
        if name.endswith((".xml", ".rels")):
            text = raw.decode("utf-8")
            assert "TOC" not in text.replace("TOCHeading", ""), f"{name} mentions a TOC"
            assert "table of contents" not in text.lower(), f"{name} mentions a table of contents"
            assert "docPartGallery" not in text, f"{name} has a built-in building block (a TOC control)"
    assert "updateFields" not in doc.parts["word/settings.xml"].decode("utf-8")


def test_header_names_each_resource_only_from_its_own_title(built: Path) -> None:
    doc = docx_check.Docx.open(built)
    assert docx_check.headers(doc) == []
    secs = [s for s in doc.sections() if "STYLEREF" in doc.parts["word/" + doc.rels[s.header_rid][1]].decode("utf-8")]
    names = [doc.header_text(s.header_rid) for s in secs]
    # ceb: an introduction before any title (no resource named), then the five resources; en: the same five
    assert "Translation Notes" not in names[0] and "Unlocked Literal Bible" not in names[0]
    assert [s.first_h1 for s in secs] == ["", *docx_fixture.RESOURCES, *docx_fixture.RESOURCES]
    for s, name in zip(secs, names, strict=True):
        if s.first_h1:
            assert s.first_h1 in name


def test_header_has_no_stale_resource_field(built: Path) -> None:
    doc = docx_check.Docx.open(built)
    for name, raw in doc.parts.items():
        if name.startswith("word/header"):
            assert b"heading 1" not in raw, name


def test_sections_after_the_first_are_continuous(built: Path) -> None:
    doc = docx_check.Docx.open(built)
    secs = doc.sections()
    body = [s for s in secs if "STYLEREF" in doc.parts["word/" + doc.rels[s.header_rid][1]].decode("utf-8")]
    assert all(s.continuous for s in body[1:])
    assert not body[0].continuous  # the body starts on its own page, after the front matter


def test_hyperlinks_are_real(built: Path) -> None:
    doc = docx_check.Docx.open(built)
    assert docx_check.links(doc) == []
    counts = docx_check.link_counts(doc)
    # per language: TN -> #adam (internal), TN -> tw list (external), TW adam -> #eve, TW eve -> #eve (internal); #missing has no target: plain text
    assert counts["internal"] == 2 * 3
    assert counts["external"] == 2 + len(LICENCE_LINKS)
    hyper = list(doc.body().iter(f"{W}hyperlink"))
    texts = [docx_check.text_of(h) for h in hyper]
    assert texts.count("Adam") == 2 and texts.count("Eve") == 4 and texts.count("all words") == 2
    assert "nowhere" not in texts
    targets = sorted({doc.rels[h.get(f"{docx_check.R}id", "")][1] for h in hyper if h.get(f"{W}anchor") is None} - LICENCE_LINKS)
    assert targets == ["https://bibleineverylanguage.org/resources/languages/ceb?resource-type=tw", "https://bibleineverylanguage.org/resources/languages/en?resource-type=tw"]


def test_bookmark_names_are_valid_for_word(built: Path) -> None:
    doc = docx_check.Docx.open(built)
    names = [b.get(f"{W}name", "") for b in doc.body().iter(f"{W}bookmarkStart")]
    assert names
    assert len(names) == len(set(names))
    ids = [b.get(f"{W}id", "") for b in doc.body().iter(f"{W}bookmarkStart")]
    assert len(ids) == len(set(ids))
    for n in names:
        assert len(n) <= 40 and n[0].isalpha() and n.replace("_", "").isalnum(), n


def test_the_pdf_links_and_the_docx_links_have_the_same_targets() -> None:
    """The HTML (what the PDF is made from) names its link targets; the docx must link to the same ones."""
    import re

    html = "\n".join(str(p["content"]) for p in docx_fixture.two_languages())
    pdf_internal = sorted(set(re.findall(r'href="#([^"]+)"', html)) & set(re.findall(r'id="([^"]+)"', html)))
    pdf_external = sorted(set(re.findall(r'href="(https?://[^"]+)"', html)))
    data, _ = gen_docx.build(docx_fixture.two_languages(), "Luke", TITLE1, TITLE2, YEAR)
    out = Path(__file__).with_name("_tmp_links.docx")
    try:
        out.write_bytes(data)
        doc = docx_check.Docx.open(out)
    finally:
        out.unlink(missing_ok=True)
    got_internal = sorted({h.get(f"{W}anchor", "") for h in doc.body().iter(f"{W}hyperlink") if h.get(f"{W}anchor")})
    assert got_internal == sorted(gen_docx.bookmark_name(a) for a in pdf_internal)
    got_external = sorted({doc.rels[h.get(f"{docx_check.R}id", "")][1] for h in doc.body().iter(f"{W}hyperlink") if h.get(f"{docx_check.R}id")} - LICENCE_LINKS)
    assert got_external == pdf_external


# ---- the running header of the proposed format (full book name left, the page's resource centre, chapter right), the dead-link and empty-title rules ----

def _doc_of(parts: list[dict[str, object]], tmp_path: Path, book: str = "Luke", t1: str = "One", t2: str = "Two") -> tuple[docx_check.Docx, list[str]]:
    data, warnings = gen_docx.build(parts, book, t1, t2, YEAR)
    path = tmp_path / "d.docx"
    path.write_bytes(data)
    return docx_check.Docx.open(path), warnings


def _p(html: str) -> dict[str, object]:
    return {"content": html}


TITLE = '<h1 class="resource-title">{}</h1><p class="line-space"></p>'


def _body_headers(doc: docx_check.Docx) -> list[list[str]]:
    return [doc.header_fields(s.header_rid) for s in doc.sections() if "STYLEREF" in doc.parts["word/" + doc.rels[s.header_rid][1]].decode("utf-8")]


def test_plan_sections_merges_a_book_name_title_with_the_resource_title_after_it() -> None:
    kinds = [("title", "Lucas"), ("space", ""), ("title", "ULB"), ("space", ""), ("content", ""), ("title", "TN"), ("content", ""), ("title", "TN"), ("content", ""), ("title", "ULB"), ("content", "")]
    labels, ends = gen_docx.plan_sections(kinds)
    assert labels == ["ULB", "TN", "ULB"] and ends == [4, 8]  # the book name is not a section, the second TN run joins the first
    assert gen_docx.plan_sections([("content", ""), ("title", "A"), ("content", "")]) == (["", "A"], [0])
    assert gen_docx.plan_sections([]) == ([""], [])


def test_the_first_body_page_header_names_the_resource_never_the_book(tmp_path: Path) -> None:
    parts = [_p(TITLE.format("Lucas") + TITLE.format("Unlocked Literal Bible") + '<p class="ulb-text">a</p>'),
             _p(TITLE.format("Hechos") + TITLE.format("Unlocked Literal Bible") + '<p class="ulb-text">b</p>'),
             _p(TITLE.format("Hechos") + TITLE.format("Translation Notes") + "<p>c</p>")]
    doc, _ = _doc_of(parts, tmp_path)
    assert _body_headers(doc)[0] == ["Luke", "Unlocked Literal Bible", "1"]
    # the book-name title that follows content cuts a section (labelled with the resource title after it, so the same header as before it)
    assert [f[1] for f in _body_headers(doc)] == ["Unlocked Literal Bible", "Unlocked Literal Bible", "Translation Notes"]
    assert all(f[0] == "Luke" for f in _body_headers(doc))
    assert docx_check.headers(doc) == []
    assert doc.resource_titles() == ["Unlocked Literal Bible", "Unlocked Literal Bible", "Translation Notes"]


def test_the_headers_check_catches_the_book_name_in_the_resource_slot(tmp_path: Path) -> None:
    doc, _ = _doc_of([_p(TITLE.format("Lucas") + TITLE.format("ULB") + "<p>x</p>")], tmp_path)
    assert docx_check.headers(doc) == []
    header = doc.parts["word/header3.xml"].replace(b">ULB<", b">Lucas<")
    doc.parts["word/header3.xml"] = header
    assert any("is not 'ULB'" in p for p in docx_check.headers(doc))


def test_a_header_before_any_title_names_no_resource(tmp_path: Path) -> None:
    doc, _ = _doc_of([_p("<p>intro</p>" + TITLE.format("ULB") + "<p>x</p>")], tmp_path)
    assert [f[1] for f in _body_headers(doc)] == ["", "ULB"]
    assert docx_check.headers(doc) == []


def test_a_link_to_a_target_that_is_not_in_the_document_is_plain_text(tmp_path: Path) -> None:
    html = '<p>see <a href="#gone">gone</a> and <a href="#here">here</a></p><p id="here">target</p>'
    doc, warnings = _doc_of([_p(html)], tmp_path)
    assert warnings == ["internal link to #gone has no target in the document; left as text"]
    texts = [docx_check.text_of(h) for h in doc.body().iter(f"{W}hyperlink")]
    assert "here" in texts and "gone" not in texts
    xml = doc.parts["word/document.xml"].decode("utf-8")
    assert xml.count("PlainHyperlinkChar0") == 3, "the two licence links and the live link carry the link style, the dead one does not"
    # a document with no ids at all warns too
    _, warnings = _doc_of([_p('<p><a href="#x">x</a></p>')], tmp_path)
    assert warnings == ["internal link to #x has no target in the document; left as text"]


def test_a_link_to_an_id_on_an_empty_element_goes_to_a_bookmark_that_exists_and_a_repeated_id_has_one_bookmark(tmp_path: Path) -> None:
    html = '<p id="e"></p><p><a href="#e">e</a></p><p id="dup">1</p><p id="dup">2</p><p><a href="#dup">dup</a></p><p data-id="d">x</p><p><a href="#d">d</a></p>'
    doc, warnings = _doc_of([_p(html)], tmp_path)
    names = [b.get(f"{W}name", "") for b in doc.body().iter(f"{W}bookmarkStart")]
    assert len(names) == 2 and len(set(names)) == 2
    assert docx_check.links(doc) == []
    assert warnings == ["internal link to #d has no target in the document; left as text"]


NOTE_CALLER = '<sup class="doc-note-caller" id="footnote-caller-en-ulb-luk-{ch}-1"><a class="doc-xref" href="#footnote-target-en-ulb-luk-{ch}-1">1</a></sup>'
NOTE_TARGET = '<sup class="doc-note-caller" id="footnote-target-en-ulb-luk-{ch}-1"><a class="doc-xref" href="#footnote-caller-en-ulb-luk-{ch}-1">1</a></sup>'


def _chapter_with_a_note(ch: int) -> str:
    return (
        f'<p class="ulb-chapter-num">{ch}</p>\n<p class="ulb-text"><sup class="vn">1</sup>Text'
        + NOTE_CALLER.format(ch=ch)
        + " more</p>\n"
        + '<p class="doc-note">'
        + NOTE_TARGET.format(ch=ch)
        + ' <b class="doc-note-ref">'
        + f"{ch}:1</b> Or <i>another</i> wording</p>\n"
    )


def test_the_note_ids_of_two_chapters_have_four_bookmarks_and_each_link_goes_to_its_own_note(tmp_path: Path) -> None:
    """A footnote's caller and its note link to each other; the ids are unique over the document (the chapter is in the id), so each of the four links lands on the bookmark of its
    own pair and the four bookmark names (a hash of the id) are different and valid for Word."""
    doc, warnings = _doc_of([_p(_chapter_with_a_note(1) + _chapter_with_a_note(2))], tmp_path)
    assert warnings == []
    names = [b.get(f"{W}name", "") for b in doc.body().iter(f"{W}bookmarkStart")]
    assert len(names) == 4 and len(set(names)) == 4
    ids = [f"footnote-{kind}-en-ulb-luk-{ch}-1" for ch in (1, 2) for kind in ("caller", "target")]
    assert sorted(names) == sorted(gen_docx.bookmark_name(i) for i in ids)
    assert all(len(n) <= 40 and n.replace("_", "").isalnum() for n in names)
    anchors = [a for a in (h.get(f"{W}anchor", "") for h in doc.body().iter(f"{W}hyperlink")) if a]
    assert sorted(anchors) == sorted(names), "each bookmark is linked to once: a caller to its note, a note back to its caller"
    assert docx_check.links(doc) == []
    # the note is a NoteText paragraph, the callers are in the NoteCaller character style (not the verse number's), the reference is bold and the quotation italic
    notes = [p for p in doc.paragraphs() if doc.style_of(p) == "NoteText"]
    assert len(notes) == 2
    xml = doc.parts["word/document.xml"].decode("utf-8")
    assert xml.count('<w:rStyle w:val="NoteCaller"/>') == 4 and xml.count('<w:rStyle w:val="VerseNumber"/>') == 2
    bold = [r for p in notes for r in p.iter(f"{W}b")]
    italic = [r for p in notes for r in p.iter(f"{W}i")]
    assert len(bold) == 2 and len(italic) == 2, "the reference and the quotation of each note, in the note paragraphs"
    assert not [p for p in doc.paragraphs() if doc.style_of(p) == "UlbText" and (list(p.iter(f"{W}i")) or list(p.iter(f"{W}b")))], "the verse text has neither"
    assert docx_check.text_of(notes[1]) == "1 2:1 Or another wording"
    styles = doc.parts["word/styles.xml"].decode("utf-8")
    assert 'w:styleId="NoteText"' in styles and 'w:styleId="NoteCaller"' in styles


def test_a_cross_reference_to_a_note_of_the_document_works_and_one_to_a_missing_note_is_text(tmp_path: Path) -> None:
    html = _chapter_with_a_note(1) + '<p class="indented"><a class="doc-xref" href="#footnote-target-en-ulb-luk-1-1">live</a> <a class="doc-xref" href="#footnote-target-en-ulb-luk-9-1">dead</a></p>'
    doc, warnings = _doc_of([_p(html)], tmp_path)
    assert warnings == ["internal link to #footnote-target-en-ulb-luk-9-1 has no target in the document; left as text"]
    assert len([h for h in doc.body().iter(f"{W}hyperlink") if h.get(f"{W}anchor")]) == 3


def test_an_empty_title_string_is_an_empty_subtitle_paragraph(tmp_path: Path) -> None:
    doc, _ = _doc_of([_p("<p>x</p>")], tmp_path, t1="Only one", t2="")
    first = [doc.style_of(p) for p in doc.body().findall(f"{W}p")][:4]
    assert first == ["Title", "Subtitle", "Subtitle", "Subtitle"]
    doc, _ = _doc_of([_p("<p>x</p>")], tmp_path, t1="", t2="")
    assert [doc.style_of(p) for p in doc.body().findall(f"{W}p")][:3] == ["Subtitle"] * 3


def test_the_copyright_year_is_the_one_given_and_the_author_is_doc(tmp_path: Path) -> None:
    """The license line carries the year of the generation date (given by the caller, never fixed in the generator); the package's author is DOC."""
    for year in (2026, 2027):
        data, _ = gen_docx.build([_p("<p>x</p>")], "Luke", "One", "Two", year)
        path = tmp_path / f"y{year}.docx"
        path.write_bytes(data)
        doc = docx_check.Docx.open(path)
        text = "".join(docx_check.text_of(p) for p in doc.paragraphs())
        assert f"©{year} Wycliffe Associates" in text
        assert f"©{year + 1} " not in text
        core = doc.parts["docProps/core.xml"].decode("utf-8")
        assert "<dc:creator>DOC</dc:creator>" in core and "<cp:lastModifiedBy>DOC</cp:lastModifiedBy>" in core
        assert "MaryEllen" not in core


def test_many_dead_links_give_a_few_warnings_not_one_per_id(tmp_path: Path) -> None:
    """A whole Bible has thousands of links to words that are not in the request: the warnings stay a handful of lines."""
    html = "".join(f'<p><a href="#w{i:03}">w{i}</a></p>' for i in range(500))
    doc, warnings = _doc_of([_p(html)], tmp_path)
    assert warnings == [
        "internal link to #w000 has no target in the document; left as text",
        "internal link to #w001 has no target in the document; left as text",
        "internal link to #w002 has no target in the document; left as text",
        "497 more internal links have no target in the document; left as text",
    ]
    assert not [h for h in doc.body().iter(f"{W}hyperlink") if h.get(f"{W}anchor")]


def test_a_cross_reference_link_has_no_character_style_and_a_plain_link_keeps_it(tmp_path: Path) -> None:
    # captain's decision 2026-12-08: the note links (class `doc-xref`) are real hyperlinks with no underline and no colour; every other link keeps the hyperlink style
    html = '<h4 id="en-065-ch-001-v-004">Jude 1:4</h4><p>see <a class="doc-xref" href="#en-065-ch-001-v-004">Jude 1:4</a> and <a class="doc-xref" href="#en-065-ch-001-v-099">Jude 1:99</a> and <a href="#en-065-ch-001-v-004">again</a></p>'
    doc, warnings = _doc_of([_p(html)], tmp_path)
    assert warnings == ["internal link to #en-065-ch-001-v-099 has no target in the document; left as text"]
    xml = doc.parts["word/document.xml"].decode("utf-8")
    links = {docx_check.text_of(h): ET.tostring(h, encoding="unicode") for h in doc.body().iter(f"{W}hyperlink") if h.get(f"{W}anchor")}
    assert "PlainHyperlinkChar0" not in links["Jude 1:4"] and "PlainHyperlinkChar0" in links["again"]
    assert "Jude 1:99" in xml and "Jude 1:99" not in links


def test_text_outside_a_block_is_a_normal_paragraph_stripped_and_one_per_part(tmp_path: Path) -> None:
    """The verse layouts give each verse as a part `<span class="verse"><span class="verse">text</span></span>` with no block around it; the writer must not drop it
    (html4docx opens a Normal paragraph for it, so does this generator, and the Rust writer is compared with it)."""
    verse = '<span class="verse"><span class="verse">\n  Jude, a servant of Jesus Christ &amp; brother of James:  \n</span></span>'
    parts: list[dict[str, object]] = [
        {"content": '<h1 class="resource-title">Jude 1:1</h1>'},
        {"content": verse},
        {"content": '<span class="verse">\n \n</span>'},
        {"content": '<span class="verse">Second.</span>'},
        {"content": '<span class="verse">No tag after this'},
    ]
    data, _ = gen_docx.build(parts, "Jude", "One", "Two", YEAR)
    path = tmp_path / "bare.docx"
    path.write_bytes(data)
    doc = docx_check.Docx.open(path)
    rows = [(doc.style_of(p), "".join(t.text or "" for t in p.iter(f"{W}t"))) for p in doc.paragraphs()]
    tail = [r for r in rows if r[0] in ("Heading1", "Normal") and r[1].strip()][-4:]
    assert tail == [("Heading1", "Jude 1:1"), ("Normal", "Jude, a servant of Jesus Christ & brother of James:"), ("Normal", "Second."), ("Normal", "No tag after this")]
