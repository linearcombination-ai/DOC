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
LICENCE_LINKS = {"http://creativecommons.org/licenses/by-sa/4.0/", "https://BibleInEveryLanguage.org"}  # the two on the licence page, there since P3b


@pytest.fixture(scope="module")
def built(tmp_path_factory: pytest.TempPathFactory) -> Path:
    data, warnings = gen_docx.build(docx_fixture.two_languages(), "Luke", TITLE1, TITLE2)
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
    data, _ = gen_docx.build(docx_fixture.two_languages(), "Luke", TITLE1, TITLE2)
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
