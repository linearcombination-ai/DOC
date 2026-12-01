//! The structure tests of python/tests (test_docx_front_matter.py, test_docx_links.py, test_docx_running_header.py), ported: the same inputs and the same
//! assertions, on the Rust writer's output.

mod support;

use doc_docx::body::{bookmark_name, plan_sections, Kind};
use support::*;

const H1: &str = r#"<h1 class="resource-title">{}</h1>"#;
const SPACE: &str = r#"<p class="line-space"></p>"#;

fn h1(t: &str) -> String {
    H1.replace("{}", t)
}

fn refs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

// ---- front matter (items 2, 8, 11) ----------------------------------------------------------------------------------------------------------------------

fn front_parts() -> Vec<String> {
    vec![h1("Translation Notes"), "<p>x</p>".to_string()]
}

#[test]
fn both_title_page_strings_have_the_same_style_and_no_run_overrides() {
    let p = front_parts();
    let z = build(&refs(&p));
    let paras = paragraphs(&z);
    let titled: Vec<&Para> = paras.iter().filter(|p| p.text.starts_with("Cebuano") || p.text.starts_with("English")).collect();
    assert_eq!(titled.iter().map(|p| &p.text[..7]).collect::<Vec<_>>(), ["Cebuano", "English"]);
    assert!(titled[0].style == "Title" && titled[1].style == "Title");
    assert!(titled[0].run_overrides == 0 && titled[1].run_overrides == 0);
    let props = style_props(&z, &titled[0].style);
    assert_eq!(props.get("bold").map(String::as_str), Some("true"));
    assert!(props.get("size").is_some_and(|s| !s.is_empty()));
}

#[test]
fn empty_second_string_leaves_no_bold_title_paragraph() {
    let p = front_parts();
    let z = build_with(&refs(&p), "Luke", TITLE1, "");
    let titles: Vec<String> = paragraphs(&z).into_iter().filter(|p| p.style == "Title").map(|p| p.text).collect();
    assert_eq!(titles, [TITLE1]);
}

#[test]
fn no_table_of_contents_anywhere_in_the_package() {
    let p = front_parts();
    let z = build(&refs(&p));
    for (name, data) in &z.parts {
        if name.ends_with(".xml") || name.ends_with(".rels") {
            let text = String::from_utf8(data.clone()).expect("utf8");
            assert!(!text.replace("TOCHeading", "TOC").contains("TOC"), "{name} mentions a TOC");
            assert!(!text.to_lowercase().contains("table of contents"), "{name} mentions a table of contents");
            assert!(!text.contains("docPartGallery"), "{name} has a built-in building block (a TOC control)");
        }
    }
    assert!(!String::from_utf8(z.raw("word/settings.xml")).expect("utf8").contains("updateFields"));
    assert!(!z.xml("word/document.xml").all("w:instrText").iter().any(|e| e.text.trim().starts_with("TOC")));
}

#[test]
fn no_blank_page_and_front_matter_ends_with_the_license_then_the_section_break() {
    let p = front_parts();
    let z = build(&refs(&p));
    let paras = paragraphs(&z);
    assert!(!paras.iter().any(|p| p.text.contains("intentionally blank")));
    let section_break = paras.iter().position(|p| p.has_section_break).expect("a section break");
    let license_start = paras.iter().position(|p| p.has_page_break).expect("the license page break");
    assert!(!paras[license_start + 1..=section_break].iter().any(|p| p.has_page_break));
    assert!(paras[section_break - 1].style == "Normal" && paras[section_break - 2].style == "LicenseText");
    assert_eq!(paras[..=section_break].iter().filter(|p| p.has_page_break).count(), 1);
    assert_eq!(z.xml("word/document.xml").all("w:sectPr").len(), 2);
}

// ---- links (item 10) ----------------------------------------------------------------------------------------------------------------------------------

const TW_LIST: &str = "<p class=\"tw-list\"><span><a href='#en-abomination'>abomination</a></span>, <span><a href='#en-altar'>altar</a></span></p>";
const TW_DEFS: &str = "<h2>Translation Words</h2><h3 id=\"en-abomination\">abomination</h3><p>detestable</p><h3 id=\"en-altar\">altar</h3><p>a place</p>";
const XREF: &str = "<h4 class=\"tn-note\" id=\"en-043-ch-001-v-005\">Note</h4><p>See <a class=\"doc-xref\" href=\"#en-043-ch-001-v-005\">1:5</a></p>";

#[test]
fn tw_list_words_are_internal_hyperlinks_to_bookmarks_on_the_definitions() {
    let z = build(&[TW_LIST, TW_DEFS]);
    let links: Vec<_> = hyperlinks(&z).into_iter().filter(|h| h.0 == "anchor").collect();
    assert_eq!(links.iter().map(|l| l.2.as_str()).collect::<Vec<_>>(), ["abomination", "altar"]);
    let names = bookmark_names(&z);
    let mut unique = names.clone();
    unique.sort();
    unique.dedup();
    assert!(names.len() == 2 && unique.len() == 2, "unique, one per definition");
    for (_, target, _) in links {
        assert!(names.contains(&target), "every internal link has its target in the document");
        let mut chars = target.chars();
        assert!(chars.next().is_some_and(|c| c.is_ascii_alphabetic()) && chars.all(|c| c.is_ascii_alphanumeric() || c == '_') && target.len() <= 40, "a name Word accepts");
    }
}

