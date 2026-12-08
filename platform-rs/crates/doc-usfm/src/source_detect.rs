//! DOC's own detectors of source defects: only the ones kitchen's lint does not report (`docs/L10N.md`, "Findings of the source text"), and only the ones a reader of
//! the document can see. They read the text as the parser was given it and change nothing. Conservative on purpose: a clean Bible must give no hit (the tests and the
//! measurement in `data/doc-rs-usfm-repair-off-lint/report.md`), so each rule asks for the whole shape of the defect, not for a resemblance.
//!
//! | code | what it finds |
//! |---|---|
//! | `verse-number-glued` | `\v 14Word`: the verse number is written together with the first word (a lone letter, `5a`, and ranges `5-6`, `5,6` are designators, not a glue) |
//! | `verse-number-bare` | numbers that continue the verse sequence but are typed without `\v` (`1 First 2 Second 3 Third`) or as `v 2`: a chain of three, or two in a chapter with no `\v` at all |
//! | `chapter-without-verse-markers` | a chapter with text in its paragraphs and no verse marker at all |
//! | `html-in-text` | an HTML tag from a fixed list (`<b>`, `</br>`, `<div ...>`) in the text |
//! | `merge-conflict-marker` | a line that is `<<<<<<<`, `=======` or `>>>>>>>` (git leftovers), alone or followed by a space and text |

use std::sync::LazyLock;

use fancy_regex::Regex;

use crate::source_findings::{Hit, Producer, SourceSeverity};
use crate::usfm::{Block, Run, UsfmModel};

fn rx(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap_or_else(|e| panic!("bad built-in pattern {pattern}: {e}"))
}

static CHAPTER: LazyLock<Regex> = LazyLock::new(|| rx(r"\\c\s+(\d+)"));
/// `\v 5`, `\v 5-6`, `\v 5a`, `\v 14Word` (glued), `\v3`: the number and what is written straight after it.
static VERSE: LazyLock<Regex> = LazyLock::new(|| rx(r"\\v\s*(\d+)([^\s\\]*)"));
/// A clean designator: 5, 5a, 5-6, 5,6 (with segment letters).
static DESIGNATOR: LazyLock<Regex> = LazyLock::new(|| rx(r"^(\d+)(?:[a-c])?(?:[-\u{2013}\u{2014},](\d+)(?:[a-c])?)?$"));
static HTML: LazyLock<Regex> = LazyLock::new(|| rx(r"(?i)</?(?:b|i|u|br|p|div|span|font|em|strong|center|h[1-6])\b[^>\n]{0,40}>"));

/// Chapter and verse at every `\c` and `\v` of the text, and the line starts: where a byte is.
struct Places {
    /// (byte, chapter, first verse, last verse) after each marker, in the order of the text
    at: Vec<(usize, u32, u32, u32)>,
    /// the `\c` markers: (byte of the marker, end of the marker, chapter number)
    chapters: Vec<(usize, usize, u32)>,
    line_starts: Vec<usize>,
}

fn number(s: &str) -> u32 {
    s.parse().unwrap_or(0)
}

/// The last verse of a designator tail: `-6` of `5-6` (a range), else the verse itself.
fn range_end(first: u32, tail: &str) -> u32 {
    let t = tail.trim_start_matches(['-', '\u{2013}', '\u{2014}']);
    if t.len() == tail.len() {
        return first;
    }
    let digits: String = t.chars().take_while(char::is_ascii_digit).collect();
    let end = number(&digits);
    if end >= first {
        end
    } else {
        first
    }
}

impl Places {
    fn new(source: &str) -> Places {
        enum Ev {
            Chapter(u32),
            Verse(u32, u32),
        }
        let mut events: Vec<(usize, Ev)> = Vec::new();
        let mut chapters = Vec::new();
        for caps in CHAPTER.captures_iter(source).filter_map(Result::ok) {
            if let (Some(whole), Some(n)) = (caps.get(0), caps.get(1)) {
                events.push((whole.start(), Ev::Chapter(number(n.as_str()))));
                chapters.push((whole.start(), whole.end(), number(n.as_str())));
            }
        }
        for caps in VERSE.captures_iter(source).filter_map(Result::ok) {
            if let (Some(whole), Some(n), Some(tail)) = (caps.get(0), caps.get(1), caps.get(2)) {
                let first = number(n.as_str());
                events.push((whole.start(), Ev::Verse(first, range_end(first, tail.as_str()))));
            }
        }
        events.sort_by_key(|e| e.0);
        let mut at = Vec::with_capacity(events.len());
        let mut chapter = 0;
        for (byte, ev) in events {
            match ev {
                Ev::Chapter(n) => {
                    chapter = n;
                    at.push((byte, chapter, 0, 0));
                }
                Ev::Verse(f, l) => at.push((byte, chapter, f, l)),
            }
        }
        let mut line_starts = vec![0];
        line_starts.extend(source.match_indices('\n').map(|(i, _)| i + 1));
        Places { at, chapters, line_starts }
    }

