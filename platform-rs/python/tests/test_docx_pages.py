"""Tests of `ci/docx_pages.py`: the model of the old running header on a small document, and the new header's per-page check.
mypy --strict clean, no typing.Any."""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "ci"))
import docx_pages as dp  # noqa: E402

# ceb: pages 0-1 are a prefix before any title (an introduction), then ULB on 2, TN on 4, TQ on 5; en: ULB on 7, TN on 9
TITLES = ["Unlocked Literal Bible", "Translation Notes", "Translation Questions", "Unlocked Literal Bible", "Translation Notes"]
TITLE_PAGES = [2, 4, 5, 7, 9]
N = 11


def test_languages_split_where_a_title_repeats() -> None:
    assert dp.languages(TITLES) == [0, 0, 0, 1, 1]


def test_the_old_header_names_a_resource_early_on_the_pages_before_the_first_title() -> None:
    shown = dp.word_styleref(TITLES, TITLE_PAGES, N)
    # pages 0 and 1 have no Heading 1 before them: Word searches forward and shows the FIRST title of the document (ULB on page 2), pages 2.. follow
    assert shown[:3] == ["Unlocked Literal Bible"] * 3
    early = dp.early_reports(shown, TITLES, TITLE_PAGES)
    assert (0, "Unlocked Literal Bible", 2) in early and (1, "Unlocked Literal Bible", 2) in early


def test_the_old_header_names_the_second_languages_notes_while_the_first_languages_pages_continue() -> None:
    # when the first title of a language is a notes title, the pages before it show it (the captain's case: Translation Notes on early ceb pages)
    titles = ["Translation Notes", "Unlocked Literal Bible"]
    shown = dp.word_styleref(titles, [3, 5], 7)
    assert shown[0] == "Translation Notes" and shown[2] == "Translation Notes"
    assert dp.early_reports(shown, titles, [3, 5]) == [(0, "Translation Notes", 3), (1, "Translation Notes", 3), (2, "Translation Notes", 3)]


def test_a_header_that_follows_the_titles_has_no_early_report() -> None:
    shown = ["", "", "Unlocked Literal Bible", "Unlocked Literal Bible", "Translation Notes", "Translation Questions", "Translation Questions", "Unlocked Literal Bible",
             "Unlocked Literal Bible", "Translation Notes", "Translation Notes"]
    assert dp.early_reports(shown, TITLES, TITLE_PAGES) == []


def test_locate_titles_scans_forward_and_ignores_the_header_line() -> None:
    pages = [["Luke\tTranslation Notes\t1", "intro"], ["Luke\tTranslation Notes\t1", "Unlocked Literal Bible", "text"], ["Luke\t\t1", "Translation Notes", "x"]]
    assert dp.locate_titles(["Unlocked Literal Bible", "Translation Notes"], pages) == [1, 2]


def test_header_resource_reads_the_name_from_the_line() -> None:
    assert dp.header_resource("Luke   Translation Questions   2", TITLES) == "Translation Questions"
    assert dp.header_resource("Luke      1", TITLES) == ""


def test_section_headers_follow_the_page_start() -> None:
    titles = ["A", "B"]
    pages = [["hdr", "x"], ["hdr", "A", "text"], ["hdr", "more"], ["hdr", "tail", "B", "y"], ["hdr", "B2"]]
    title_pages = [1, 3]
    # page 0: before any title; page 1: A opens it; page 2: A continues; page 3: B starts lower down, A still holds the top; page 4: B
    assert dp.word_section_header(titles, title_pages, pages) == ["", "A", "A", "A", "B"]


def test_split_languages_uses_the_first_languages_own_titles() -> None:
    titles = ["ULB", "TN", "TQ", "ULB", "TN", "TQ", "TN", "BC", "ULB"]
    assert dp.split_languages(titles, {"TQ"}) == [0, 0, 0, 0, 0, 0, 1, 1, 1]


def test_a_page_that_opens_with_a_book_name_title_is_headed_by_the_resource_after_it() -> None:
    # "Lucas" (a book name) is directly followed by "ULB": they share a section named ULB, so the page that opens with "Lucas" shows ULB, not the
    # resource of the page before (TQ)
    titles = ["TQ", "Lucas", "ULB"]
    labels = ["TQ", "ULB", "ULB"]
    pages = [["hdr", "TQ", "q"], ["hdr", "Lucas", "ULB", "text"]]
    assert dp.word_section_header(titles, [0, 1, 1], pages, labels) == ["TQ", "ULB"]
    assert dp.word_section_header(titles, [0, 1, 1], pages) == ["TQ", "Lucas"], "without the labels the model reports the book name"
