#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The Translation Words definitions (`tw_mode` include or include_used) in the Proposed look, with the REAL core, the real English Translation Words and Bible fixtures, the
//! look applied and the Word writer's styles counted: a Heading 1 with the resource type's name that starts a page, each entry a Heading 2, its sections Heading 4 with the text
//! under them indented, bullets as bullets (no list item without a style), no Heading 3. A request of Translation Words alone has the same look as one with a Bible, without the
//! page break (nothing comes before it). The PDF's stylesheet has the page break rule for such a document and for no other, and link mode is what it was.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use doc_jobs::core_stage::run_core_with_readers;
use doc_jobs::pipeline::{label_sets, look_body, prepare, RepoInfo};
use doc_l10n::Labeler;
use doc_lookup::reader::{MemRepo, RepoReader};
use serde_json::{json, Value};

fn content_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/content")
}

fn walk(root: &Path, dir: &Path, repo: &mut MemRepo) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            walk(root, &p, repo);
        } else {
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            *repo = std::mem::take(repo).with_bytes(&rel, &std::fs::read(&p).unwrap());
        }
    }
}

fn repo(name: &str) -> Arc<dyn RepoReader> {
    let root = content_root().join(name);
    let mut r = MemRepo::new();
    walk(&root, &root, &mut r);
    Arc::new(r)
}

struct Doc {
    /// the look's parts, joined
    parts: String,
    xml: String,
    warnings: Vec<String>,
    /// the PDF's HTML document of the same parts
    pdf: String,
}

fn build(types: &[&str], tw_mode: &str) -> Doc {
    let resources: Vec<Value> = types.iter().map(|t| json!({"lang_code": "en", "resource_type": t, "book_code": "jud"})).collect();
    let raw = json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "tw_mode": tw_mode, "resource_requests": resources});
    let p = prepare(&raw).unwrap();
    let mut infos = Vec::new();
    let mut readers: HashMap<String, Arc<dyn RepoReader>> = HashMap::new();
    for (i, t) in types.iter().enumerate() {
        let segment = format!("en_{t}");
        infos.push(RepoInfo { index: i, url: format!("https://content.example.invalid/unfoldingWord/{segment}"), segment: segment.clone(), resource_type: (*t).into(), lang_name: "English".into(), localized_lang_name: "English".into(), direction: "ltr".into() });
        readers.insert(segment.clone(), repo(&segment));
    }
    let labels = label_sets(&Labeler::shipped(), &p.valid);
    let out = run_core_with_readers(&raw, &infos, &[], &readers, "proposed_look", true, false, &labels, None, true).expect("the core builds the document");
    let list: Vec<&Value> = out.parts.as_array().unwrap().iter().filter(|p| p["content"].is_string()).collect();
    let contents: Vec<&str> = list.iter().map(|p| p["content"].as_str().unwrap()).collect();
    let rtl: Vec<bool> = list.iter().map(|p| p["is_rtl"].as_bool().unwrap_or(false)).collect();
    let job = doc_docx::Job { book: "Jude", title1: "t1", title2: "t2", year: 2026, parts: &contents, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: &rtl };
    let built = doc_docx::body::build(&job).expect("the docx is written");
    let xml = String::from_utf8(built.files.iter().find(|(n, _)| n == "word/document.xml").expect("the body part").1.clone()).unwrap();
    let pdf = doc_look::html::pdf_document_full(&look_body(&out.parts, false), "Jude", "t1", "t2", 2026, None, None, None, false);
    Doc { parts: contents.join("\n"), xml, warnings: built.warnings.clone(), pdf }
}

fn styled(xml: &str, style: &str) -> usize {
    xml.matches(&format!("<w:pStyle w:val=\"{style}\"/>")).count()
}