    /// Chapter and verse in force at a byte (`(0, 0, 0)` before the first marker).
    fn at(&self, byte: usize) -> (u32, u32, u32) {
        let i = self.at.partition_point(|e| e.0 <= byte);
        if i == 0 {
            (0, 0, 0)
        } else {
            let e = self.at[i - 1];
            (e.1, e.2, e.3)
        }
    }

    fn line(&self, byte: usize) -> u32 {
        u32::try_from(self.line_starts.partition_point(|s| *s <= byte)).unwrap_or(u32::MAX)
    }

    fn hit(&self, code: &str, byte: usize, message: String) -> Hit {
        let (chapter, first, last) = self.at(byte);
        self.hit_at(code, byte, chapter, first, last, message)
    }

    fn hit_at(&self, code: &str, byte: usize, chapter: u32, first: u32, last: u32, message: String) -> Hit {
        Hit {
            code: code.to_string(),
            producer: Producer::Doc,
            source_severity: SourceSeverity::Warning,
            chapter,
            first,
            last,
            line: self.line(byte),
            byte: u32::try_from(byte).unwrap_or(u32::MAX),
            message,
        }
    }
}

fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// All hits of DOC's detectors, in no particular order (the caller sorts by position).
pub(crate) fn detect(source: &str, model: &UsfmModel) -> Vec<Hit> {
    let places = Places::new(source);
    let mut out = Vec::new();
    html_in_text(source, &places, &mut out);
    merge_conflict_markers(source, &places, &mut out);
    glued_verse_numbers(source, &places, &mut out);
    chapters_without_verse_markers(model, &places, &mut out);
    bare_verse_numbers(source, &places, &mut out);
    out
}

fn html_in_text(source: &str, places: &Places, out: &mut Vec<Hit>) {
    for m in HTML.find_iter(source).filter_map(Result::ok) {
        out.push(places.hit("html-in-text", m.start(), format!("HTML tag {} is in the text", cut(m.as_str(), 40))));
    }
}

/// A line that is exactly a git conflict marker: seven `<`, `=` or `>`, then the end of the line or a blank and a label.
fn conflict_marker(line: &str) -> Option<char> {
    let t = line.trim_end();
    ['<', '=', '>'].into_iter().find(|c| {
        let seven: String = std::iter::repeat_n(*c, 7).collect();
        t.strip_prefix(seven.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\t']))
    })
}

fn merge_conflict_markers(source: &str, places: &Places, out: &mut Vec<Hit>) {
    let mut at = 0;
    for line in source.split_inclusive('\n') {
        if let Some(c) = conflict_marker(line) {
            let seven: String = std::iter::repeat_n(c, 7).collect();
            out.push(places.hit("merge-conflict-marker", at, format!("this line is a merge-conflict marker ({seven})")));
        }
        at += line.len();
    }
}

/// `\v 14Word`: the tail of the designator starts with a letter and is more than one character, and is not a clean designator.
fn glued_verse_numbers(source: &str, places: &Places, out: &mut Vec<Hit>) {
    for caps in VERSE.captures_iter(source).filter_map(Result::ok) {
        let (Some(whole), Some(n), Some(tail)) = (caps.get(0), caps.get(1), caps.get(2)) else { continue };
        let tail_text: String = tail.as_str().chars().filter(|c| !matches!(c, '\u{200f}' | '\u{200e}' | '\u{61c}')).collect();
        let Some(first) = tail_text.chars().next() else { continue };
        if !first.is_alphabetic() || tail_text.chars().count() < 2 {
            continue;
        }
        if DESIGNATOR.is_match(&format!("{}{}", n.as_str(), tail_text)).unwrap_or(false) {
            continue;
        }
        let first_verse = number(n.as_str());
        let (chapter, _, _) = places.at(whole.start());
        out.push(places.hit_at(
            "verse-number-glued",
            whole.start(),
            chapter,
            first_verse,
            first_verse,
            format!("verse number {first_verse} is written together with the first word of the verse (\\v {first_verse}{})", cut(&tail_text, 20)),
        ));
    }
}

/// Text in the paragraphs of a chapter whose verses the parser did not find: no verse marker at all. Headings, notes and the chapter label are not text here.
fn chapters_without_verse_markers(model: &UsfmModel, places: &Places, out: &mut Vec<Hit>) {
    let mut used: Vec<usize> = Vec::new();
    for ch in &model.chapters {
        // the `\c` marker of this chapter: the first one with its number not used by an earlier chapter of the model
        let marker = places.chapters.iter().enumerate().find(|(i, c)| c.2 == ch.number && !used.contains(i));
        if let Some((i, _)) = marker {
            used.push(i);
        }
        if ch.number == 0 || !ch.verses.is_empty() {
            continue;
        }
        let letters: usize = ch
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Para { marker, runs } if marker.is_empty() || crate::usfm::starts_line(marker) => Some(runs),
                _ => None,
            })
            .flatten()
            .filter_map(|r| match r {
                Run::Text(t) => Some(t.chars().filter(|c| c.is_alphanumeric()).count()),
                _ => None,
            })
            .sum();
        if letters < 5 {
            continue;
        }
        let byte = marker.map_or(0, |(_, c)| c.0);
        out.push(places.hit_at("chapter-without-verse-markers", byte, ch.number, 0, 0, format!("chapter {} has text but no verse markers", ch.number)));
    }
}

