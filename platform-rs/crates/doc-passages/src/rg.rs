//! PASS-1 (Reviewer's Guide): `RgParagraphs` (seam S-A') to `BibleReference[]`
//! (`reviewers_guide/parser.py:191-273, 368-460`, `resource_lookup.py:17-62`).
//!
//! The endpoints use only each section's `bible_reference`, but DOC parses every section first
//! and one malformed section fails the whole file (register P10); that failure is reproduced.

use crate::pytext::{py_split_whitespace, py_strip};

use crate::model::BibleReference;
use crate::refs::{english_names, first_is_digit, rg_parse_bible_reference, PyError};

/// `find_bible_references`: `(texts between references, references)`.
pub fn find_bible_references(paragraphs: &[String]) -> Result<(Vec<String>, Vec<String>), PyError> {
    let names = english_names();
    let is_name = |s: &str| names.contains(&s);
    let testament = paragraphs.get(2).ok_or(PyError("IndexError"))?;
    let old = py_strip(testament).contains("Old Testament");
    let mut between: Vec<String> = Vec::new();
    let mut references: Vec<String> = Vec::new();
    let mut current: Vec<String> = Vec::new();
    let mut inside = false;
    for paragraph in paragraphs {
        let text = py_strip(paragraph);
        let words = py_split_whitespace(text);
        let is_reference = if old {
            (words.len() > 1
                && (is_name(words[0]) || is_name(&format!("{} {}", words[0], words[1])))
                && (first_is_digit(words[1]) || (words.len() > 2 && first_is_digit(words[2]))))
                || (words.len() > 3 && is_name(&format!("{} {} Solomon", words[0], words[1])) && first_is_digit(words[3]))
        } else {
            words.len() > 1 && words.len() < 5 && (is_name(words[0]) || is_name(&format!("{} {}", words[0], words[1])))
        };
        if is_reference {
            if text.ends_with("continued") || (!old && text.contains('\t')) {
                continue;
            }
            if inside && !current.is_empty() {
                between.push(current.join(" "));
                current.clear();
            }
            references.push(text.to_string());
            inside = true;
            continue;
        }
        if inside {
            current.push(text.to_string());
        }
    }
    if !current.is_empty() {
        between.push(current.join(" "));
    }
    Ok((between, references))
}

/// What `parse_text` can raise beyond the reference itself: the final `ParsedText(...)` reads
/// `part_1`, `part1_directive`, `part_2`, `part2_directive`, bound only when the section text
/// contains a `Part 1` and a `Part 2` marker (register P10).
fn parse_text_check(text: &str, raw: &str) -> Result<BibleReference, PyError> {
    let reference = rg_parse_bible_reference(raw)?;
    let text = text.replace(&format!("{raw} continued"), "");
    if !text.contains("Part 1") || !text.contains("Part 2") {
        return Err(PyError("UnboundLocalError"));
    }
    Ok(reference)
}

/// `parsed_texts_from_docx` + `create_rgbooks_from_parsed_texts` + the endpoint's flatten:
/// zip truncates to the shorter list, then references are grouped by book, then chapter, in
/// first-appearance order, and flattened again.
pub fn rg_references(paragraphs: &[String]) -> Result<Vec<BibleReference>, PyError> {
    let (between, references) = find_bible_references(paragraphs)?;
    let mut parsed: Vec<BibleReference> = Vec::new();
    for (text, raw) in between.iter().zip(references.iter()) {
        parsed.push(parse_text_check(text, raw)?);
    }
    let mut books: Vec<(String, Vec<(i64, Vec<BibleReference>)>)> = Vec::new();
    for r in parsed {
        let bi = match books.iter().position(|(c, _)| *c == r.book_code) {
            Some(i) => i,
            None => {
                books.push((r.book_code.clone(), Vec::new()));
                books.len() - 1
            }
        };
        let chapters = &mut books[bi].1;
        let ci = match chapters.iter().position(|(c, _)| *c == r.start_chapter) {
            Some(i) => i,
            None => {
                chapters.push((r.start_chapter, Vec::new()));
                chapters.len() - 1
            }
        };
        chapters[ci].1.push(r);
    }
    Ok(books.into_iter().flat_map(|(_, chs)| chs.into_iter().flat_map(|(_, rs)| rs)).collect())
}

/// The endpoints' localisation: set `lang_code`, replace `book_name` with the language's name for
/// the book when its USFM list has one.
pub fn localize(refs: Vec<BibleReference>, lang: &str, books: &[(String, String)]) -> Vec<BibleReference> {
    refs.into_iter()
        .map(|mut r| {
            if let Some((_, name)) = books.iter().rev().find(|(c, _)| *c == r.book_code) {
                r.book_name = name.clone();
            }
            r.lang_code = Some(lang.to_string());
            r
        })
        .collect()
}
