"""The two docx checks of `ci/docx_check.py` that `ci/docx_looks.py` runs on real documents: the look of the Translation Notes (`tn_look`) and the page of a document of
Translation Words only (`tw_link_page`). Documents are built from parts in code (the Python generator, the twin of the Rust writer); run from platform-rs: `python -m pytest python/tests`.
mypy --strict clean, no typing.Any."""

from __future__ import annotations

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "docx"))
sys.path.insert(0, str(HERE.parent.parent / "ci"))
import docx_check  # noqa: E402
import docx_fixture  # noqa: E402
import docx_looks  # noqa: E402
import gen_docx  # noqa: E402

URL = "https://bibleineverylanguage.org/resources/languages/en?resource-type=tw"


def doc_of(parts: list[dict[str, object]], tmp_path: Path) -> docx_check.Docx:
    data, _ = gen_docx.build(parts, "Jude", "t1", "t2", 2026)
    path = tmp_path / "x.docx"
    path.write_bytes(data)
    return docx_check.Docx.open(path)


TN_LOOKED = '<h1 class="resource-title">Translation Notes</h1>' + "".join(
    f'<h2 class="tn-verse-ref" id="en-065-ch-001-v-00{n}">Jude 1:{n}</h2>\n<h4 class="tn-note">Note</h4>\n<p class="indented">Text of the note.</p>' for n in (1, 2, 3)
)
TN_UNLOOKED = '<h1 class="resource-title">Translation Notes</h1>' + "".join(f'<h4 id="en-065-ch-001-v-00{n}">Jude 1:{n}</h4>\n<h5>Note</h5>\n<p>Text of the note.</p>' for n in (1, 2, 3))


def test_the_notes_look_passes_when_the_verse_reference_is_a_heading_2(tmp_path: Path) -> None:
    assert docx_check.tn_look(doc_of([docx_fixture.part(TN_LOOKED)], tmp_path)) == []


def test_the_notes_look_fails_on_the_levels_the_look_missed_once(tmp_path: Path) -> None:
    problems = docx_check.tn_look(doc_of([docx_fixture.part(TN_UNLOOKED)], tmp_path))
    assert any("no verse reference is a Heading 2" in p for p in problems), problems
    assert any("3 verse references are Heading 4" in p for p in problems), problems
    assert any("3 paragraphs are Heading 5" in p for p in problems), problems
    assert any("Indented definition text" in p for p in problems), problems


def test_a_book_name_in_another_script_and_a_verse_range_are_verse_references() -> None:
    for text in ("Luke 1:1", "Lucas 1:1-3", "யூதா 1:3", "Jude 1:1–2", "ယုဒ 1:1,3"):
        assert docx_check.VERSE_REF.match(text), text
    for text in ("Introduction to Jude", "Jude 1 General Notes", "Notes 2"):
        assert not docx_check.VERSE_REF.match(text), text


def tw_page(url: str) -> list[dict[str, object]]:
    return [docx_fixture.part('<h1 class="resource-title">Translation Words</h1>'),
            docx_fixture.part(f'<p class="tw-list">The Translation Words for English (en) are not printed in this document. They are available online: <a href="{url}">{url}</a></p>')]


def test_the_translation_words_only_page_has_a_heading_and_the_link(tmp_path: Path) -> None:
    assert docx_check.tw_link_page(doc_of(tw_page(URL), tmp_path), URL) == []


def test_an_empty_translation_words_only_document_fails(tmp_path: Path) -> None:
    problems = docx_check.tw_link_page(doc_of([docx_fixture.part("<p>x</p>")], tmp_path), URL)
    assert any("no Heading 1" in p for p in problems), problems
    assert any(f"no hyperlink to {URL}" in p for p in problems), problems


def test_a_link_to_another_address_is_not_the_link_to_the_languages_words(tmp_path: Path) -> None:
    other = URL.replace("/en?", "/ceb?")
    problems = docx_check.tw_link_page(doc_of(tw_page(other), tmp_path), URL)
    assert any("no hyperlink to" in p for p in problems), problems


