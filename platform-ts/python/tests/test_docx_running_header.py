"""Item 9: the running header names a resource only from the page where that resource's content is in force, per language.

The bug: the header used STYLEREF "heading 1", which shows the first Heading 1 *on* the page. In an interleaved document a page that is mostly the end of one
resource (the Unlocked Literal Bible text, the Translation Notes of a chapter) and carries the next resource's title near its bottom therefore already named the
next resource (for ceb and en in Luke: Translation Notes on pages that are still the Unlocked Literal Bible). The header is now static text per section, the body
is cut into continuous sections at the resource titles, and Word shows on a page the header of the section the page starts in.

Word cannot run here, so these tests check the structure that makes Word do the right thing: for every paragraph, the header label of its section is the resource
whose title was the last one before it, and no section is labelled with a title that comes later.
"""

from __future__ import annotations

import io
import zipfile

import gen_docx
from docx_inspect import body_paragraphs, part, xml, W

H1 = '<h1 class="resource-title">{}</h1>'
SPACE = '<p class="line-space"></p>'


def luke_like_parts() -> list[dict[str, object]]:
    """The heading sequence of a real ceb + en Luke document (language by language, chapter by chapter), with a few paragraphs of content under each title."""
    parts: list[dict[str, object]] = [part(H1.format("Lucas")), part(SPACE)]  # ceb: the book name, then the resources of chapter 1 and 2
    for chapter in (1, 2):
        parts += [part(H1.format("Unlocked Literal Bible")), part(f'<p class="ulb-chapter-num">{chapter}</p><p class="ulb-text">ceb text {chapter}</p>'), part(SPACE)]
        parts += [part(H1.format("Translation Words")), part('<p class="tw-list">word, word</p>'), part(SPACE)]
        parts += [part(H1.format("Translation Notes")), part(f"<h2>Luke {chapter}:1</h2><p>ceb note</p>"), part(SPACE)]
        parts += [part(H1.format("Translation Questions")), part("<h4>Luke question</h4><p>answer</p>"), part(SPACE)]
    # en: book intro notes first, then the same per chapter
    parts += [part(H1.format("Translation Notes")), part("<h2>Introduction to the Gospel of Luke</h2><p>intro</p>"), part(SPACE)]
    parts += [part(H1.format("Condensed Translation Notes")), part("<h2>Introduction</h2><h4>Outline</h4>"), part(SPACE)]
    for chapter in (1, 2):
        parts += [part(H1.format("Unlocked Literal Bible")), part(f'<p class="ulb-chapter-num">{chapter}</p><p class="ulb-text">en text {chapter}</p>'), part(SPACE)]
        parts += [part(H1.format("Translation Notes")), part(f"<h2>Luke {chapter}:1</h2><p>en note</p>"), part(SPACE)]
    return parts


def build(parts: list[dict[str, object]]) -> zipfile.ZipFile:
    data, _ = gen_docx.build(parts, "luk", "Cebuano: x", "English: y")
    return zipfile.ZipFile(io.BytesIO(data))


def test_every_content_paragraph_is_under_the_header_of_the_last_resource_title_before_it() -> None:
    z = build(luke_like_parts())
    last_title = ""
    checked = 0
    for p in body_paragraphs(z):
        if p.style == "Heading1":
            last_title = p.text
            continue
        if p.style in ("LineSpace", "Normal", "PlainHyperlink") or not p.text.strip():
            continue
        assert p.header_label == last_title, f"{p.text!r} sits under the title {last_title!r} but its section's header says {p.header_label!r}"
        checked += 1
    assert checked > 10


def test_a_header_never_names_a_title_that_comes_later() -> None:
    """Translation Notes' first page: the section before the notes is labelled with the previous resource, not with Translation Notes."""
    z = build(luke_like_parts())
    paras = body_paragraphs(z)
    first_notes_title = next(i for i, p in enumerate(paras) if p.style == "Heading1" and p.text == "Translation Notes")
    before = [p for p in paras[:first_notes_title] if p.text.strip() and p.style not in ("Heading1", "LineSpace")]
    assert before and all(p.header_label != "Translation Notes" for p in before)
    # and the section that holds the title is the one labelled with it
    assert paras[first_notes_title].header_label == "Translation Notes"


def test_book_name_title_followed_directly_by_the_resource_title_shares_its_section() -> None:
    z = build(luke_like_parts())
    paras = body_paragraphs(z)
    book = next(p for p in paras if p.text == "Lucas")
    ulb = next(p for p in paras if p.text == "Unlocked Literal Bible")
    assert book.section == ulb.section and book.header_label == "Unlocked Literal Bible"


def test_per_language_the_same_resource_gets_its_header_only_where_it_occurs() -> None:
    """Condensed Translation Notes exist for the second language only: no section before the second language's block is labelled with it."""
    z = build(luke_like_parts())
    paras = body_paragraphs(z)
    first_condensed = next(i for i, p in enumerate(paras) if p.text == "Condensed Translation Notes" and p.style == "Heading1")
    assert all(p.header_label != "Condensed Translation Notes" for p in paras[:first_condensed])
    assert any(p.header_label == "Condensed Translation Notes" for p in paras[first_condensed:])


def test_the_header_has_no_page_level_style_reference_to_heading_1() -> None:
    z = build(luke_like_parts())
    for name in z.namelist():
        if name.startswith("word/header"):
            raw = z.read(name).decode()
            assert "heading 1" not in raw.lower()  # the only field left in a header is the chapter number (and the page fields in the footer)


def test_sections_are_continuous_after_the_first_and_share_the_footer() -> None:
    z = build(luke_like_parts())
    sects = list(xml(z, "word/document.xml").iter(f"{W}sectPr"))
    body_sects = sects[1:]  # sects[0] is the cover
    assert len(body_sects) > 5
    types = [s.find(f"{W}type") for s in body_sects]
    assert types[0] is None  # the first body section starts on a new page after the cover
    assert all(t is not None and t.get(f"{W}val") == "continuous" for t in types[1:])
    rel_id = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id"
    refs = [ref for ref in (s.find(f"{W}footerReference") for s in body_sects) if ref is not None]
    footers = {ref.get(rel_id) for ref in refs}
    assert footers == {"rIdF2"}


def test_adjacent_runs_of_one_resource_are_one_section() -> None:
    parts = [part(H1.format("Translation Notes")), part("<p>a</p>"), part(H1.format("Translation Notes")), part("<p>b</p>")]
    kinds = gen_docx.plan_sections([("title", "Translation Notes"), ("content", ""), ("title", "Translation Notes"), ("content", "")])
    assert kinds == (["Translation Notes"], [])
    z = build(parts)
    assert {p.section for p in body_paragraphs(z) if p.text in ("a", "b")} == {1}


def test_plan_sections_edge_cases() -> None:
    assert gen_docx.plan_sections([]) == ([""], [])
    assert gen_docx.plan_sections([("content", ""), ("title", "A"), ("content", "")]) == (["", "A"], [0])
    assert gen_docx.plan_sections([("title", "Book"), ("space", ""), ("title", "ULB"), ("content", "")]) == (["ULB"], [])
    assert gen_docx.plan_sections([("title", "A"), ("content", ""), ("space", ""), ("title", "B"), ("content", "")]) == (["A", "B"], [2])


def test_the_package_with_many_sections_is_well_formed() -> None:
    z = build(luke_like_parts())
    for name in z.namelist():
        if name.endswith((".xml", ".rels")):
            xml(z, name)
    ct = z.read("[Content_Types].xml").decode()
    for name in z.namelist():
        if name.startswith("word/headerL"):
            assert f'PartName="/{name}"' in ct
