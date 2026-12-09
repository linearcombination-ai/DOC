#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Translation Words backlinks with the REAL core, the real English Translation Words and Bible fixtures, the look applied and the Word writer: every word link of a chapter's
//! list has an id and a Word bookmark, every "Used in" link (a `w:hyperlink` to a `use-` bookmark) has its bookmark (no dead use link, no warning about one), the bookmark names
//! are within Word's 40 characters and unique, each entry with a use has a Heading 4 "Used in" under its Heading 2 and one indented paragraph of links, an entry with none has
//! neither; link mode has no id, no bookmark and no paragraph.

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

fn ids_in(parts: &str) -> Vec<String> {
    parts.split("<span id='use-").skip(1).map(|s| format!("use-{}", &s[..s.find('\'').unwrap()])).collect()
}

/// All values of the attribute `name="..."` that follow `marker` in `xml`.
fn attr_values(xml: &str, marker: &str, name: &str) -> Vec<String> {
    let open = format!("{name}=\"");
    xml.split(marker).skip(1).filter_map(|s| {
        let at = s.find(&open)? + open.len();
        Some(s[at..at + s[at..].find('"')?].to_string())
    }).collect()
}

/// The styles of the paragraphs in order and their texts.
fn paragraphs(xml: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for para in xml.split("<w:p>").skip(1) {
        let end = para.find("</w:p>").unwrap();
        let para = &para[..end];
        let style = para.find("w:pStyle w:val=\"").map(|i| &para[i + 16..]).map(|s| s[..s.find('"').unwrap()].to_string()).unwrap_or_default();
        let mut text = String::new();
        let mut rest = para;
        while let Some(i) = rest.find("<w:t ") {
            let after = &rest[i..];
            let gt = after.find('>').unwrap();
            let close = after.find("</w:t>").unwrap();
            text.push_str(&after[gt + 1..close]);
            rest = &after[close..];
        }
        out.push((style, text));
    }
    out
}

/// The ids the `use-` links of HTML point at.
fn links_in(html: &str) -> Vec<String> {
    html.split("href=\"#use-").skip(1).map(|s| format!("use-{}", &s[..s.find('"').unwrap()])).collect()
}

fn assert_no_dead_use_link(d: &Doc, what: &str) {
    let anchors: Vec<String> = attr_values(&d.xml, "<w:hyperlink ", "w:anchor").into_iter().filter(|a| a.starts_with("b_use_")).collect();
    assert!(!anchors.is_empty(), "{what}: the document has use links");
    let marks: Vec<String> = attr_values(&d.xml, "<w:bookmarkStart ", "w:name");
    let set: std::collections::BTreeSet<&String> = marks.iter().collect();
    assert_eq!(set.len(), marks.len(), "{what}: a bookmark name twice");
    for a in &anchors {
        assert!(set.contains(a), "{what}: dead use link {a}");
    }
    for m in &marks {
        assert!(m.chars().count() <= 40, "{what}: {m} is over Word's 40 characters");
    }
    assert!(!d.warnings.iter().any(|w| w.contains("use-") || w.contains("use_")), "{what}: a warning names a use id: {:?}", d.warnings);
}

#[test]
fn a_chapters_word_list_has_ids_and_every_use_link_has_its_bookmark() {
    for mode in ["include", "include_used"] {
        let d = build(&["ulb", "tw"], mode);
        let ids = ids_in(&d.parts);
        assert!(ids.len() > 5, "{mode}: {} ids", ids.len());
        assert!(ids.iter().all(|i| i.starts_with("use-en-jud-1-") && *i == i.to_lowercase()), "{mode}: {ids:?}");
        assert_no_dead_use_link(&d, mode);
        // a bookmark is written for the ids a link points at and for no other use id (the ones beyond the cap would have none)
        let linked: std::collections::BTreeSet<String> = links_in(&d.parts).into_iter().collect();
        assert!(!linked.is_empty() && linked.len() <= ids.len(), "{mode}");
        assert!(linked.iter().all(|l| ids.contains(l)), "{mode}: a use link with no id in a word list");
    }
}

#[test]
fn each_entry_with_a_use_has_used_in_under_its_title_and_one_indented_paragraph_and_an_entry_with_none_has_neither() {
    let d = build(&["ulb", "tw"], "include");
    let paras = paragraphs(&d.xml);
    let used_stems: std::collections::BTreeSet<String> = d.parts.split("<span id='use-").skip(1).map(|s| s.split("href='#en-").nth(1).unwrap().split('\'').next().unwrap().to_string()).collect();
    let mut with = 0;
    let mut without = 0;
    for (i, (style, text)) in paras.iter().enumerate() {
        if style != "Heading2" {
            continue;
        }
        let used = paras.get(i + 1).is_some_and(|(s, t)| s == "Heading4" && t == "Used in");
        if used {
            with += 1;
            let (s2, t2) = &paras[i + 2];
            assert_eq!(s2, "IndentedDefinitionText", "{text}: the paragraph under Used in");
            assert!(t2.starts_with("Jude 1"), "{text}: {t2}");
        } else {
            without += 1;
        }
    }
    assert_eq!(with, used_stems.len(), "an entry for each word that has a use");
    assert!(without > 0, "include has entries for words the Jude text does not use");
    assert_eq!(paras.iter().filter(|(s, t)| s == "Heading4" && t == "Used in").count(), with, "no Used in anywhere else");
    assert_eq!(styled(&d.xml, "Heading3"), 0, "no Heading 3");
}

#[test]
fn include_used_has_a_used_in_for_every_entry_it_keeps() {
    let d = build(&["ulb", "tw"], "include_used");
    let paras = paragraphs(&d.xml);
    let entries = paras.iter().filter(|(s, _)| s == "Heading2").count();
    let used = paras.iter().filter(|(s, t)| s == "Heading4" && t == "Used in").count();
    assert!(entries > 0 && used <= entries && used + 4 >= entries, "{used} of {entries}");
    // an entry's Used in is the first thing under its title
    for (i, (s, text)) in paras.iter().enumerate() {
        if s == "Heading4" && text == "Used in" {
            assert_eq!(paras[i - 1].0, "Heading2");
        }
    }
}

#[test]
fn a_request_of_translation_words_alone_has_no_use_id_and_no_used_in() {
    let d = build(&["tw"], "include");
    assert!(!d.parts.contains("use-") && !d.xml.contains("b_use_"));
    assert!(!paragraphs(&d.xml).iter().any(|(_, t)| t == "Used in"));
}

#[test]
fn link_mode_has_no_use_id_no_bookmark_and_no_used_in() {
    let d = build(&["ulb", "tw"], "link");
    assert!(!d.parts.contains("use-") && !d.parts.contains("Used in"));
    assert!(!d.xml.contains("b_use_") && !d.pdf.contains("use-"));
}

#[test]
fn the_pdf_has_the_ids_and_the_links_for_the_same_parts() {
    let d = build(&["ulb", "tw"], "include");
    let ids = ids_in(&d.pdf);
    assert_eq!(ids.len(), ids_in(&d.parts).len());
    assert!(!links_in(&d.pdf).is_empty());
    for l in links_in(&d.pdf) {
        assert!(ids.contains(&l), "{l}");
    }
}