/// The text of the paragraphs in a style (runs joined).
fn texts(xml: &str, style: &str) -> Vec<String> {
    let mut out = Vec::new();
    for para in xml.split("<w:p>").skip(1) {
        if para.starts_with(&format!("<w:pPr><w:pStyle w:val=\"{style}\"/>")) {
            let end = para.find("</w:p>").unwrap();
            let mut text = String::new();
            let mut rest = &para[..end];
            while let Some(i) = rest.find("<w:t ") {
                let after = &rest[i..];
                let gt = after.find('>').unwrap();
                let close = after.find("</w:t>").unwrap();
                text.push_str(&after[gt + 1..close]);
                rest = &after[close..];
            }
            out.push(text);
        }
    }
    out
}

fn entries(parts: &str) -> usize {
    parts.matches("<h2 id=\"en-").count()
}

/// The look of the block, as the Word file shows it.
fn assert_definitions_look(d: &Doc, what: &str, word: &str) {
    let n = entries(&d.parts);
    assert!(n >= 1, "{what}: the block has entries");
    assert_eq!(styled(&d.xml, "Heading2"), n, "{what}: each entry is a Heading 2 (and nothing else is)");
    assert_eq!(styled(&d.xml, "Heading3"), 0, "{what}: no Heading 3");
    assert!(styled(&d.xml, "Heading4") >= n, "{what}: the sections of the entries are Heading 4: {}", styled(&d.xml, "Heading4"));
    assert!(styled(&d.xml, "IndentedDefinitionText") >= n, "{what}: the text under a section is indented");
    assert!(styled(&d.xml, "ListBullet3") > 0, "{what}: the bullets are bullets");
    assert!(!d.warnings.iter().any(|w| w.contains("no style for")), "{what}: no element without a style: {:?}", d.warnings);
    assert!(!d.parts.contains("<li>") && !d.parts.contains("<h3"), "{what}: no list item or Heading 3 is left in the parts");
    assert!(texts(&d.xml, "Heading1").iter().any(|t| t == "Translation Words"), "{what}: a Heading 1 for the block");
    assert!(texts(&d.xml, "Heading2").iter().any(|t| t == word), "{what}: {word} is the Heading 2 of its entry: {:?}", texts(&d.xml, "Heading2"));
}

#[test]
fn a_bible_with_the_definitions_of_all_the_words_has_the_block_in_the_look_and_a_page_break_before_it() {
    let d = build(&["ulb", "tw"], "include");
    assert_definitions_look(&d, "ulb + tw, include", "children");
    assert_eq!(d.xml.matches("<w:pageBreakBefore/>").count(), 1, "one page break, before the block");
    let at = d.xml.find("<w:pageBreakBefore/>").unwrap();
    let para = &d.xml[d.xml[..at].rfind("<w:p>").unwrap()..];
    assert!(para.starts_with("<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/><w:pageBreakBefore/>") && para[..para.find("</w:p>").unwrap()].contains(">Translation Words</w:t>"), "{}", &para[..300.min(para.len())]);
    // every entry of the fixture is in the block
    assert_eq!(entries(&d.parts), std::fs::read_dir(content_root().join("en_tw/bible/kt")).unwrap().count() + std::fs::read_dir(content_root().join("en_tw/bible/names")).unwrap().count() + std::fs::read_dir(content_root().join("en_tw/bible/other")).unwrap().count());
}

#[test]
fn a_bible_with_the_definitions_of_the_words_used_has_the_same_look() {
    let d = build(&["ulb", "tw"], "include_used");
    assert_definitions_look(&d, "ulb + tw, include_used", "Christ");
    assert_eq!(d.xml.matches("<w:pageBreakBefore/>").count(), 1);
    let all = build(&["ulb", "tw"], "include");
    assert!(entries(&d.parts) < entries(&all.parts), "the words used are fewer than all");
}