CHAPTER = '<p class="ulb-chapter-num">1</p>'
STYLEREF = 'STYLEREF  "ULB Chapter Number"'


def header_parts(doc: docx_check.Docx) -> list[str]:
    return [data.decode("utf-8") for name, data in sorted(doc.parts.items()) if name.startswith("word/header") and name.endswith(".xml")]


def test_a_document_with_no_bible_has_no_chapter_field_in_its_header(tmp_path: Path) -> None:
    """The running header's STYLEREF "ULB Chapter Number" needs a paragraph in that style; Word shows "Error! No text of specified style in document." without one."""
    for parts in (tw_page(URL), [docx_fixture.part(TN_LOOKED)]):
        doc = doc_of(parts, tmp_path)
        assert not any(STYLEREF in h for h in header_parts(doc))
        assert docx_check.chapter_field(doc) == []
        assert docx_check.headers(doc) == []  # the book on the left, the resource in the middle, the empty chapter slot (still three fields)
        assert docx_check.header_books(doc) == ["Jude"]


def test_a_document_with_a_bible_chapter_keeps_the_field_in_every_running_header(tmp_path: Path) -> None:
    doc = doc_of([docx_fixture.part('<h1 class="resource-title">Unlocked Literal Bible</h1>' + CHAPTER + '<p>Text.</p>'), docx_fixture.part(TN_LOOKED)], tmp_path)
    running = [h for h in header_parts(doc) if "<w:tab/>" in h]
    assert running and all(STYLEREF in h for h in running)
    assert docx_check.chapter_field(doc) == []


def test_the_check_fails_on_a_chapter_field_with_nothing_to_read_and_on_a_missing_field(tmp_path: Path) -> None:
    doc = doc_of([docx_fixture.part(TN_LOOKED)], tmp_path)
    # a header with the field (what the writer made before) in a document with no chapter paragraph
    doc.parts["word/header3.xml"] = doc.parts["word/header3.xml"].replace(b"</w:p>", f'<w:r><w:instrText>{STYLEREF}</w:instrText></w:r></w:p>'.encode(), 1)
    assert any("no paragraph in that style" in p for p in docx_check.chapter_field(doc))
    bible = doc_of([docx_fixture.part('<h1 class="resource-title">Unlocked Literal Bible</h1>' + CHAPTER + '<p>Text.</p>')], tmp_path)
    for name in [n for n in bible.parts if n.startswith("word/header") and n.endswith(".xml")]:
        bible.parts[name] = bible.parts[name].replace(STYLEREF.encode(), b"X")
    assert any("no chapter field" in p for p in docx_check.chapter_field(bible))


DEFS_LOOKED = (
    '<h1 class="resource-title page-break-before">Translation Words</h1>\n'
    '<h2 id="en-abomination">abomination</h2>\n<h4>Definition:</h4>\n<p class="indented">Something detestable.</p>\n<h4>Facts:</h4>\n<ul>\n<li class="bullet-3">one</li>\n<li class="bullet-3">two</li>\n</ul>\n'
    '<h2 id="en-abraham">Abraham</h2>\n<h4>Definition:</h4>\n<p class="indented">A man.</p>\n'
)
DEFS_UNLOOKED = '<h1 class="resource-title">Translation Words</h1>\n<h3 id="en-abraham">Abraham</h3>\n<h4>Definition:</h4>\n<p>A man.</p>\n<ul>\n<li>one</li>\n</ul>\n'
CHAPTER_LIST = '<h1 class="resource-title">Translation Words</h1>\n<p>words of the chapter</p>\n'


def test_the_definitions_in_the_look_pass_with_the_page_break_when_something_comes_before(tmp_path: Path) -> None:
    doc = doc_of([docx_fixture.part(CHAPTER_LIST), docx_fixture.part(DEFS_LOOKED)], tmp_path)
    assert docx_check.tw_definitions(doc, page_break=True) == []
    # the writer put the break on the title of the block and on no other paragraph
    assert sum(1 for p in doc.paragraphs() if p.find(f"{docx_check.W}pPr/{docx_check.W}pageBreakBefore") is not None) == 1


