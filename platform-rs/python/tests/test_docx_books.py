"""Tests of the running header's left text: the book as each language writes it (the captain's Word check of luke-core.docx). Parts may carry `book_name`;
the header of a page names the book of the part it lands on. mypy --strict clean, no typing.Any."""

from __future__ import annotations

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "docx"))
sys.path.insert(0, str(HERE.parent.parent / "ci"))
import docx_check  # noqa: E402
import docx_fixture  # noqa: E402
import gen_docx  # noqa: E402

YEAR = 2026


def named(parts: list[dict[str, object]], name: str) -> list[dict[str, object]]:
    return [{**p, "book_name": name} for p in parts]


def two_languages_named() -> list[dict[str, object]]:
    ceb = named(docx_fixture.language("ceb", docx_fixture.RESOURCES, leading_intro=False), "Lucas")
    en = named(docx_fixture.language("en", docx_fixture.RESOURCES, leading_intro=False), "Luke")
    return ceb + [docx_fixture.part('<p class="line-space"></p>')] + en


def body_headers(doc: docx_check.Docx) -> list[list[str]]:
    return [doc.header_fields(s.header_rid) for s in doc.sections() if "STYLEREF" in doc.parts["word/" + doc.rels[s.header_rid][1]].decode("utf-8")]


def test_each_language_section_shows_its_own_languages_book_name(tmp_path: Path) -> None:
    data, _ = gen_docx.build(two_languages_named(), "Lucas", "t1", "t2", YEAR)
    path = tmp_path / "two.docx"
    path.write_bytes(data)
    doc = docx_check.Docx.open(path)
    fields = body_headers(doc)
    assert [f[0] for f in fields] == ["Lucas"] * 5 + ["Luke"] * 5
    assert [f[1] for f in fields] == docx_fixture.RESOURCES * 2  # the same five resources, a header of its own in each language
    assert docx_check.headers(doc) == []
    assert docx_check.header_books(doc) == ["Lucas", "Luke"]
    assert docx_check.header_books_problems(doc, {"Lucas", "Luke"}) == []
    assert docx_check.header_books_problems(doc, {"Lucas", "Lucas of Cebu"}) != []


def test_parts_without_a_book_name_keep_the_document_book(tmp_path: Path) -> None:
    data, _ = gen_docx.build(docx_fixture.two_languages(), "Luke", "t1", "t2", YEAR)
    path = tmp_path / "plain.docx"
    path.write_bytes(data)
    doc = docx_check.Docx.open(path)
    assert docx_check.header_books(doc) == ["Luke"]
    assert len(body_headers(doc)) == 11  # the introduction's section, then five resources in each language: as before


def test_content_of_another_language_without_a_title_starts_a_section_with_its_name() -> None:
    # by-chapter order: chapter 1 of ceb then of en, each with no title of its own after the first
    kinds = [("title", "ULB"), ("content", ""), ("content", ""), ("content", ""), ("title", "ULB"), ("content", "")]
    books = ["Lucas", "Lucas", "Luke", "Luke", "Lucas", "Lucas"]
    labels, sbooks, ends = gen_docx.plan_sections_by_book(kinds, books)
    assert labels == ["ULB", "ULB", "ULB"] and sbooks == ["Lucas", "Luke", "Lucas"] and ends == [1, 3]


def test_plan_sections_without_books_is_what_it_was() -> None:
    kinds = [("title", "Lucas"), ("space", ""), ("title", "ULB"), ("space", ""), ("content", ""), ("title", "TN"), ("content", ""), ("title", "TN"), ("content", ""), ("title", "ULB"), ("content", "")]
    assert gen_docx.plan_sections(kinds) == (["ULB", "TN", "ULB"], [4, 8])
    assert gen_docx.plan_sections_by_book(kinds, ["Luke"] * len(kinds)) == (["ULB", "TN", "ULB"], ["Luke"] * 3, [4, 8])
