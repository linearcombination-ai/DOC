//! Reference grammars, as built: the Reviewer's Guide reference parser
//! (`passages/reviewers_guide/parser.py:29-186`) and the verse-list reference parser
//! (`passages/domain/document_generator.py:604-627`). Python exceptions are returned as [`PyError`]
//! with the exception class name, because "raises `UnboundLocalError`" is part of the behaviour.

use crate::pytext::{is_py_digit, py_int, py_split_whitespace};

use crate::model::BibleReference;

/// A Python exception class name (the message is not part of the contract).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PyError(pub &'static str);

/// `book_names` as a list of English names, canonical order.
pub fn english_names() -> Vec<&'static str> {
    doc_model::tables::english_names_read().into_iter().map(|(_, n)| n).collect()
}

fn get_book_code(name: &str) -> Result<String, PyError> {
    doc_model::tables::english_names_read().into_iter().find(|(_, n)| *n == name).map(|(c, _)| c.to_string()).ok_or(PyError("StopIteration"))
}

/// Python `word[0].isdigit()`.
pub fn first_is_digit(s: &str) -> bool {
    s.chars().next().is_some_and(is_py_digit)
}

fn py_int_i64(s: &str) -> Result<i64, PyError> {
    py_int(s).and_then(|v| i64::try_from(v).ok()).ok_or(PyError("ValueError"))
}

fn ordinal(cvc: &[&str], code: String, name: &str) -> Result<BibleReference, PyError> {
    let verse = cvc.get(1).ok_or(PyError("IndexError"))?;
    Ok(BibleReference {
        lang_code: None,
        book_code: code,
        book_name: name.to_string(),
        start_chapter: py_int_i64(cvc[0])?,
        start_chapter_verse_ref: (*verse).to_string(),
        end_chapter: None,
        end_chapter_verse_ref: None,
    })
}

fn spanning(cvc: &[&str], code: String, name: &str) -> Result<BibleReference, PyError> {
    let second = cvc.get(1).ok_or(PyError("IndexError"))?;
    let vcc: Vec<&str> = second.split('-').collect();
    let long = cvc.len() >= 3;
    let start_verse = if long { vcc[0] } else { second };
    let end_chapter = if long { Some(*vcc.get(1).ok_or(PyError("IndexError"))?) } else { None };
    let end_verse = if long { Some(cvc[2].to_string()) } else { None };
    Ok(BibleReference {
        lang_code: None,
        book_code: code,
        book_name: name.to_string(),
        start_chapter: py_int_i64(cvc[0])?,
        start_chapter_verse_ref: start_verse.to_string(),
        end_chapter: match end_chapter {
            Some(e) if !e.is_empty() => Some(py_int_i64(e)?),
            _ => None,
        },
        end_chapter_verse_ref: end_verse,
    })
}

fn colon_split(s: &str) -> Vec<&str> {
    s.split(':').collect()
}

fn span_or_ordinal(cvc: &[&str], code: String, name: &str) -> Result<BibleReference, PyError> {
    if cvc.len() == 3 && cvc[1].contains('-') {
        spanning(cvc, code, name)
    } else {
        ordinal(cvc, code, name)
    }
}

/// `passages.reviewers_guide.parser.parse_bible_reference`
pub fn rg_parse_bible_reference(raw: &str) -> Result<BibleReference, PyError> {
    let names = english_names();
    let is_book = |n: &str| names.contains(&n);
    let c = py_split_whitespace(raw);
    if c.len() == 3 && is_book(&format!("{} {}", c[0], c[1])) && c[2].contains(':') && first_is_digit(c[2]) {
        let name = format!("{} {}", c[0], c[1]);
        let code = get_book_code(&name)?;
        return span_or_ordinal(&colon_split(c[2]), code, &name);
    }
    if c.len() == 2 && is_book(c[0]) && c[1].contains(':') && first_is_digit(c[1]) {
        let code = get_book_code(c[0])?;
        return span_or_ordinal(&colon_split(c[1]), code, c[0]);
    }
    if c.len() >= 3 {
        if first_is_digit(c[2]) {
            let name = format!("{} {}", c[0], c[1]);
            let code = get_book_code(&name)?;
            return spanning(&colon_split(c[2]), code, &name);
        } else if first_is_digit(c[1]) && !c[2].ends_with("continued") {
            let code = get_book_code(c[0])?;
            return span_or_ordinal(&colon_split(c[1]), code, c[0]);
        } else if !c[2].ends_with("continued") {
            // DOC: `and f"... == {exceptional_book_name}"` is a non-empty f-string: always true.
            let code = get_book_code(&format!("{} {} Solomon", c[0], c[1]))?;
            let fourth = c.get(3).ok_or(PyError("IndexError"))?;
            return span_or_ordinal(&colon_split(fourth), code, "Song of Songs");
        }
    }
    Err(PyError("UnboundLocalError"))
}

/// `passages.domain.document_generator.parse_bible_reference` (the verse-list parser).
pub fn verse_list_parse_bible_reference(raw: &str) -> Result<BibleReference, PyError> {
    let c = py_split_whitespace(raw);
    if c.is_empty() {
        return Err(PyError("IndexError"));
    }
    let name = if c.len() > 2 { c[..c.len() - 1].join(" ") } else { c[0].to_string() };
    let last = c[c.len() - 1];
    let parts: Vec<&str> = last.split(':').collect();
    let chapter = py_int_i64(parts[0])?;
    let verse = parts.get(1).ok_or(PyError("IndexError"))?.to_string();
    let code = get_book_code(&name)?;
    Ok(BibleReference { lang_code: None, book_code: code, book_name: name, start_chapter: chapter, start_chapter_verse_ref: verse, end_chapter: None, end_chapter_verse_ref: None })
}