#[test]
fn a_request_of_translation_words_alone_has_the_look_of_one_with_a_bible_and_no_unstyled_item() {
    let d = build(&["tw"], "include");
    assert_definitions_look(&d, "tw only, include", "children");
    assert_eq!(d.xml.matches("<w:pageBreakBefore/>").count(), 0, "the block is the first title of the document: nothing to break from");
    assert_eq!(styled(&d.xml, "Heading1"), 1);
    let with = build(&["ulb", "tw"], "include");
    assert_eq!(entries(&d.parts), entries(&with.parts));
    // the same count of bullets in the block of both documents (the Bible's word lists have none)
    assert_eq!(styled(&d.xml, "ListBullet3"), styled(&with.xml, "ListBullet3"));
    // with a Bible each entry that is used also has a Heading 4 "Used in" (the backlinks), which the words alone cannot have
    let used_in = texts(&with.xml, "Heading4").iter().filter(|t| t.as_str() == "Used in").count();
    assert!(used_in > 0, "the entries used say where");
    assert_eq!(styled(&d.xml, "Heading4") + used_in, styled(&with.xml, "Heading4"));
}

#[test]
fn a_nested_list_item_is_a_bullet_of_its_own() {
    // `children.md` has a list inside an item ("children of the light" under "characterized by something")
    let d = build(&["tw"], "include");
    let bullets = texts(&d.xml, "ListBullet3");
    assert!(bullets.iter().any(|t| t.contains("children of the light")), "{bullets:?}");
    assert!(bullets.iter().any(|t| t.contains("The phrase \"children of\"")), "the item that holds the list is a bullet too");
}

#[test]
fn the_links_between_entries_are_drawn_plain_and_still_links() {
    let d = build(&["tw"], "include");
    assert!(d.parts.contains("<a class=\"doc-xref doc-tw-link\" href=\"#en-"), "a link to another entry carries the plain class");
    assert!(!d.parts.contains("<a href=\"#en-"), "no link of a definition is left with the colour");
    // a link whose entry is in the block is a hyperlink with no character style
    let at = d.xml.find("<w:hyperlink w:anchor=").expect("an internal hyperlink");
    let link = &d.xml[at..d.xml[at..].find("</w:hyperlink>").unwrap() + at];
    assert!(!link.contains("w:rStyle"), "{link}");
}

#[test]
fn link_mode_has_no_block_no_page_break_and_no_rule() {
    let d = build(&["ulb", "tw"], "link");
    assert_eq!(entries(&d.parts), 0);
    assert!(!d.xml.contains("pageBreakBefore") && !d.parts.contains("page-break-before"));
    assert!(!d.pdf.contains("h1.page-break-before"), "no rule in the PDF's stylesheet");
    assert!(texts(&d.xml, "Heading1").iter().filter(|t| *t == "Translation Words").count() >= 1, "the chapter's word list heading is there as before");
}

#[test]
fn the_pdf_has_the_page_break_rule_for_the_block_and_the_title_has_the_class() {
    let d = build(&["ulb", "tw"], "include");
    assert!(d.pdf.contains("h1.page-break-before { break-before: page; }"), "the rule is in the stylesheet");
    assert!(d.pdf.contains("<h1 class=\"resource-title page-break-before\">Translation Words</h1>"));
    assert!(d.pdf.contains("a.doc-xref"), "the plain rule of the links is in the stylesheet too");
    // a document of the words alone has no break to make
    let only = build(&["tw"], "include");
    assert!(!only.pdf.contains("h1.page-break-before") && !only.pdf.contains("page-break-before"));
}

#[test]
fn the_three_writers_name_the_page_break_class_alike() {
    assert_eq!(doc_docx::body::PAGE_BREAK_CLASS, doc_model::model::PAGE_BREAK_CLASS);
    assert_eq!(doc_look::css::PAGE_BREAK_CLASS, doc_model::model::PAGE_BREAK_CLASS);
    assert_eq!(doc_interleave::tw::DEFINITION_LINK_CLASS.split(' ').next(), Some(doc_model::model::XREF_CLASS), "the definitions' links carry the shared plain class first");
}