def test_a_block_that_is_the_first_title_has_no_page_break_to_make(tmp_path: Path) -> None:
    alone = DEFS_LOOKED.replace(" page-break-before", "")
    doc = doc_of([docx_fixture.part(alone)], tmp_path)
    assert docx_check.tw_definitions(doc, page_break=False) == []
    assert any("does not start a page" in p for p in docx_check.tw_definitions(doc, page_break=True))
    with_break = doc_of([docx_fixture.part(DEFS_LOOKED)], tmp_path)
    assert any("starts a page although nothing comes before it" in p for p in docx_check.tw_definitions(with_break, page_break=False))


def test_the_definitions_in_the_old_levels_with_list_items_without_a_style_fail(tmp_path: Path) -> None:
    problems = docx_check.tw_definitions(doc_of([docx_fixture.part(DEFS_UNLOOKED)], tmp_path), page_break=False)
    assert any("no entry is a Heading 2" in p for p in problems), problems
    assert any("Heading 3" in p for p in problems), problems
    assert any("no bullet" in p for p in problems), problems


def test_articles_without_section_headings_are_not_required_to_have_heading_4(tmp_path: Path) -> None:
    short = '<h1 class="resource-title">Translation Words</h1>\n<h2 id="en-x">x</h2>\n<p>A short article.</p>\n<ul>\n<li class="bullet-3">one</li>\n</ul>\n'
    assert docx_check.tw_definitions(doc_of([docx_fixture.part(short)], tmp_path), page_break=False) == []


def test_the_words_used_are_fewer_than_all_the_words_in_the_word_file_and_in_each_pdf() -> None:
    entries = {"include": 1011, "include_used": 62}
    pages = {("include", "prince"): 624, ("include_used", "prince"): 57, ("include", "weasyprint"): 700, ("include_used", "weasyprint"): 60}
    assert docx_looks.used_words_in_every_format([], entries, pages) == []


def test_a_pdf_as_long_for_the_words_used_as_for_all_of_them_is_named_with_its_engine() -> None:
    entries = {"include": 1011, "include_used": 62}
    pages = {("include", "prince"): 624, ("include_used", "prince"): 624, ("include", "weasyprint"): 700, ("include_used", "weasyprint"): 60}
    problems = docx_looks.used_words_in_every_format([], entries, pages)
    assert len(problems) == 1 and "PDF (prince)" in problems[0] and "624 pages for the words used" in problems[0]


def test_a_word_file_with_every_entry_for_the_words_used_is_a_problem() -> None:
    entries = {"include": 1011, "include_used": 1011}
    pages = {("include", "prince"): 624, ("include_used", "prince"): 57}
    problems = docx_looks.used_words_in_every_format([], entries, pages)
    assert len(problems) == 1 and problems[0].startswith("Word:")


# ---------------------------------------------------------------- the backlinks

def word_list(chapter: int, stems: list[str]) -> str:
    spans = ", ".join(f"<span id='use-en-jud-{chapter}-{w}'><a href='#en-{w}'>{w}</a></span>" for w in stems)
    return f'<h1 class="resource-title">Translation Words</h1>\n<p class="tw-list">{spans}</p>\n'


def used_in(chapters: list[int], stem: str = "adam", tail: str = "") -> str:
    links = ", ".join(f'<a href="#use-en-jud-{c}-{stem}">{c}</a>' for c in chapters)
    return f'<h2 id="en-{stem}">{stem}</h2>\n<h4>Used in</h4>\n<p class="indented">Jude {links}{tail}</p>\n<h4>Definition:</h4>\n<p class="indented">A man.</p>\n<ul>\n<li class="bullet-3">one</li>\n</ul>\n'


def backlink_doc(tmp_path: Path, chapters: list[int], defs: str | None = None) -> docx_check.Docx:
    lists = [docx_fixture.part(word_list(c, ["adam", "eve"])) for c in range(1, 3)]
    head = '<h1 class="resource-title page-break-before">Translation Words</h1>\n'
    return doc_of(lists + [docx_fixture.part(head + (defs if defs is not None else used_in(chapters)))], tmp_path)


