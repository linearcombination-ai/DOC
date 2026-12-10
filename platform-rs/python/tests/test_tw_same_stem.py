"""`docx_check.tw_same_stem_entries`: hi and ru have `forsaken` in two folders (`kt/forsaken.md` and `other/forsaken.md`, two words). The check asks that the two words have two entries and that each list link
goes to the entry of its own word, in the HTML and in the Word file, and that it read at least the links a language is known to have (a check that reads nothing proves nothing).
The Word file is made in code (headings, bookmarks, hyperlinks), the HTML the way the web HTML and the look write it. Run from platform-rs: `python -m pytest python/tests`. mypy --strict clean, no typing.Any."""

from __future__ import annotations

import sys
from pathlib import Path
from xml.etree import ElementTree as ET

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent.parent / "ci"))
import docx_check  # noqa: E402

NS = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"'

# the web HTML's lists are `<span id='use-...'><a href='#id'>word</a></span>` runs; the entries are headings with an id
WEB = (
    "<div><span id='use-hi-luk-14-forsaken'><a href='#hi-forsaken'>त्याग</a></span>, <span id='use-hi-luk-14-other-forsaken'><a href='#hi-other-forsaken'>छोड़ना</a></span></div>\n"
    '<h3 id="hi-forsaken">त्याग</h3>\n<h3 id="hi-other-forsaken">छोड़ना, छोड़ देता</h3>\n'
)


def docx(entries: list[tuple[str, str]], links: list[tuple[str, str]]) -> docx_check.Docx:
    """A Word file with a Heading 2 and a bookmark for each `(bookmark, heading)` and one list paragraph of hyperlinks `(anchor, word)`."""
    paragraphs = "".join(f'<w:p><w:pPr><w:pStyle w:val="Heading2"/></w:pPr><w:bookmarkStart w:id="{i}" w:name="{b}"/><w:r><w:t>{h}</w:t></w:r><w:bookmarkEnd w:id="{i}"/></w:p>' for i, (b, h) in enumerate(entries))
    hyper = "<w:r><w:t>, </w:t></w:r>".join(f'<w:hyperlink w:anchor="{a}"><w:r><w:t>{w}</w:t></w:r></w:hyperlink>' for a, w in links)
    document = ET.fromstring(f"<w:document {NS}><w:body><w:p>{hyper}</w:p>{paragraphs}</w:body></w:document>")
    return docx_check.Docx(document, ET.fromstring(f"<w:styles {NS}/>"), {}, {})


GOOD_DOCX = docx([("b_hi-forsaken", "त्याग"), ("b_hi-other-forsaken", "छोड़ना, छोड़ देता")], [("b_hi-forsaken", "त्याग"), ("b_hi-other-forsaken", "छोड़ना")])


def test_two_entries_and_each_link_to_its_own_pass_in_the_html_and_in_the_word_file() -> None:
    said: list[str] = []
    assert docx_check.tw_same_stem_entries(GOOD_DOCX, WEB, ["hi"], said.append) == []
    assert len(said) == 2 and "'त्याग' has 1 list link(s)" in said[0] and "'छोड़ना, छोड़ देता' has 1" in said[0], said
    assert docx_check.tw_same_stem_entries(GOOD_DOCX, WEB, ["en", "es-419"]) == [], "a language with no known pair has nothing to ask"


def test_the_old_bug_both_entries_with_one_id_fails() -> None:
    # before the rule: `kt/forsaken.md` and `other/forsaken.md` were both `hi-forsaken`; the list link of the second word went to the first
    old = WEB.replace("hi-other-forsaken", "hi-forsaken")
    problems = docx_check.tw_same_stem_html(old, "hi", "forsaken", 1)
    assert problems and "expected one entry #hi-forsaken and one entry #hi-<folder>-forsaken" in problems[0], problems


def test_a_list_link_that_goes_to_the_other_words_entry_fails_in_both_files() -> None:
    wrong = WEB.replace("href='#hi-forsaken'>त्याग", "href='#hi-other-forsaken'>त्याग")
    problems = docx_check.tw_same_stem_html(wrong, "hi", "forsaken", 1)
    assert problems == ["hi `forsaken`: the link 'त्याग' (the word of #hi-forsaken, 'त्याग') goes to #hi-other-forsaken"]
    bad = docx([("b_hi-forsaken", "त्याग"), ("b_hi-other-forsaken", "छोड़ना, छोड़ देता")], [("b_hi-other-forsaken", "त्याग")])
    problems = docx_check.tw_same_stem_docx(bad, WEB, "hi", "forsaken")
    assert problems == ["hi `forsaken`: the link 'त्याग' (the word of #hi-forsaken, 'त्याग') goes to 'छोड़ना, छोड़ देता'"]


