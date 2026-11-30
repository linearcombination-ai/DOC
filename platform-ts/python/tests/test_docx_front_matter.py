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


def test_no_table_of_contents_anywhere_in_the_package() -> None:
    """Item 11: no TOC field, no TOC text, no `w:sdt` table-of-contents control, no TOC style, and no `updateFields` setting that would make Word ask to build one."""
    z = build(PARTS)
    for name in z.namelist():
        if name.endswith((".xml", ".rels")):
            text = z.read(name).decode("utf-8")
            assert "TOC" not in text.replace("TOCHeading", "TOC"), f"{name} mentions a TOC"
            assert "table of contents" not in text.lower(), f"{name} mentions a table of contents"
            assert "docPartGallery" not in text, f"{name} has a built-in building block (a TOC control)"
    assert "updateFields" not in z.read("word/settings.xml").decode("utf-8")
    assert not any(el.text and el.text.strip().startswith("TOC") for el in xml(z, "word/document.xml").iter(f"{W}instrText"))


def test_no_blank_page_and_front_matter_ends_with_the_license_then_the_section_break() -> None:
    z = build(PARTS)
    paras = paragraphs(z)
    assert not any("intentionally blank" in p.text for p in paras)
    section_break = next(i for i, p in enumerate(paras) if p.has_section_break)
    license_start = next(i for i, p in enumerate(paras) if p.has_page_break)  # the license block's own page break: the one hard break of the front matter
    # between the license block's start and the section break there is no second hard page break (it would add an empty page), and
    # the paragraph before the section break is the license block's last one, not a leftover of the table of contents
    assert not any(p.has_page_break for p in paras[license_start + 1 : section_break + 1])
    assert paras[section_break - 1].style == "Normal" and paras[section_break - 2].style == "LicenseText"
    assert sum(1 for p in paras[: section_break + 1] if p.has_page_break) == 1
    # exactly two section breaks in the document: the front matter's and the body's final one
    assert len(xml(z, "word/document.xml").findall(f".//{W}sectPr")) == 2
