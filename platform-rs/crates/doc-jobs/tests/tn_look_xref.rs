#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The Translation Notes follow the Proposed doc format with `xref_links` on, the product's default: the REAL core builds a Jude document from the real fixtures
//! (the English notes, the ULB, the Spanish questions), the look is applied, and the Word writer's styles are counted. Since 05fa7370 the verse heading of the notes is
//! `<h4 id="...">`; the look once knew the notes only by the literal `<h4>`, so with `xref_links` on every document with notes kept DOC's own levels (the verse reference a Heading 4,
//! the note title a Heading 5, the note text Normal). The checks: a verse reference is a Heading 2 (one for each verse that has notes), a note title a Heading 4, the note text
//! Indented definition text, no Heading 5; the same with `xref_links` off; for the notes alone, with the Bible, with the questions, and with the two introduction switches off and on.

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

/// A chapter introduction the Jude fixture lacks (the notes have the book introduction only).
const CHAPTER_INTRO: &str = "# Jude 1 General Notes\n\n#### Structure and formatting\n\nThe chapter is one letter.\n\n#### Other\n\nA second part.\n";

fn repo(name: &str, chapter_intro: bool) -> Arc<dyn RepoReader> {
    let root = content_root().join(name);
    let mut r = MemRepo::new();
    walk(&root, &root, &mut r);
    if chapter_intro && name.ends_with("_tn") {
        r = r.with("jud/01/intro.md", CHAPTER_INTRO);
    }
    Arc::new(r)
}

struct Doc {
    parts: String,
    xml: String,
}

/// The look's parts (joined) and the `word/document.xml` the writer makes from them, for Jude in `lang` with `types`.
fn build(lang: &str, types: &[&str], xref_links: bool, book_intro: bool, chapter_intro: bool) -> Doc {
    let resources: Vec<Value> = types.iter().map(|t| json!({"lang_code": lang, "resource_type": t, "book_code": "jud"})).collect();
    let raw = json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "resource_requests": resources, "show_tn_book_intro": book_intro, "show_tn_chapter_intro": chapter_intro});
    let p = prepare(&raw).unwrap();
    let mut infos = Vec::new();
    let mut readers: HashMap<String, Arc<dyn RepoReader>> = HashMap::new();
    for (i, t) in types.iter().enumerate() {
        let segment = format!("{lang}_{t}");
        infos.push(RepoInfo { index: i, url: format!("https://content.example.invalid/unfoldingWord/{segment}"), segment: segment.clone(), resource_type: (*t).into(), lang_name: "L".into(), localized_lang_name: "L".into(), direction: "ltr".into() });
        readers.insert(segment.clone(), repo(&segment, chapter_intro));
    }
    let labels = label_sets(&Labeler::shipped(), &p.valid);
    let out = run_core_with_readers(&raw, &infos, &[], &readers, "proposed_look", true, false, &labels, None, xref_links).expect("the core builds the document");
    let list: Vec<&Value> = out.parts.as_array().unwrap().iter().filter(|p| p["content"].is_string()).collect();
    let contents: Vec<&str> = list.iter().map(|p| p["content"].as_str().unwrap()).collect();
    let rtl: Vec<bool> = list.iter().map(|p| p["is_rtl"].as_bool().unwrap_or(false)).collect();
    let job = doc_docx::Job { book: "Jude", title1: "t1", title2: "t2", year: 2026, parts: &contents, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: &rtl };
    let built = doc_docx::body::build(&job).expect("the docx is written");
    let xml = String::from_utf8(built.files.iter().find(|(n, _)| n == "word/document.xml").expect("the body part").1.clone()).unwrap();
    Doc { parts: contents.join("\n"), xml }
}

/// The number of paragraphs in a Word style.
fn styled(xml: &str, style: &str) -> usize {
    xml.matches(&format!("<w:pStyle w:val=\"{style}\"/>")).count()
}

/// The verses of Jude the notes fixture has notes for (one file each under `jud/01`).
fn verses_with_notes(lang: &str) -> usize {
    std::fs::read_dir(content_root().join(format!("{lang}_tn/jud/01"))).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".md") && !n.contains("intro")).count()
}

fn count(s: &str, pat: &str) -> usize {
    s.matches(pat).count()
}

/// The look of the notes: parts and Word styles.
fn assert_notes_look(d: &Doc, verses: usize, with_questions: bool, what: &str) {
    assert_eq!(count(&d.parts, "<h2 class=\"tn-verse-ref\""), verses, "{what}: one h2 tn-verse-ref for each verse that has notes");
    assert!(count(&d.parts, "<h4 class=\"tn-note\"") >= verses, "{what}: the note titles are h4 tn-note");
    // the questions keep DOC's own levels (round 14): their h5 is theirs, so with them the h5 is not asked for
    if !with_questions {
        assert_eq!(count(&d.parts, "<h5"), 0, "{what}: no h5 is left (the note title is not a Heading 5)");
    }
    assert!(count(&d.parts, "<p class=\"indented\">") >= verses, "{what}: the note text is indented");
    assert!(!d.parts.contains("<h4 id=") && !d.parts.contains("<h4>Jude 1:"), "{what}: no verse reference is left as an h4");
    assert!(styled(&d.xml, "Heading2") >= verses, "{what}: the verse references are Heading 2: {}", styled(&d.xml, "Heading2"));
    assert!(styled(&d.xml, "Heading4") >= verses, "{what}: the note titles are Heading 4");
    assert!(styled(&d.xml, "IndentedDefinitionText") >= verses, "{what}: the note text is Indented definition text");
    if !with_questions {
        assert_eq!(styled(&d.xml, "Heading5"), 0, "{what}: no Heading 5 in the Word file");
    }
}

#[test]
fn notes_only_with_xref_links_on_have_the_proposed_look_whatever_the_intro_switches() {
    let verses = verses_with_notes("en");
    assert_eq!(verses, 24);
    for (book, chapter) in [(true, true), (true, false), (false, true), (false, false)] {
        let d = build("en", &["tn"], true, book, chapter);
        assert_notes_look(&d, verses, false, &format!("tn only, book intro {book}, chapter intro {chapter}"));
        // the introductions follow their switches
        assert_eq!(d.parts.contains("Introduction to"), book, "book intro {book}");
        assert_eq!(d.parts.contains("General Notes"), chapter, "chapter intro {chapter}");
    }
}

#[test]
fn xref_links_on_and_off_give_the_same_styles() {
    for types in [&["tn"][..], &["ulb", "tn"][..]] {
        for (book, chapter) in [(true, true), (false, false)] {
            let on = build("en", types, true, book, chapter);
            let off = build("en", types, false, book, chapter);
            for style in ["Heading1", "Heading2", "Heading3", "Heading4", "Heading5", "IndentedDefinitionText", "Normal"] {
                assert_eq!(styled(&on.xml, style), styled(&off.xml, style), "{types:?} book intro {book} chapter intro {chapter}: {style}");
            }
        }
    }
}

#[test]
fn the_bible_with_the_notes_and_the_notes_with_the_questions_have_the_look() {
    let verses = verses_with_notes("en");
    assert_notes_look(&build("en", &["ulb", "tn"], true, true, true), verses, false, "ulb + tn");
    let es = verses_with_notes("es-419");
    let d = build("es-419", &["tn", "tq"], true, true, false);
    assert_notes_look(&d, es, true, "tn + tq (es-419)");
    // the questions keep their own levels (decided in round 14): the notes' look is not applied to them
    assert!(d.parts.contains("<h4>"), "the questions' verse references are still h4");
    assert!(count(&d.parts, "<h5") > 0, "the question headings are still h5");
}