def test_an_entry_missing_from_the_word_file_fails() -> None:
    lost = docx([("b_hi-forsaken", "त्याग")], [("b_hi-forsaken", "त्याग")])
    assert docx_check.tw_same_stem_docx(lost, WEB, "hi", "forsaken") == ["hi `forsaken`: the entry 'छोड़ना, छोड़ देता' (#hi-other-forsaken) is not a Heading 2 of the Word file"]


def test_a_check_that_reads_no_list_link_fails_for_a_language_that_must_have_one_and_not_for_ru() -> None:
    no_links = WEB.split("\n")[1] + "\n" + WEB.split("\n")[2]
    assert "<h3" in no_links and "<span" not in no_links
    problems = docx_check.tw_same_stem_html(no_links, "hi", "forsaken", 1)
    assert len(problems) == 1 and "0 list links read one of the two words, 1 expected" in problems[0]
    ru = no_links.replace("hi-", "ru-")
    assert docx_check.tw_same_stem_html(ru, "ru", "forsaken", 0) == []
    # the known pairs: hi must show one list link (Luke), ru none
    assert docx_check.SAME_STEM_ENTRIES == {"hi": ("forsaken", 1), "ru": ("forsaken", 0)}


def test_the_look_has_the_same_ids_in_h2_and_list_paragraphs() -> None:
    look = (
        '<p class="tw-list"><a href=\'#hi-forsaken\'>त्याग</a>, <a href=\'#hi-other-forsaken\'>छोड़ना</a></p>\n'
        '<h2 id="hi-forsaken">त्याग</h2>\n<h2 id="hi-other-forsaken">छोड़ना, छोड़ देता</h2>\n'
    )
    assert docx_check.tw_same_stem_html(look, "hi", "forsaken", 2) == []


def test_word_list_links_and_tw_link_targets_are_what_they_were() -> None:
    assert docx_check.tw_link_targets(GOOD_DOCX) == []
    wrong = docx([("b_hi-forsaken", "त्याग"), ("b_hi-other-forsaken", "छोड़ना, छोड़ देता")], [("b_hi-forsaken", "छोड़ना"), ("b_missing", "त्याग")])
    assert docx_check.tw_link_targets(wrong) == ["the link 'छोड़ना' goes to the entry 'त्याग'", "the link 'त्याग' goes to bookmark b_missing that does not exist"]


def test_a_word_that_is_a_later_alternate_of_the_other_entry_is_told_by_the_first_word() -> None:
    """hi: `छोड़ना` is the first word of kt's article and the last of other's (`त्याग, त्यागना, छोड़ना`); the link for the first goes to kt's entry and is not the other's."""
    web = (
        "<div><span id='use-hi-luk-1-forsaken'><a href='#hi-forsaken'>छोड़ना</a></span>, <span id='use-hi-luk-1-other-forsaken'><a href='#hi-other-forsaken'>त्याग</a></span></div>\n"
        '<h3 id="hi-forsaken">छोड़ना, छोड़ देता</h3>\n<h3 id="hi-other-forsaken">त्याग, त्यागना, छोड़ना</h3>\n'
    )
    assert docx_check.tw_same_stem_html(web, "hi", "forsaken", 2) == []
    word = docx([("b_hi-forsaken", "छोड़ना, छोड़ देता"), ("b_hi-other-forsaken", "त्याग, त्यागना, छोड़ना")], [("b_hi-forsaken", "छोड़ना"), ("b_hi-other-forsaken", "त्याग")])
    assert docx_check.tw_same_stem_docx(word, web, "hi", "forsaken") == []
    swapped = web.replace("href='#hi-forsaken'>छोड़ना", "href='#hi-other-forsaken'>छोड़ना")
    assert docx_check.tw_same_stem_html(swapped, "hi", "forsaken", 2) == ["hi `forsaken`: the link 'छोड़ना' (the word of #hi-forsaken, 'छोड़ना, छोड़ देता') goes to #hi-other-forsaken"]
