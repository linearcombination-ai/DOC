//! The reference grammar of STET's source file, as built (`stet/domain/parser.py:23-85`, `stet/utils/util.py`): a line of the third column, or the reference of a
//! marked-up block of the fourth, parsed into a book name, a chapter and a list of verse parts; the tail that is kept for the localized reference.
//!
//! The grammar is Python's, quirks included (the 204 cases of the core experiment's oracle are the test): `^(.*) (\d+):([0-9,\- ]+)\s?(\(.*\))?$`, verse parts split
//! at `,`, each an integer or a `a-b` range (the range's text after the first two numbers is ignored), anything else dropped with a log line. The core reports what
//! Python only logs: an unparsable reference, a dropped verse part and a book name that is in neither language's list are [`Finding`]s.

use std::sync::OnceLock;

use regex::Regex;

use crate::compat::Compat;
use crate::model::{Finding, PassageRefDto, Severity};
use crate::pytext::{py_int, py_strip};

/// DOC has no cap on a range (`1-99999999` would build a list of 99,999,999 strings); a hostile source could ask for it, so the expansion stops here and says so.
pub const MAX_RANGE_EXPANSION: i128 = 10_000;

struct Regexes {
    reference: Regex,
    range: Regex,
    tail: Regex,
    tail_any: Regex,
    star_marker: Regex,
}

#[allow(clippy::expect_used)] // literal patterns, compiled once; they cannot fail
fn regexes() -> &'static Regexes {
    static R: OnceLock<Regexes> = OnceLock::new();
    R.get_or_init(|| Regexes {
        // _REF_PATTERN = ^(.*) (\d+):([0-9,\- ]+)\s?(\(.*\))?$
        reference: Regex::new(r"^(.*) (\d+):([0-9,\- ]+)\s?(\(.*\))?$").expect("static pattern"),
        // re.match(r"(\d+)-(\d+)", part)
        range: Regex::new(r"^(\d+)-(\d+)").expect("static pattern"),
        // re.search(r"\d+:\d+(\s*\(\*\*?\))?$", text)
        tail: Regex::new(r"\d+:\d+(\s*\(\*\*?\))?$").expect("static pattern"),
        // the passage of a reference with the note marker already taken off: one verse, a range or a list; group 1 is the tail (the white space after it is not part of it).
        // A tail with any other comment (`(cf. 4:2)`) does not end in a passage: the source's book name is kept.
        tail_any: Regex::new(r"(\d+:\d+(?:-\d+)?(?:,\s*\d+(?:-\d+)?)*)\s*$").expect("static pattern"),
        // the note marker (captain, 2026-12-10): exactly one to three asterisks in parentheses at the end, optionally preceded by spaces
        star_marker: Regex::new(r"\s*\(\*{1,3}\)\s*$").expect("static pattern"),
    })
}

/// `stet.utils.util.extract_chapter_and_beyond`. With `localize_any_tail` the note marker is taken off first (see [`split_star_marker`]) and the tail is that of the passage that
/// is left (one verse, a range or a list: what the reference parser reads), with the marker put back as written: `3:16-17 (***)`. Any other tail is not recognised, as built.
pub fn extract_chapter_and_beyond(text: &str, compat: &Compat) -> Option<String> {
    let r = regexes();
    if compat.localize_any_tail {
        let (passage, marker) = split_star_marker(text);
        let tail = r.tail_any.captures(passage).and_then(|c| c.get(1))?;
        let end = marker.map_or(tail.end(), |_| text.trim_end().len());
        return Some(text[tail.start()..end].to_string());
    }
    r.tail.find(text).map(|m| m.as_str().to_string())
}

/// The passage of a source reference without its note marker, and the marker: `John 3:16-17 (***)` is `("John 3:16-17", Some("(***)"))`. The marker is exactly one to three
/// asterisks in parentheses at the end, optionally preceded by spaces (the captain, 2026-12-10: it is the nomenclature of a class of comment on the reference, not a part of
/// it); anything else at the end stays with the passage. The passage has no white space at its end.
pub fn split_star_marker(reference: &str) -> (&str, Option<&str>) {
    match regexes().star_marker.find(reference) {
        Some(m) => (&reference[..m.start()], Some(reference[m.start()..].trim())),
        None => (reference.trim_end(), None),
    }
}

/// What two references have in common when they are the same passage: the source reference without its note marker (`X` and `X (*)` are one passage).
pub fn passage_identity(source_reference: &str) -> &str {
    split_star_marker(source_reference).0
}