def test_backlinks_every_use_link_has_a_bookmark_under_the_entry_and_the_block_is_clean(tmp_path: Path) -> None:
    doc = backlink_doc(tmp_path, [1, 2])
    assert docx_check.tw_backlinks(doc) == []
    assert docx_check.tw_definitions(doc, page_break=True) == []


def test_backlinks_a_use_link_without_a_bookmark_is_found(tmp_path: Path) -> None:
    # the writer makes a link to an id with no bookmark plain text, so no such hyperlink is written: the check is what would see one if it were (a bookmark lost from the file)
    doc = backlink_doc(tmp_path, [1, 2])
    body = doc.body()
    for parent in body.iter():
        for child in list(parent):
            if child.tag == f"{docx_check.W}bookmarkStart" and child.get(f"{docx_check.W}name", "").startswith("b_use_en_jud_2"):
                parent.remove(child)
    problems = docx_check.tw_backlinks(doc)
    assert any("use links have no bookmark" in p for p in problems), problems


def test_backlinks_a_bookmark_name_twice_or_over_the_limit_is_found(tmp_path: Path) -> None:
    twice = backlink_doc(tmp_path, [1, 2])
    marks = list(twice.body().iter(f"{docx_check.W}bookmarkStart"))
    marks[1].set(f"{docx_check.W}name", marks[0].get(f"{docx_check.W}name", ""))
    assert any("written twice" in p for p in docx_check.tw_backlinks(twice))
    long = backlink_doc(tmp_path, [1, 2])
    next(iter(long.body().iter(f"{docx_check.W}bookmarkStart"))).set(f"{docx_check.W}name", "b_" + "x" * 45)
    assert any("over Word's 40" in p for p in docx_check.tw_backlinks(long))


def test_backlinks_more_than_the_cap_in_one_paragraph_is_found(tmp_path: Path) -> None:
    lists = [docx_fixture.part(word_list(c, ["adam"])) for c in range(1, 26)]
    head = '<h1 class="resource-title page-break-before">Translation Words</h1>\n'
    doc = doc_of(lists + [docx_fixture.part(head + used_in(list(range(1, 26))))], tmp_path)
    assert any("the cap is 24" in p for p in docx_check.tw_backlinks(doc)), docx_check.tw_backlinks(doc)
    capped = doc_of(lists + [docx_fixture.part(head + used_in(list(range(1, 25)), tail=", and 1 more"))], tmp_path)
    assert docx_check.tw_backlinks(capped) == []


def test_backlinks_the_paragraph_must_be_under_a_heading_4_under_the_entry_and_indented(tmp_path: Path) -> None:
    not_indented = used_in([1]).replace('<p class="indented">Jude', "<p>Jude")
    assert any("not the indented text" in p for p in docx_check.tw_backlinks(backlink_doc(tmp_path, [], not_indented))), "an unstyled paragraph"
    no_heading = used_in([1]).replace('<h4>Used in</h4>\n', "")
    assert any("not under a Heading 4" in p for p in docx_check.tw_backlinks(backlink_doc(tmp_path, [], no_heading)))
    heading_3 = used_in([1]) + '<h3 id="en-x">x</h3>\n<p class="indented">x</p>\n'
    assert any("Heading 3" in p for p in docx_check.tw_backlinks(backlink_doc(tmp_path, [], heading_3)))


def test_backlinks_a_document_with_no_bible_has_none_and_a_document_with_uses_must_have_some(tmp_path: Path) -> None:
    only = doc_of([docx_fixture.part(DEFS_LOOKED.replace(" page-break-before", ""))], tmp_path)
    assert docx_check.tw_backlinks(only, expect_uses=False) == []
    assert any("no use link" in p for p in docx_check.tw_backlinks(only)), "a document with a Bible must have uses"
    assert any("no Bible text" in p for p in docx_check.tw_backlinks(backlink_doc(tmp_path, [1]), expect_uses=False))
