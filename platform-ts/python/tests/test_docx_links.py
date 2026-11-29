"""Item 10: Translation Words (and cross-reference) links in the docx are real hyperlinks that go where the PDF's links go."""

from __future__ import annotations

import re

from docx_inspect import bookmark_names, build, hyperlinks, part, xml, W
import gen_docx

TW_LIST = "<p class=\"tw-list\"><span><a href='#en-abomination'>abomination</a></span>, <span><a href='#en-altar'>altar</a></span></p>"
TW_DEFS = "<h2>Translation Words</h2><h3 id=\"en-abomination\">abomination</h3><p>detestable</p><h3 id=\"en-altar\">altar</h3><p>a place</p>"
XREF = "<h4 class=\"tn-note\" id=\"en-043-ch-001-v-005\">Note</h4><p>See <a class=\"doc-xref\" href=\"#en-043-ch-001-v-005\">1:5</a></p>"


def test_tw_list_words_are_internal_hyperlinks_to_bookmarks_on_the_definitions() -> None:
    z = build([part(TW_LIST), part(TW_DEFS)])
    links = [h for h in hyperlinks(z) if h[0] == "anchor"]
    assert [t for _, _, t in links] == ["abomination", "altar"]
    names = bookmark_names(z)
    assert len(names) == len(set(names)) == 2  # unique, one per definition
    for _, target, _ in links:
        assert target in names  # every internal link has its target in the document
        assert re.fullmatch(r"[A-Za-z][A-Za-z0-9_]{0,39}", target)  # a name Word accepts


def test_same_id_gives_the_same_bookmark_on_both_sides_and_different_ids_differ() -> None:
    assert gen_docx.bookmark_name("en-altar") == gen_docx.bookmark_name("en-altar")
    assert gen_docx.bookmark_name("en-altar") != gen_docx.bookmark_name("en_altar")  # differ only in punctuation
    assert len(gen_docx.bookmark_name("x" * 300)) <= 40


def test_the_link_text_is_inside_the_hyperlink_with_a_visible_link_style() -> None:
    z = build([part(TW_LIST), part(TW_DEFS)])
    doc = xml(z, "word/document.xml")
    for h in doc.iter(f"{W}hyperlink"):
        style = h.find(f".//{W}rStyle")
        assert style is not None and style.get(f"{W}val") == "PlainHyperlinkChar0"


def test_external_links_use_a_relationship_with_the_url() -> None:
    z = build([part("<p class=\"tw-list\"><a href='https://bibleineverylanguage.org/resources/languages/ceb?resource-type=tw'>anghel</a></p>")])
    ext = [h for h in hyperlinks(z) if h[0] == "external" and "resource-type=tw" in h[1]]
    assert ext == [("external", "https://bibleineverylanguage.org/resources/languages/ceb?resource-type=tw", "anghel")]
    rels = z.read("word/_rels/document.xml.rels").decode()
    assert 'TargetMode="External"' in rels


def test_cross_references_between_notes_are_internal_links() -> None:
    z = build([part(XREF)])
    assert ("anchor", gen_docx.bookmark_name("en-043-ch-001-v-005"), "1:5") in hyperlinks(z)
    assert gen_docx.bookmark_name("en-043-ch-001-v-005") in bookmark_names(z)


def test_a_link_without_a_target_is_text_not_a_dead_link() -> None:
    data, warnings = gen_docx.build([part("<p>see <a href='#en-missing'>missing</a></p>")], "Luke", "t1", "t2")
    assert any("en-missing" in w for w in warnings)
    import io
    import zipfile

    z = zipfile.ZipFile(io.BytesIO(data))
    assert [h for h in hyperlinks(z) if h[2] == "missing"] == []
    assert "missing" in "".join(t.text or "" for t in xml(z, "word/document.xml").iter(f"{W}t"))


def test_the_package_is_still_well_formed_xml_with_all_parts() -> None:
    z = build([part(TW_LIST), part(TW_DEFS), part(XREF)])
    for name in z.namelist():
        if name.endswith((".xml", ".rels")):
            xml(z, name)  # raises on a malformed part
