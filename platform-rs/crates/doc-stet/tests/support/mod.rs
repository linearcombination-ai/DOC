//! Shared helpers of the golden tests: the committed fixtures, the bundled source files, the verse maps Python left.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;

use doc_stet::{LoadedBook, RefContext};
use doc_verse::{BookVerses, ChapterVerses, Line, LineKind, VerseText};
use serde_json::Value;

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

pub fn fixture(name: &str) -> Value {
    let path = repo_root().join("platform-rs/fixtures/stet-passages").join(name);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut text = String::new();
    flate2::read::GzDecoder::new(bytes.as_slice()).read_to_string(&mut text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

pub fn pairs(v: &Value) -> Vec<(String, String)> {
    v.as_array().map(|a| a.iter().map(|p| (p[0].as_str().unwrap_or("").to_string(), p[1].as_str().unwrap_or("").to_string())).collect()).unwrap_or_default()
}

pub fn english() -> Vec<(String, String)> {
    doc_model::tables::english_names_read().into_iter().map(|(c, n)| (c.to_string(), n.to_string())).collect()
}

/// The bundled source file of a language (`backend/stet/data/stet_<lang>.docx`).
pub fn bundled(lang: &str) -> Vec<u8> {
    let path = repo_root().join(format!("backend/stet/data/stet_{lang}.docx"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

pub fn crafted(name: &str) -> Vec<u8> {
    let path = repo_root().join("platform-rs/fixtures/stet-passages/stet_crafted").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `(label, html)` verse maps to the model: the paragraphs Python's HTML yields as lines.
pub fn book_from_oracle(code: &str, chapters: &Value) -> BookVerses {
    let mut out = BookVerses { book: code.to_string(), chapters: Vec::new() };
    let Some(map) = chapters.as_object() else { return out };
    for (num, verses) in map {
        let mut vs = Vec::new();
        for v in verses.as_array().into_iter().flatten() {
            let label = v[0].as_str().unwrap_or("").to_string();
            let html = v[1].as_str().unwrap_or("");
            let (first, last) = match label.split_once('-') {
                Some((a, b)) => (a.trim().parse().unwrap_or(0), b.trim().parse().unwrap_or(0)),
                None => {
                    let n = label.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0);
                    (n, n)
                }
            };
            let lines = doc_verse::oracle::verse_paragraphs(html).into_iter().map(|text| Line { kind: LineKind::Prose, marker: String::new(), level: 0, text }).collect();
            vs.push(VerseText { written: label.clone(), label, first, last, glued: false, lines, bare_lines: None, headings: Vec::new() });
        }
        out.chapters.push(ChapterVerses { number: num.parse().unwrap_or(0), verses: vs });
    }
    out
}

/// `(lang, book, resource type name)` to the verse map Python left.
pub fn typed_books() -> HashMap<(String, String, String), BookVerses> {
    let oracle = fixture("verse_oracle.json.gz");
    oracle["books"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| ((b["lang"].as_str().unwrap().to_string(), b["book"].as_str().unwrap().to_string(), b["resource_type"].as_str().unwrap().to_string()), book_from_oracle(b["book"].as_str().unwrap(), &b["chapters"])))
        .collect()
}

pub fn loaded(doc: &Value, side: &str, books: &HashMap<(String, String, String), BookVerses>) -> Vec<LoadedBook> {
    doc["books"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["side"] == side)
        .map(|b| {
            let key = (b["lang"].as_str().unwrap().to_string(), b["book"].as_str().unwrap().to_string(), b["resource_type"].as_str().unwrap().to_string());
            LoadedBook { lang: key.0.clone(), resource_type_name: key.2.clone(), national_book_name: b["national_book_name"].as_str().unwrap().to_string(), verses: books.get(&key).unwrap_or_else(|| panic!("no verse map for {key:?}")).clone() }
        })
        .collect()
}

pub fn ctx<'a>(lang0: &'a str, lang1: &'a str, l0: &'a [(String, String)], l1: &'a [(String, String)], en: &'a [(String, String)]) -> RefContext<'a> {
    RefContext { lang0_code: lang0, lang1_code: lang1, lang0_books: l0, lang1_books: l1, english: en }
}
