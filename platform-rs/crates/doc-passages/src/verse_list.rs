//! PASS-1 (exhaustive verse list): `parse_bible_blocks` (`stet_verse_list_parser.py`) and the
//! unique/sort/localise step of `stet_exhaustive_verse_list` (`document_generator.py:558-601`).
//!
//! Python splits on a lookahead (`\n(?=\w+\s+\([\d,; ]+\))`); Rust's `regex` has none, so the split
//! points are found by a small matcher with Python's `\w`, `\s` and `\d`.

use std::collections::HashMap;
use std::sync::OnceLock;

use doc_lookup::pytext::maybe_correct_book_name;
use crate::pytext::{is_decimal_digit, is_py_space, is_py_word, py_strip};
use doc_model::tables::BOOKS;
use regex::Regex;

use crate::compat::Compat;
use crate::model::BibleReference;
use crate::refs::{verse_list_parse_bible_reference, PyError};

/// Match `\w+\s+\([\d,; ]+\)` at the start of `s`; returns `(word end, strongs start, strongs end)` byte offsets.
fn header_at(s: &str) -> Option<(usize, usize, usize)> {
    let mut it = s.char_indices().peekable();
    let mut word_end = 0;
    let mut n_word = 0;
    while let Some(&(i, c)) = it.peek() {
        if is_py_word(c) {
            n_word += 1;
            word_end = i + c.len_utf8();
            it.next();
        } else {
            break;
        }
    }
    if n_word == 0 {
        return None;
    }
    // `\w+` is greedy but may need to give back characters for the `\s+`: a word character is never a
    // space, so no backtracking is needed.
    let mut n_space = 0;
    let mut after_space = word_end;
    while let Some(&(i, c)) = it.peek() {
        if is_py_space(c) {
            n_space += 1;
            after_space = i + c.len_utf8();
            it.next();
        } else {
            break;
        }
    }
    if n_space == 0 {
        return None;
    }
    match it.next() {
        Some((_, '(')) => {}
        _ => return None,
    }
    let start = after_space + 1;
    let mut n = 0;
    let mut end = start;
    while let Some(&(i, c)) = it.peek() {
        if is_decimal_digit(c) || matches!(c, ',' | ';' | ' ') {
            n += 1;
            end = i + c.len_utf8();
            it.next();
        } else {
            break;
        }
    }
    // `[\d,; ]+` is greedy and `\)` must follow; none of its characters is `)`, so no backtracking.
    if n == 0 || !matches!(it.next(), Some((_, ')'))) {
        return None;
    }
    Some((word_end, start, end))
}

/// `re.split(r"\n(?=\w+\s+\([\d,; ]+\))", text)`.
fn split_blocks(text: &str) -> Vec<&str> {
    let mut blocks = Vec::new();
    let mut last = 0;
    for (i, c) in text.char_indices() {
        if c == '\n' && header_at(&text[i + 1..]).is_some() {
            blocks.push(&text[last..i]);
            last = i + 1;
        }
    }
    blocks.push(&text[last..]);
    blocks
}

/// `str.splitlines()`.
pub fn py_splitlines(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut it = s.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        let is_break = matches!(c, '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}');
        if is_break {
            out.push(&s[start..i]);
            let mut next = i + c.len_utf8();
            if c == '\r' && matches!(it.peek(), Some((_, '\n'))) {
                it.next();
                next += 1;
            }
            start = next;
        }
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

fn book_verse_pattern() -> Option<&'static Regex> {
    static R: OnceLock<Option<Regex>> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?:([1-3]?\s?[A-Z][a-z]+)\s)?(\d+:\d+)").ok()).as_ref()
}

/// `BOOK_INDEX.get(book, 999)`: DOC's `BOOK_INDEX` is keyed by book *code* (`jhn`) while the block
/// parser looks up the capitalised *name* (`John`), so it never hits and every key starts with 999:
/// the in-block sort is by (chapter, verse) only. Reproduced, not corrected.
fn book_index(book: &str) -> usize {
    BOOKS.iter().position(|(c, _, _)| *c == book).unwrap_or(999)
}