/// The verse parts of a verse list (`1,3-5`) as DOC expands them: an integer part is kept as written, a range part becomes its numbers, anything else is dropped.
/// Dropped parts come back as findings (`verse_part_dropped`).
pub fn expand_verses(verses: &str, compat: &Compat, reference: &str, findings: &mut Vec<Finding>) -> Vec<String> {
    let r = regexes();
    let mut out = Vec::new();
    for part in verses.split(',') {
        let part_ = if compat.lenient_verse_grammar { py_strip(part) } else { part };
        if let Some(n) = py_int(part_) {
            out.push(if compat.lenient_verse_grammar { n.to_string() } else { part_.to_string() });
            continue;
        }
        if let Some(c) = r.range.captures(part_) {
            if let (Some(a), Some(b)) = (py_int(&c[1]), py_int(&c[2])) {
                if b - a + 1 > MAX_RANGE_EXPANSION {
                    findings.push(Finding::new("verse_part_dropped", Severity::Warning, format!("the range `{part_}` is larger than {MAX_RANGE_EXPANSION} verses and was not expanded")).at(reference));
                    continue;
                }
                if b < a {
                    findings.push(Finding::new("verse_part_dropped", Severity::Warning, format!("the range `{part_}` runs backwards and has no verses; DOC yields none for it")).at(reference));
                    continue;
                }
                let mut n = a;
                while n <= b {
                    out.push(n.to_string());
                    n += 1;
                }
                continue;
            }
        }
        findings.push(Finding::new("verse_part_dropped", Severity::Warning, format!("Couldn't parse verse ref `{part_}`; DOC logs this and leaves the part out")).at(reference));
    }
    out
}

/// What the reference parser needs from the languages: DOC's `lang0_book_codes_and_names`, `lang1_book_codes_and_names` and `BOOK_NAMES`.
pub struct RefContext<'a> {
    pub lang0_code: &'a str,
    pub lang1_code: &'a str,
    pub lang0_books: &'a [(String, String)],
    pub lang1_books: &'a [(String, String)],
    /// `(code, English name)` in canonical order: DOC's `BOOK_NAMES`.
    pub english: &'a [(String, String)],
}

/// The result of parsing one reference.
pub struct ParsedRef {
    pub dto: PassageRefDto,
    /// `(code, name)` appended to DOC's `lang0_book_codes_and_names__` accumulator, if the book name was found.
    pub resolved: Option<(String, String)>,
}

/// `_parse_ref_to_dto`. `None` is DOC's `None` (the pattern did not match; DOC logs a warning, the core a finding). `location` says where the reference is in the
/// source file.
pub fn parse_ref(reference: &str, ctx: &RefContext, bolding: Option<&str>, compat: &Compat, location: &str, findings: &mut Vec<Finding>) -> Option<ParsedRef> {
    let r = regexes();
    let Some(caps) = r.reference.captures(reference) else {
        findings.push(Finding::new("reference_unparsed", Severity::Warning, format!("Couldn't parse the reference `{reference}`; DOC logs this and leaves it out")).at(location).for_lang(ctx.lang0_code));
        return None;
    };
    let book_name = caps[1].replace('\n', "");
    let Some(chapter_num) = py_int(&caps[2]).and_then(|n| i64::try_from(n).ok()) else {
        findings.push(Finding::new("reference_unparsed", Severity::Warning, format!("the chapter of `{reference}` is not a number DOC can hold; it is left out")).at(location).for_lang(ctx.lang0_code));
        return None;
    };
    let verses = caps[3].to_string();
    let comment = caps.get(4).map(|m| m.as_str()).unwrap_or("");
    let found = ctx.lang0_books.iter().find(|(_, n)| *n == book_name).or_else(|| ctx.english.iter().find(|(_, n)| *n == book_name)).cloned();
    let source_reference = if comment.is_empty() { format!("{book_name} {chapter_num}:{verses}") } else { format!("{book_name} {chapter_num}:{verses}{comment}") };
    let code = found.as_ref().map(|(c, _)| c.clone()).unwrap_or_default();
    if found.is_none() {
        findings.push(
            Finding::new("book_name_unresolved", Severity::Warning, format!("`{book_name}` is neither a book name of {} nor an English one; the reference has no text in either language", ctx.lang0_code))
                .at(location)
                .for_lang(ctx.lang0_code),
        );
    }
    let lang1_name = ctx.lang1_books.iter().find(|(c, _)| *c == code).map(|(_, n)| n.clone()).unwrap_or_default();
    if found.is_some() && lang1_name.is_empty() {
        findings.push(Finding::new("target_book_name_missing", Severity::Warning, format!("{} has no name for book `{code}`; the target reference of `{source_reference}` has no book name", ctx.lang1_code)).at(location).for_lang(ctx.lang1_code));
    }
    let target_reference = format!("{lang1_name} {chapter_num}:{verses}");
    let verse_refs = expand_verses(&verses, compat, &source_reference, findings);
    Some(ParsedRef {
        dto: PassageRefDto {
            lang0_code: ctx.lang0_code.to_string(),
            lang1_code: ctx.lang1_code.to_string(),
            book_code: code,
            book_name,
            chapter_num,
            source_reference,
            target_reference,
            verse_refs,
            source_text_with_bolding: bolding.map(str::to_string),
        },
        resolved: found,
    })
}
