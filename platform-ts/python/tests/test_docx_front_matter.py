"""Items 2 and 8 of the captain's list: the title page's second language string looks like the first, and there is no blank page."""

from __future__ import annotations

from docx_inspect import build, paragraphs, part, style_props, xml, W

PARTS = [part("<h1 class=\"resource-title\">Translation Notes</h1>"), part("<p>x</p>")]


def test_both_title_page_strings_have_the_same_style_and_no_run_overrides() -> None:
    z = build(PARTS)
    titled = [p for p in paragraphs(z) if p.text.startswith(("Cebuano", "English"))]
    assert [p.text[:7] for p in titled] == ["Cebuano", "English"]
    first, second = titled
    assert first.style == second.style == "Title"
    assert first.run_overrides == second.run_overrides == 0
    props = style_props(z, first.style)
    assert props.get("bold") == "true" and props.get("size")  # bold and sized by the one style both paragraphs use


def test_empty_second_string_leaves_no_bold_title_paragraph() -> None:
    z = build(PARTS, title2="")
    assert [p.text for p in paragraphs(z) if p.style == "Title"] == ["Cebuano (Cebuano): Translation Notes for Luke"]


def test_no_blank_page_text_and_no_page_break_before_the_section_break() -> None:
    z = build(PARTS)
    paras = paragraphs(z)
    assert not any("intentionally blank" in p.text for p in paras)
    toc = next(i for i, p in enumerate(paras) if "Right-click to update field" in p.text or "TOC" in p.text)
    section_break = next(i for i, p in enumerate(paras) if p.has_section_break)
    assert section_break > toc
    # between the table of contents and the section break: no hard page break (that would add an empty page)
    assert not any(p.has_page_break for p in paras[toc : section_break + 1])
    # exactly two section breaks in the document: the front matter's and the body's final one
    assert len(xml(z, "word/document.xml").findall(f".//{W}sectPr")) == 2