fn sort_key(r: &str) -> (usize, i64, i64) {
    let parse = || -> Option<(usize, i64, i64)> {
        let (book, cv) = r.rsplit_once(' ')?;
        let (c, v) = cv.split_once(':')?;
        Some((book_index(book), c.trim().parse().ok()?, v.trim().parse().ok()?))
    };
    parse().unwrap_or((999, 0, 0))
}

/// `parse_bible_blocks`: ordered `(key, references)`; a repeated key keeps its first position and
/// takes the last value (dict assignment).
pub fn parse_bible_blocks(text: &str) -> Vec<(String, Vec<String>)> {
    let mut entries: Vec<(String, Vec<String>)> = Vec::new();
    let text = py_strip(text);
    for block in split_blocks(text) {
        let lines = py_splitlines(py_strip(block));
        let Some(first) = lines.first() else { continue };
        let Some((word_end, s_start, s_end)) = header_at(first) else { continue };
        let word = &first[..word_end];
        let strongs = first[s_start..s_end].replace(';', ",").replace(' ', "");
        let key = format!("{word} ({strongs})");
        let reference_text = lines[1..].join(" ").replace(',', "");
        let mut result: Vec<String> = Vec::new();
        let mut current: Option<String> = None;
        for caps in book_verse_pattern().into_iter().flat_map(|re| re.captures_iter(&reference_text)) {
            if let Some(b) = caps.get(1) {
                current = Some(b.as_str().to_string());
            }
            let r = &caps[2];
            result.push(match &current {
                Some(b) => format!("{b} {r}"),
                None => format!("UNKNOWN {r}"),
            });
        }
        result.sort_by_key(|r| sort_key(r));
        match entries.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = result,
            None => entries.push((key, result)),
        }
    }
    entries
}

/// The references of every line with two or more words, in block order (before de-duplication).
pub fn parse_lines(blocks: &[(String, Vec<String>)]) -> Result<Vec<BibleReference>, PyError> {
    let mut out = Vec::new();
    for (_, refs) in blocks {
        for value in refs {
            if value.split_whitespace().count() >= 2 {
                out.push(verse_list_parse_bible_reference(value)?);
            }
        }
    }
    Ok(out)
}

/// `stet_exhaustive_verse_list`: unique, sorted by (book index, chapter, verse text) as built or by
/// verse number when `numeric_verse_sort`, then localised.
pub fn exhaustive_verse_list(text: &str, lang: &str, books: &[(String, String)], compat: &Compat) -> Result<Vec<BibleReference>, PyError> {
    let blocks = parse_bible_blocks(text);
    let all = parse_lines(&blocks)?;
    // set() de-duplicates; the sort key decides the order, so first-appearance order is a safe stand-in
    let mut seen: HashMap<BibleReference, ()> = HashMap::new();
    let mut unique: Vec<BibleReference> = Vec::new();
    for r in all {
        if seen.insert(r.clone(), ()).is_none() {
            unique.push(r);
        }
    }
    let mut keyed: Vec<(usize, BibleReference)> = Vec::new();
    for r in unique {
        let idx = BOOKS.iter().position(|(c, _, _)| *c == r.book_code).ok_or(PyError("KeyError"))?;
        keyed.push((idx, r));
    }
    if compat.numeric_verse_sort {
        let num = |s: &str| -> (i64, String) {
            let lead: String = s.chars().take_while(char::is_ascii_digit).collect();
            (lead.parse().unwrap_or(i64::MAX), s.to_string())
        };
        keyed.sort_by(|a, b| (a.0, a.1.start_chapter, num(&a.1.start_chapter_verse_ref)).cmp(&(b.0, b.1.start_chapter, num(&b.1.start_chapter_verse_ref))));
    } else {
        keyed.sort_by(|a, b| (a.0, a.1.start_chapter, &a.1.start_chapter_verse_ref).cmp(&(b.0, b.1.start_chapter, &b.1.start_chapter_verse_ref)));
    }
    Ok(keyed
        .into_iter()
        .map(|(_, mut r)| {
            let localized = books.iter().rev().find(|(c, _)| *c == r.book_code).map(|(_, n)| n.clone()).unwrap_or_else(|| r.book_name.clone());
            r.book_name = maybe_correct_book_name(lang, &localized);
            r
        })
        .collect())
}