/// A footnote or cross reference holds numbers that are not verse numbers: `\f ... \f*`, `\fe ... \fe*`, `\x ... \x*` blanked with spaces, positions kept. A note
/// that is never closed is not blanked.
fn blank_notes(raw: &str) -> String {
    let mut out = raw.to_string();
    let bytes = raw.as_bytes();
    let mut i = 0;
    while let Some(off) = raw[i..].find('\\') {
        let start = i + off;
        let name_len = bytes[start + 1..].iter().take_while(|b| b.is_ascii_alphanumeric()).count();
        let name = &raw[start + 1..start + 1 + name_len];
        i = start + 1;
        if matches!(name, "f" | "fe" | "x") {
            let closer = format!("\\{name}*");
            if let Some(c) = raw[start + 1 + name_len..].find(&closer) {
                let end = start + 1 + name_len + c + closer.len();
                out.replace_range(start..end, &" ".repeat(end - start));
                i = end;
            }
        }
    }
    out
}

/// A marker that opens a heading or label line: the numbers in it are not verses.
fn header_line(line_before: &str) -> bool {
    let t = line_before.trim_start();
    let Some(rest) = t.strip_prefix('\\') else { return false };
    let letters: &str = &rest[..rest.bytes().take_while(u8::is_ascii_lowercase).count()];
    matches!(
        letters,
        "cl" | "cp" | "ca" | "cd" | "s" | "ms" | "mt" | "mte" | "h" | "toc" | "id" | "rem" | "r" | "sr" | "mr" | "d" | "sp" | "b" | "ide" | "imt" | "is" | "ip" | "iot" | "io" | "ili" | "restore" | "sts" | "cls"
    )
}

/// A character that, written straight before a number, makes it part of something else (a reference `3:16`, a decimal, a marker, a word, a path).
fn glues_number(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '\\' | '.' | ',' | ':' | '/' | '-')
}

/// Does what comes before a number end a verse (or is it a line start or a marker, where a verse begins)? Text with no sentence punctuation at all is not reported (a verse
/// number typed inside a sentence cannot be told from a count).
fn starts_a_sentence(before: &str) -> bool {
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    if before[line_start..].trim().is_empty() {
        return true;
    }
    let trimmed = before.trim_end();
    if trimmed.rsplit(char::is_whitespace).next().is_some_and(|w| w.starts_with('\\')) {
        return true;
    }
    trimmed.chars().next_back().is_none_or(|c| !c.is_alphanumeric() && !matches!(c, ',' | '-' | '\u{2013}' | '\u{2014}' | '(' | '[' | '/' | '"' | '\'' | '\u{201c}' | '\u{2018}' | '\u{ab}'))
}

