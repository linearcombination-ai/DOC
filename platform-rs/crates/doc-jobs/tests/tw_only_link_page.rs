#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! A request of Translation Words only is not an empty document: the REAL core builds it from the real English Translation Words fixture (and from the Arabic-flagged copy of it),
//! the Word writer makes the .docx, and the file has a Heading 1 with the resource type's name and a paragraph with a hyperlink to the language's Translation Words, the address
//! printed as the link text; the HTML (DOC's own structure, what the web gets) has the same two parts. Include mode is as it was (the whole list under a Heading 2).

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

struct Built {
    parts: Value,
    xml: String,
    rels: String,
}

fn build(lang: &str, direction: &str, types: &[&str], tw_mode: &str, structure: &str) -> Built {
    let resources: Vec<Value> = types.iter().map(|t| json!({"lang_code": lang, "resource_type": t, "book_code": "jud"})).collect();
    let raw = json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "tw_mode": tw_mode, "resource_requests": resources});
    let p = prepare(&raw).unwrap();
    let mut infos = Vec::new();
    let mut readers: HashMap<String, Arc<dyn RepoReader>> = HashMap::new();
    for (i, t) in types.iter().enumerate() {
        // the fixtures are English; the language of the request names the repository the content is read from
        let segment = format!("{lang}_{t}");
        infos.push(RepoInfo { index: i, url: format!("https://content.example.invalid/unfoldingWord/{segment}"), segment: segment.clone(), resource_type: (*t).into(), lang_name: "English".into(), localized_lang_name: "English".into(), direction: direction.into() });
        readers.insert(segment, repo(&format!("en_{t}")));
    }
    let labels = label_sets(&Labeler::shipped(), &p.valid);
    let html_shapes = structure == "as_built";
    let out = run_core_with_readers(&raw, &infos, &[], &readers, structure, !html_shapes, html_shapes, &labels, None, true).expect("the core builds the document");
    let list: Vec<&Value> = out.parts.as_array().unwrap().iter().filter(|p| p["content"].is_string()).collect();
    let contents: Vec<&str> = list.iter().map(|p| p["content"].as_str().unwrap()).collect();
    let rtl: Vec<bool> = list.iter().map(|p| p["is_rtl"].as_bool().unwrap_or(false)).collect();
    let job = doc_docx::Job { book: "Jude", title1: "t1", title2: "t2", year: 2026, parts: &contents, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: &rtl };
    let built = doc_docx::body::build(&job).expect("the docx is written");
    let file = |name: &str| String::from_utf8(built.files.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("{name}")).1.clone()).unwrap();
    Built { parts: out.parts, xml: file("word/document.xml"), rels: file("word/_rels/document.xml.rels") }
}

#[test]
fn a_document_of_translation_words_only_has_a_heading_and_a_hyperlink_in_the_docx() {
    let url = "https://bibleineverylanguage.org/resources/languages/en?resource-type=tw";
    let b = build("en", "ltr", &["tw"], "link", "proposed_look");
    assert!(b.xml.contains("<w:pStyle w:val=\"Heading1\"/>"), "a Heading 1");
    assert!(b.xml.contains(">Translation Words</w:t>"), "the resource type's name");
    assert!(b.xml.contains("are not printed in this document. They are available online: "), "the sentence");
    assert!(b.rels.contains(&format!("Target=\"{}\"", url.replace('&', "&amp;"))) && b.rels.contains("TargetMode=\"External\""), "an external relationship to the language's Translation Words: {}", b.rels);
    assert!(b.xml.contains(&format!(">{url}</w:t>")), "the address is the link text");
    assert!(b.xml.contains("<w:hyperlink"), "a hyperlink");
}

#[test]
fn a_right_to_left_document_of_translation_words_only_has_a_bidi_paragraph_and_the_isolate_in_the_docx() {
    let b = build("ar", "rtl", &["tw"], "link", "proposed_look");
    assert!(b.xml.contains("<w:bidi/>"), "a bidi paragraph");
    assert!(b.xml.contains('\u{2066}') && b.xml.contains('\u{2069}'), "the address is fenced in a left-to-right isolate");
    assert!(b.xml.contains(">https://bibleineverylanguage.org/resources/languages/ar?resource-type=tw</w:t>"), "the address is the link text");
}

#[test]
fn the_html_of_the_web_has_the_same_two_parts() {
    let b = build("en", "ltr", &["tw"], "link", "as_built");
    let body = look_body(&b.parts, false);
    let html = b.parts.as_array().unwrap().iter().filter_map(|p| p["content"].as_str()).collect::<Vec<_>>().join("");
    assert!(html.starts_with("<h1 class='book-name'>Translation Words</h1><div>"), "{html}");
    assert!(html.contains("<a href='https://bibleineverylanguage.org/resources/languages/en?resource-type=tw'>https://bibleineverylanguage.org/resources/languages/en?resource-type=tw</a>"));
    assert!(!body.is_empty());
}

#[test]
fn include_mode_still_prints_the_whole_list_and_no_page() {
    // (the look of the definitions themselves is checked in tw_definitions_look.rs: an entry is a Heading 2 under a Heading 1, as with a Bible)
    let b = build("en", "ltr", &["tw"], "include", "proposed_look");
    assert!(!b.xml.contains("are not printed in this document"));
    assert!(b.xml.contains("<w:pStyle w:val=\"Heading2\"/>"), "the definitions");
    assert!(!b.xml.contains("<w:pStyle w:val=\"Heading3\"/>"), "an entry is no longer a Heading 3");
}