#[test]
fn same_id_gives_the_same_bookmark_on_both_sides_and_different_ids_differ() {
    assert_eq!(bookmark_name("en-altar"), bookmark_name("en-altar"));
    assert_ne!(bookmark_name("en-altar"), bookmark_name("en_altar"));
    assert!(bookmark_name(&"x".repeat(300)).len() <= 40);
}

#[test]
fn the_link_text_is_inside_the_hyperlink_with_a_visible_link_style() {
    let z = build(&[TW_LIST, TW_DEFS]);
    let doc = z.xml("word/document.xml");
    for h in doc.all("w:hyperlink") {
        let style = h.all("w:rStyle");
        assert_eq!(style.first().and_then(|s| s.attr("w:val")), Some("PlainHyperlinkChar0"));
    }
}

#[test]
fn external_links_use_a_relationship_with_the_url() {
    let z = build(&["<p class=\"tw-list\"><a href='https://bibleineverylanguage.org/resources/languages/ceb?resource-type=tw'>anghel</a></p>"]);
    let ext: Vec<_> = hyperlinks(&z).into_iter().filter(|h| h.0 == "external" && h.1.contains("resource-type=tw")).collect();
    assert_eq!(ext, [("external".to_string(), "https://bibleineverylanguage.org/resources/languages/ceb?resource-type=tw".to_string(), "anghel".to_string())]);
    assert!(String::from_utf8(z.raw("word/_rels/document.xml.rels")).expect("utf8").contains(r#"TargetMode="External""#));
}

#[test]
fn cross_references_between_notes_are_internal_links() {
    let z = build(&[XREF]);
    assert!(hyperlinks(&z).contains(&("anchor".to_string(), bookmark_name("en-043-ch-001-v-005"), "1:5".to_string())));
    assert!(bookmark_names(&z).contains(&bookmark_name("en-043-ch-001-v-005")));
}

#[test]
fn a_link_without_a_target_is_text_not_a_dead_link() {
    let z = build_with(&["<p>see <a href='#en-missing'>missing</a></p>"], "Luke", "t1", "t2");
    assert!(z.warnings.iter().any(|w| w.contains("en-missing")));
    assert!(hyperlinks(&z).iter().all(|h| h.2 != "missing"));
    assert!(z.xml("word/document.xml").text_of().contains("missing"));
}

#[test]
fn the_package_is_still_well_formed_xml_with_all_parts() {
    let z = build(&[TW_LIST, TW_DEFS, XREF]);
    for (name, data) in &z.parts {
        if name.ends_with(".xml") || name.ends_with(".rels") {
            parse(data);
        }
    }
}

// ---- running header (item 9) ------------------------------------------------------------------------------------------------------------------------

/// The heading sequence of a real ceb + en Luke document (language by language, chapter by chapter), with a few paragraphs of content under each title.
fn luke_like_parts() -> Vec<String> {
    let mut parts: Vec<String> = vec![h1("Lucas"), SPACE.to_string()];
    for chapter in [1, 2] {
        parts.extend([h1("Unlocked Literal Bible"), format!(r#"<p class="ulb-chapter-num">{chapter}</p><p class="ulb-text">ceb text {chapter}</p>"#), SPACE.to_string()]);
        parts.extend([h1("Translation Words"), r#"<p class="tw-list">word, word</p>"#.to_string(), SPACE.to_string()]);
        parts.extend([h1("Translation Notes"), format!("<h2>Luke {chapter}:1</h2><p>ceb note</p>"), SPACE.to_string()]);
        parts.extend([h1("Translation Questions"), "<h4>Luke question</h4><p>answer</p>".to_string(), SPACE.to_string()]);
    }
    parts.extend([h1("Translation Notes"), "<h2>Introduction to the Gospel of Luke</h2><p>intro</p>".to_string(), SPACE.to_string()]);
    parts.extend([h1("Condensed Translation Notes"), "<h2>Introduction</h2><h4>Outline</h4>".to_string(), SPACE.to_string()]);
    for chapter in [1, 2] {
        parts.extend([h1("Unlocked Literal Bible"), format!(r#"<p class="ulb-chapter-num">{chapter}</p><p class="ulb-text">en text {chapter}</p>"#), SPACE.to_string()]);
        parts.extend([h1("Translation Notes"), format!("<h2>Luke {chapter}:1</h2><p>en note</p>"), SPACE.to_string()]);
    }
    parts
}

fn build_luke(parts: &[String]) -> Docx {
    build_with(&refs(parts), "luk", "Cebuano: x", "English: y")
}

#[test]
fn every_content_paragraph_is_under_the_header_of_the_last_resource_title_before_it() {
    let z = build_luke(&luke_like_parts());
    let mut last_title = String::new();
    let mut checked = 0;
    for p in body_paragraphs(&z, "luk") {
        if p.style == "Heading1" {
            last_title = p.text;
            continue;
        }
        if ["LineSpace", "Normal", "PlainHyperlink"].contains(&p.style.as_str()) || p.text.trim().is_empty() {
            continue;
        }
        assert_eq!(p.header_label, last_title, "{:?} sits under the title {last_title:?} but its section's header says {:?}", p.text, p.header_label);
        checked += 1;
    }
    assert!(checked > 10);
}

#[test]
fn a_header_never_names_a_title_that_comes_later() {
    let z = build_luke(&luke_like_parts());
    let paras = body_paragraphs(&z, "luk");
    let first_notes_title = paras.iter().position(|p| p.style == "Heading1" && p.text == "Translation Notes").expect("a notes title");
    let before: Vec<_> = paras[..first_notes_title].iter().filter(|p| !p.text.trim().is_empty() && p.style != "Heading1" && p.style != "LineSpace").collect();
    assert!(!before.is_empty() && before.iter().all(|p| p.header_label != "Translation Notes"));
    assert_eq!(paras[first_notes_title].header_label, "Translation Notes");
}

#[test]
fn book_name_title_followed_directly_by_the_resource_title_shares_its_section() {
    let z = build_luke(&luke_like_parts());
    let paras = body_paragraphs(&z, "luk");
    let book = paras.iter().find(|p| p.text == "Lucas").expect("book");
    let ulb = paras.iter().find(|p| p.text == "Unlocked Literal Bible").expect("ulb");
    assert!(book.section == ulb.section && book.header_label == "Unlocked Literal Bible");
}

#[test]
fn per_language_the_same_resource_gets_its_header_only_where_it_occurs() {
    let z = build_luke(&luke_like_parts());
    let paras = body_paragraphs(&z, "luk");
    let first = paras.iter().position(|p| p.text == "Condensed Translation Notes" && p.style == "Heading1").expect("condensed");
    assert!(paras[..first].iter().all(|p| p.header_label != "Condensed Translation Notes"));
    assert!(paras[first..].iter().any(|p| p.header_label == "Condensed Translation Notes"));
}

#[test]
fn the_header_has_no_page_level_style_reference_to_heading_1() {
    let z = build_luke(&luke_like_parts());
    for (name, data) in &z.parts {
        if name.starts_with("word/header") {
            assert!(!String::from_utf8(data.clone()).expect("utf8").to_lowercase().contains("heading 1"));
        }
    }
}

#[test]
fn sections_are_continuous_after_the_first_and_share_the_footer() {
    let z = build_luke(&luke_like_parts());
    let doc = z.xml("word/document.xml");
    let sects = doc.all("w:sectPr");
    let body_sects = &sects[1..];
    assert!(body_sects.len() > 5);
    assert!(body_sects[0].child("w:type").is_none(), "the first body section starts on a new page after the cover");
    assert!(body_sects[1..].iter().all(|s| s.child("w:type").and_then(|t| t.attr("w:val")) == Some("continuous")));
    let footers: std::collections::BTreeSet<&str> = body_sects.iter().filter_map(|s| s.child("w:footerReference").and_then(|r| r.attr("r:id"))).collect();
    assert_eq!(footers, ["rIdF2"].into_iter().collect());
}

#[test]
fn adjacent_runs_of_one_resource_are_one_section() {
    let parts = [h1("Translation Notes"), "<p>a</p>".to_string(), h1("Translation Notes"), "<p>b</p>".to_string()];
    let kinds = [Kind::Title("Translation Notes".into()), Kind::Content, Kind::Title("Translation Notes".into()), Kind::Content];
    assert_eq!(plan_sections(&kinds), (vec!["Translation Notes".to_string()], vec![]));
    let z = build_luke(&parts);
    let sections: std::collections::BTreeSet<usize> = body_paragraphs(&z, "luk").iter().filter(|p| p.text == "a" || p.text == "b").map(|p| p.section).collect();
    assert_eq!(sections, [1].into_iter().collect());
}

#[test]
fn plan_sections_edge_cases() {
    let t = |s: &str| Kind::Title(s.to_string());
    assert_eq!(plan_sections(&[]), (vec![String::new()], vec![]));
    assert_eq!(plan_sections(&[Kind::Content, t("A"), Kind::Content]), (vec![String::new(), "A".to_string()], vec![0]));
    assert_eq!(plan_sections(&[t("Book"), Kind::Space, t("ULB"), Kind::Content]), (vec!["ULB".to_string()], vec![]));
    assert_eq!(plan_sections(&[t("A"), Kind::Content, Kind::Space, t("B"), Kind::Content]), (vec!["A".to_string(), "B".to_string()], vec![2]));
}

#[test]
fn the_package_with_many_sections_is_well_formed() {
    let z = build_luke(&luke_like_parts());
    for (name, data) in &z.parts {
        if name.ends_with(".xml") || name.ends_with(".rels") {
            parse(data);
        }
    }
    let ct = String::from_utf8(z.raw("[Content_Types].xml")).expect("utf8");
    for name in z.names() {
        if name.starts_with("word/headerL") {
            assert!(ct.contains(&format!(r#"PartName="/{name}""#)));
        }
    }
}
