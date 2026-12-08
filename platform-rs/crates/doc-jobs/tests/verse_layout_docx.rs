#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The verse layouts (`lvo`, `bvo`) in Word. Each verse is a part of its own, `<span class="verse"><span class="verse">text</span></span>`, with no block around it, and the writer
//! once dropped text outside a block: the .docx had the headings (`Jude 1:1`, in the language's own book name) and no Bible text at all. Here the REAL core builds the document from the real Jude fixtures (the ULB, the
//! Translation Notes, the Translation Words; the Spanish ULB, notes and questions), the parts go to the Rust writer as the production job gives them (with the parts' direction), and
//! every verse of the look's own body is looked for in `word/document.xml`: a Bible only, with the notes, questions and words interleaved, left to right and right to left.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use doc_jobs::core_stage::run_core_with_readers;
use doc_jobs::pipeline::{label_sets, prepare, RepoInfo};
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

/// The parts the core gives the Word writer for a Jude request in `lang` (`direction` is the language's, as the catalog says it), and their `is_rtl`.
fn core_parts(lang: &str, direction: &str, types: &[&str], strategy: &str) -> (Vec<String>, Vec<bool>) {
    let resources: Vec<Value> = types.iter().map(|t| json!({"lang_code": lang, "resource_type": t, "book_code": "jud"})).collect();
    let raw = json!({"assembly_strategy_kind": strategy, "document_request_source": "ui", "resource_requests": resources});
    let p = prepare(&raw).unwrap();
    let mut infos = Vec::new();
    let mut readers: HashMap<String, Arc<dyn RepoReader>> = HashMap::new();
    for (i, t) in types.iter().enumerate() {
        let segment = format!("{lang}_{t}");
        infos.push(RepoInfo { index: i, url: format!("https://content.example.invalid/unfoldingWord/{segment}"), segment: segment.clone(), resource_type: (*t).into(), lang_name: "L".into(), localized_lang_name: "L".into(), direction: direction.into() });
        readers.insert(segment.clone(), repo(&segment));
    }
    let labels = label_sets(&Labeler::shipped(), &p.valid);
    let out = run_core_with_readers(&raw, &infos, &[], &readers, "proposed_look", true, false, &labels, None, true).expect("the core builds the document");
    let list: Vec<&Value> = out.parts.as_array().unwrap().iter().filter(|p| p["content"].is_string()).collect();
    (list.iter().map(|p| p["content"].as_str().unwrap().to_string()).collect(), list.iter().map(|p| p["is_rtl"].as_bool().unwrap_or(false)).collect())
}

fn document_xml(parts: &[String], rtl: &[bool]) -> String {
    let refs: Vec<&str> = parts.iter().map(String::as_str).collect();
    let job = doc_docx::Job { book: "Jude", title1: "t1", title2: "t2", year: 2026, parts: &refs, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl };
    let built = doc_docx::body::build(&job).expect("the docx is written");
    String::from_utf8(built.files.iter().find(|(n, _)| n == "word/document.xml").expect("the body part").1.clone()).unwrap()
}

/// The text of the verse parts (a part that is a `span.verse` with no block), as the writer is to write it: tags gone, white space collapsed, XML-escaped.
fn verse_texts(parts: &[String]) -> Vec<String> {
    parts
        .iter()
        .filter(|p| p.starts_with("<span class=\"verse\">"))
        .map(|p| {
            let mut text = String::new();
            let mut in_tag = false;
            for c in p.chars() {
                match c {
                    '<' => in_tag = true,
                    '>' => in_tag = false,
                    c if !in_tag => text.push(c),
                    _ => {}
                }
            }
            let decoded = text.replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">");
            decoded.split_whitespace().collect::<Vec<_>>().join(" ").replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
        })
        .filter(|t| !t.is_empty())
        .collect()
}

fn check(lang: &str, direction: &str, types: &[&str], strategy: &str, first_verse: &str) {
    let what = format!("{lang} {direction} {strategy} {types:?}");
    let (parts, rtl) = core_parts(lang, direction, types, strategy);
    let verses = verse_texts(&parts);
    // Jude has 25 verses; every one is a part of its own in these layouts
    assert_eq!(verses.len(), 25, "{what}: the core gives one span part for each verse of Jude");
    assert_eq!(rtl.iter().any(|r| *r), direction == "rtl", "{what}: the parts carry the language's direction");
    let xml = document_xml(&parts, &rtl);
    let missing: Vec<&String> = verses.iter().filter(|v| !xml.contains(&format!(">{v}</w:t>"))).collect();
    assert!(missing.is_empty(), "{what}: {} of {} verses are not in word/document.xml, the first: {:?}", missing.len(), verses.len(), missing.first());
    assert!(xml.contains(first_verse), "{what}: Jude 1:1 is in the document");
    // the headings are still there (the verse layout is the headings and the text, not the text instead of them)
    assert!(xml.contains(" 1:1</w:t>") && xml.contains(" 1:25</w:t>"), "{what}: the verse headings");
}

#[test]
fn a_bible_only_verse_layout_has_every_verse_in_the_docx() {
    for strategy in ["lvo", "bvo"] {
        check("en", "ltr", &["ulb"], strategy, "Jude, a servant of Jesus Christ");
    }
}

#[test]
fn a_verse_layout_with_notes_and_words_interleaved_has_every_verse_in_the_docx() {
    for strategy in ["lvo", "bvo"] {
        check("en", "ltr", &["ulb", "tn", "tw"], strategy, "Jude, a servant of Jesus Christ");
        check("es-419", "ltr", &["ulb", "tn", "tq"], strategy, "Judas, siervo de Jesucristo");
    }
}

#[test]
fn a_right_to_left_verse_layout_has_every_verse_in_the_docx_and_each_verse_paragraph_is_bidi() {
    for strategy in ["lvo", "bvo"] {
        check("es-419", "rtl", &["ulb"], strategy, "Judas, siervo de Jesucristo");
        check("es-419", "rtl", &["ulb", "tn", "tq"], strategy, "Judas, siervo de Jesucristo");
    }
    let (parts, rtl) = core_parts("es-419", "rtl", &["ulb"], "lvo");
    let xml = document_xml(&parts, &rtl);
    let own = xml.split("<w:p>").find(|p| p.contains("Judas, siervo de Jesucristo")).expect("the paragraph of Jude 1:1");
    assert!(own.contains("<w:bidi/>"), "{own}");
}

#[test]
fn the_chapter_layout_still_has_its_verses_the_same_way() {
    // lbo's verses are inside a `p` of the ULB: the control for the layouts above, which the writer always wrote
    let (parts, rtl) = core_parts("en", "ltr", &["ulb"], "lbo");
    assert!(document_xml(&parts, &rtl).contains("Jude, a servant of Jesus Christ"));
}