/// The bare numbers of a chapter's text: (start of the token, number, written with a `v`). A token is one to three digits, not preceded by a character that glues a
/// number to something else, followed by white space and then more text; `v 2` and `v2` count with their `v`. A number right after `\v` or `\c` is that marker's.
fn bare_tokens(body: &str) -> Vec<(usize, u32, bool)> {
    let bytes = body.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        let end = i;
        if end - start > 3 {
            continue;
        }
        // what follows: white space, then something that is not white space
        let after = &body[end..];
        let trimmed = after.trim_start();
        if trimmed.len() == after.len() || trimmed.is_empty() {
            continue;
        }
        // the optional `v` (and one white space character) in front of the digits
        let before = &body[..start];
        let mut token_start = start;
        let mut with_v = false;
        let mut back = before.char_indices().rev();
        if let Some((j, c)) = back.next() {
            let v_at = if c.is_whitespace() {
                back.next().filter(|(_, v)| *v == 'v').map(|(k, _)| k)
            } else if c == 'v' {
                Some(j)
            } else {
                None
            };
            if let Some(v_at) = v_at {
                if !body[..v_at].chars().next_back().is_some_and(glues_number) {
                    token_start = v_at;
                    with_v = true;
                }
            }
        }
        if !with_v && before.chars().next_back().is_some_and(glues_number) {
            continue;
        }
        // a verse number follows the end of the previous verse: the number is first on its line, comes after a marker, or follows a sentence's end; "3 men and 4 more" is text
        if !starts_a_sentence(&body[..token_start]) {
            continue;
        }
        // the number of a `\v` or `\c` marker is the marker's own
        let mut from = token_start.saturating_sub(6);
        while !body.is_char_boundary(from) {
            from += 1;
        }
        let pre = body[from..token_start].trim_end_matches(|c: char| c.is_whitespace());
        if pre.ends_with("\\v") || pre.ends_with("\\c") {
            continue;
        }
        out.push((token_start, number(&body[start..end]), with_v));
    }
    out
}

/// Numbers that continue the verse sequence without `\v`: walk the chapter's text; `expected` is the last verse seen (a `\v` or an accepted bare number) plus one; a bare
/// number is accepted when it is the expected one. Reported when three or more are accepted, or two in a chapter with no `\v` at all (a lone pair in a chapter full
/// of `\v` is a reference or a list). Numbers in notes and in heading lines are never read.
fn bare_verse_numbers(source: &str, places: &Places, out: &mut Vec<Hit>) {
    let starts = &places.chapters;
    for (i, (_, body_start, chapter)) in starts.iter().enumerate() {
        let body_end = starts.get(i + 1).map_or(source.len(), |c| c.0);
        let Some(raw) = source.get(*body_start..body_end) else { continue };
        let body = if raw.contains("\\f") || raw.contains("\\x") { blank_notes(raw) } else { raw.to_string() };
        // (position, is a \v marker, written with a `v`, number)
        let mut events: Vec<(usize, bool, bool, u32)> = Vec::new();
        for caps in VERSE.captures_iter(&body).filter_map(Result::ok) {
            if let (Some(w), Some(n), Some(tail)) = (caps.get(0), caps.get(1), caps.get(2)) {
                let first = number(n.as_str());
                events.push((w.start(), true, false, range_end(first, tail.as_str())));
            }
        }
        for (pos, n, with_v) in bare_tokens(&body) {
            let line_start = body[..pos].rfind('\n').map_or(0, |j| j + 1);
            if !header_line(&body[line_start..pos]) {
                events.push((pos, false, with_v, n));
            }
        }
        events.sort_by_key(|e| e.0);
        let have_v = events.iter().any(|e| e.1);
        let mut last = 0;
        let mut accepted: Vec<(usize, bool, u32)> = Vec::new();
        for (pos, is_v, with_v, n) in events {
            if is_v {
                last = n;
            } else if n == last + 1 {
                accepted.push((pos, with_v, n));
                last = n;
            }
        }
        if accepted.len() >= 3 || (accepted.len() >= 2 && !have_v) {
            for (pos, with_v, n) in accepted {
                let message = if with_v { format!("verse number {n} is written as \"v {n}\", without the backslash") } else { format!("verse number {n} is written without \\v") };
                out.push(places.hit_at("verse-number-bare", body_start + pos, *chapter, n, n, message));
            }
        }
    }
}
