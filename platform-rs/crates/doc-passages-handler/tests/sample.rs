#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The sample Passages documents for the captain's Word check (gate G1): one request that has what the document has to show (a prose passage, a short poem,
//! a cross-chapter range, a bridged verse in Spanish, a passage one language does not have available, a long chapter, Psalm 119 that is taller than a page),
//! built from the real USFM of the pinned repositories (`DOC_VERSE_PINS`, CI) through the core, the job and the Rust writer, in three flag sets:
//!
//! * `as_built`: the default (Python's behaviour, with the captain's two decisions: pairing by identity and the bridge's text under every member);
//! * `fixed`: every registered repair on (middle chapters of a cross-chapter range, headings apart, numeric verse order, tight word markup and notes);
//! * `as_built-python-bridge`: as built with the bridge rule off (`-bridge_text_under_each_member`): the empty cell DOC's Python leaves for a bridged verse.
//!
//! Written to `DOC_PASSAGES_SAMPLE_OUT` (skipped without it and without the pins), with each document's job JSON and findings next to it.

mod support;

use std::collections::HashMap;
use std::path::PathBuf;

use doc_passages::build::{build, plan_language, LangInput};
use doc_passages::job::{build_job, NowParts};
use doc_passages::model::PassagesRequest;
use doc_passages::Compat;
use doc_passages_handler::docx::passages_docx;
use doc_verse::BookVerses;
use serde_json::{json, Value};
use support::{fixture, usfm::read_usfm_source};

struct Want {
    book: &'static str,
    en: &'static str,
    es: &'static str,
    chapter: i64,
    verses: &'static str,
    end_chapter: Option<i64>,
    end_verse: Option<&'static str>,
    es_available: bool,
}

#[allow(clippy::too_many_arguments)]
const fn w(book: &'static str, en: &'static str, es: &'static str, chapter: i64, verses: &'static str, end_chapter: Option<i64>, end_verse: Option<&'static str>, es_available: bool) -> Want {
    Want { book, en, es, chapter, verses, end_chapter, end_verse, es_available }
}

const WANTED: [Want; 11] = [
    w("mrk", "Mark", "Marcos", 1, "1-8", None, None, true),
    w("psa", "Psalms", "Salmos", 23, "1-6", None, None, true),
    w("gen", "Genesis", "Génesis", 1, "1", Some(3), Some("5"), true),
    w("gen", "Genesis", "Génesis", 7, "18-21", None, None, true),
    w("gen", "Genesis", "Génesis", 7, "19", None, None, true),
    w("jud", "Jude", "Judas", 1, "3", None, None, false),
    w("jhn", "John", "Juan", 3, "16-17", None, None, true),
    w("psa", "Psalms", "Salmos", 119, "1-176", None, None, true),
    w("rom", "Romans", "Romanos", 8, "1-39", None, None, true),
    w("mat", "Matthew", "Mateo", 5, "1-12", None, None, true),
    w("psa", "Psalms", "Salmos", 1, "1-6", None, None, true),
];

fn request() -> PassagesRequest {
    let mut refs: Vec<Value> = Vec::new();
    for x in &WANTED {
        for (lang, name, available) in [("en", x.en, true), ("es-419", x.es, x.es_available)] {
            refs.push(json!({"is_available": available, "reference": {"lang_code": lang, "book_code": x.book, "book_name": name, "start_chapter": x.chapter, "start_chapter_verse_ref": x.verses, "end_chapter": x.end_chapter, "end_chapter_verse_ref": x.end_verse}}));
        }
    }
    serde_json::from_value(json!({"lang0_code": "en", "lang0_name": "English", "lang1_code": "es-419", "lang1_name": "Español (Latinoamérica)", "bible_references": refs})).unwrap()
}

#[test]
fn sample_documents_for_the_captains_word_check() {
    let (Ok(pins), Ok(out)) = (std::env::var("DOC_VERSE_PINS"), std::env::var("DOC_PASSAGES_SAMPLE_OUT")) else {
        eprintln!("DOC_VERSE_PINS or DOC_PASSAGES_SAMPLE_OUT not set: skipped");
        return;
    };
    let out = PathBuf::from(out);
    std::fs::create_dir_all(&out).unwrap();
    let oracle = fixture("verse_oracle.json.gz");
    let mut books: HashMap<String, Vec<BookVerses>> = HashMap::new();
    for b in oracle["books"].as_array().unwrap() {
        let (repo, lang, book) = (b["repo"].as_str().unwrap(), b["lang"].as_str().unwrap(), b["book"].as_str().unwrap());
        if !["en", "es-419"].contains(&lang) || !WANTED.iter().any(|x| x.book == book) {
            continue;
        }
        let Some(src) = read_usfm_source(&PathBuf::from(&pins).join(repo), repo, lang, book) else { continue };
        books.entry(lang.to_string()).or_default().push(BookVerses::from_usfm(&doc_usfm::usfm::parse_book(&src)));
    }
    let req = request();
    let types = |lang: &str| -> Vec<String> { if lang == "en" { vec!["tn-condensed".into(), "tn".into(), "tw".into(), "ulb".into()] } else { vec!["tn".into(), "tq".into(), "tw".into(), "ulb".into()] } };
    let refs_for = |lang: &str| req.bible_references.iter().filter(|b| b.reference.lang_code.as_deref() == Some(lang)).cloned().collect::<Vec<_>>();
    let now = NowParts { year: 2026, month: 12, day: 2, hour: 9, minute: 30, second: 0 };
    let flag_sets = [("as_built", Compat::as_built()), ("fixed", Compat::fixed()), ("as_built-python-bridge", Compat::as_built().with_overrides("-bridge_text_under_each_member").unwrap())];
    for (label, compat) in flag_sets {
        let p0 = plan_language("en", &refs_for("en"), &types("en"));
        let p1 = plan_language("es-419", &refs_for("es-419"), &types("es-419"));
        let empty: Vec<BookVerses> = Vec::new();
        let built = build(&req, &LangInput { usfm_type: &p0.usfm_type, books: books.get("en").unwrap_or(&empty), scheme: None }, &LangInput { usfm_type: &p1.usfm_type, books: books.get("es-419").unwrap_or(&empty), scheme: None }, &compat).unwrap();
        let job = build_job(&req, &built, &now, &compat);
        let docx = passages_docx(&job).unwrap();
        for (n, bytes) in doc_docx::package::read_parts(&docx).unwrap() {
            roxmltree::Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap_or_else(|e| panic!("{label}/{n}: {e}"));
        }
        std::fs::write(out.join(format!("passages-sample.{label}.docx")), &docx).unwrap();
        std::fs::write(out.join(format!("passages-sample.{label}.job.json")), serde_json::to_vec_pretty(&job).unwrap()).unwrap();
        std::fs::write(out.join(format!("passages-sample.{label}.findings.json")), serde_json::to_vec_pretty(&built.findings).unwrap()).unwrap();
        let split: Vec<usize> = job.rows.iter().enumerate().filter(|(_, r)| !r.plan.cant_split).map(|(i, _)| i + 1).collect();
        let breaks: Vec<usize> = job.rows.iter().enumerate().filter(|(_, r)| r.plan.page_break_before).map(|(i, _)| i + 1).collect();
        println!("{label}: {} rows, {} findings, rows that may split {split:?}, rows that start a page {breaks:?}, {} bytes", job.rows.len(), built.findings.len(), docx.len());
    }
}
