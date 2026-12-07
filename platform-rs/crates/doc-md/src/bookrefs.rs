//! Book names inside the text of notes and questions: `Rom 12:18`, `(Jude 1:8)`, `1 John 3:4`.
//!
//! DOC's `localize_non_usfm_book_names` replaces every whole-word, case-insensitive occurrence of the
//! English name of the note's own book, anywhere in the html (hrefs included, the person "Mark" and the
//! word "job" included). This is the narrower rule Rust follows: a book name or abbreviation that is
//! the start of a *reference*, a name followed by `chapter:verse`, in the *visible text* of the html
//! (never inside a tag, so link targets, anchors and attributes are untouched), for any book of the
//! Bible the language has a name for (not only the note's own book: `Rom 12:18` in a note on Jude).
//! Only the name changes: the numbers, the colon, the punctuation after the reference stay as written.
//!
//! No name for the language and book, or English: the text is returned as it came in.

use std::collections::BTreeMap;

use doc_model::tables::BOOKS;

/// English abbreviations (lower case, no final full stop) of the books, besides the full English name and the
/// three letter USFM code, which are always known. An abbreviation that is also an ordinary word or another
/// book is left out on purpose (`Jon`: Jonah or John).
const ABBREVIATIONS: &[(&str, &str)] = &[
    ("gen", "gen"), ("exod", "exo"), ("ex", "exo"), ("lev", "lev"), ("num", "num"), ("deut", "deu"), ("dt", "deu"),
    ("josh", "jos"), ("judg", "jdg"), ("jdg", "jdg"), ("1 sam", "1sa"), ("2 sam", "2sa"), ("1 kgs", "1ki"), ("2 kgs", "2ki"),
    ("1 kin", "1ki"), ("2 kin", "2ki"), ("1 chr", "1ch"), ("2 chr", "2ch"), ("neh", "neh"), ("esth", "est"),
    ("ps", "psa"), ("psalm", "psa"), ("pss", "psa"), ("prov", "pro"), ("eccl", "ecc"), ("eccles", "ecc"), ("song", "sng"),
    ("song of songs", "sng"), ("sos", "sng"), ("isa", "isa"), ("jer", "jer"), ("lam", "lam"), ("ezek", "ezk"), ("eze", "ezk"),
    ("dan", "dan"), ("hos", "hos"), ("obad", "oba"), ("mic", "mic"), ("nah", "nam"), ("hab", "hab"), ("zeph", "zep"),
    ("hag", "hag"), ("zech", "zec"), ("mal", "mal"), ("matt", "mat"), ("mk", "mrk"), ("lk", "luk"), ("jn", "jhn"),
    ("jhn", "jhn"), ("rom", "rom"), ("1 cor", "1co"), ("2 cor", "2co"), ("gal", "gal"), ("eph", "eph"), ("phil", "php"),
    ("col", "col"), ("1 thess", "1th"), ("2 thess", "2th"), ("1 thes", "1th"), ("2 thes", "2th"), ("1 tim", "1ti"),
    ("2 tim", "2ti"), ("tit", "tit"), ("philem", "phm"), ("heb", "heb"), ("jas", "jas"), ("1 pet", "1pe"), ("2 pet", "2pe"),
    ("1 jn", "1jn"), ("2 jn", "2jn"), ("3 jn", "3jn"), ("rev", "rev"),
];

const NBSP: char = '\u{00A0}';

/// One thing a reference can start with: lower-cased letters of the name, the book it is, and whether it is the full
/// English name (a final full stop is then not part of it).
struct Alias {
    chars: Vec<char>,
    code: &'static str,
    full: bool,
}

fn aliases() -> Vec<Alias> {
    let mut out: Vec<Alias> = Vec::new();
    let mut push = |text: &str, code: &'static str, full: bool| {
        if !out.iter().any(|a| a.code == code && a.chars.iter().copied().eq(text.chars())) {
            out.push(Alias { chars: text.chars().collect(), code, full });
        }
    };
    for (code, name, _) in BOOKS {
        push(&name.to_lowercase(), code, true);
        push(code, code, false);
    }
    for (abbr, code) in ABBREVIATIONS {
        if let Some((c, _, _)) = BOOKS.iter().find(|(c, _, _)| c == code) {
            push(abbr, c, false);
        }
    }
    // Longest first: `1 john` before `john`, `song of songs` before `song`.
    out.sort_by_key(|a| std::cmp::Reverse(a.chars.len()));
    out
}

fn is_digit(c: char) -> bool {
    c.is_ascii_digit() || ('\u{0660}'..='\u{0669}').contains(&c) || ('\u{06F0}'..='\u{06F9}').contains(&c)
}

fn is_space(c: char) -> bool {
    c == ' ' || c == NBSP || c == '\u{202F}' || c == '\t'
}

fn is_colon(c: char) -> bool {
    c == ':' || c == '\u{FF1A}' || c == '\u{0589}' || c == '\u{A789}'
}

/// The name at `chars[at..]`: case-insensitive, a space in the alias matches one or more spaces (and may be absent
/// right after a leading number: `1John`). Returns the end of the name.
fn match_alias(chars: &[char], at: usize, alias: &Alias) -> Option<usize> {
    let mut i = at;
    for (k, &want) in alias.chars.iter().enumerate() {
        if want == ' ' {
            let start = i;
            while i < chars.len() && is_space(chars[i]) {
                i += 1;
            }
            if i == start && k != 1 {
                return None;
            }
            continue;
        }
        let got = *chars.get(i)?;
        if !got.to_lowercase().eq(std::iter::once(want)) {
            return None;
        }
        i += 1;
    }
    Some(i)
}

/// After a name: an optional full stop (abbreviations), then `chapter:verse` (digits of any of the three scripts, spaces
/// allowed around the colon). Returns the end of the name's own text (past the full stop when it belongs to an abbreviation).
fn reference_follows(chars: &[char], name_end: usize, full: bool) -> Option<usize> {
    if chars.get(name_end).is_some_and(|c| c.is_alphanumeric()) {
        return None;
    }
    let mut i = name_end;
    let mut end_of_name = name_end;
    if chars.get(i) == Some(&'.') {
        i += 1;
        if !full {
            end_of_name = i;
        }
    }
    while chars.get(i).is_some_and(|c| is_space(*c)) {
        i += 1;
    }
    let digits = |mut j: usize| {
        let s = j;
        while chars.get(j).is_some_and(|c| is_digit(*c)) {
            j += 1;
        }
        (j > s).then_some(j)
    };
    let mut j = digits(i)?;
    while chars.get(j).is_some_and(|c| is_space(*c)) {
        j += 1;
    }
    if !chars.get(j).is_some_and(|c| is_colon(*c)) {
        return None;
    }
    j += 1;
    while chars.get(j).is_some_and(|c| is_space(*c)) {
        j += 1;
    }
    digits(j)?;
    Some(end_of_name)
}

fn escape(name: &str) -> String {
    name.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The visible text of one run (no tags in it) with the book names of its references replaced.
fn rewrite_text(text: &str, aliases: &[Alias], names: &BTreeMap<String, String>) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 16);
    let mut i = 0;
    while i < chars.len() {
        let boundary = i == 0 || !(chars[i - 1].is_alphanumeric() || chars[i - 1] == '_');
        // the longest name that starts a reference decides, whether or not the language has a name for that book: `2 John 1:3`
        // with no name for 2 John stays as it is and is not read again as `John 1:3`
        let found = boundary
            .then(|| {
                aliases.iter().find_map(|a| {
                    let end = match_alias(&chars, i, a)?;
                    let after = reference_follows(&chars, end, a.full)?;
                    Some((after, a.code))
                })
            })
            .flatten();
        match found {
            Some((after, code)) => {
                match names.get(code).filter(|n| !n.trim().is_empty()) {
                    Some(name) => out.push_str(&escape(name)),
                    None => out.extend(chars[i..after].iter()),
                }
                i = after;
            }
            None => {
                out.push(chars[i]);
                i += 1;
            }
        }
    }
    out
}

/// `html` with the English book names of its references replaced by `names` (lower-case book code to name, the name
/// already fenced for a right-to-left language). Tags are copied as they are, so no `href`, `id` or other attribute can
/// change; only the text between tags is read. Without a name (an empty map) the input is returned unchanged.
pub fn localize_book_refs(html: &str, names: &BTreeMap<String, String>) -> String {
    if names.is_empty() {
        return html.to_string();
    }
    static ALIASES: std::sync::OnceLock<Vec<Alias>> = std::sync::OnceLock::new();
    let aliases = ALIASES.get_or_init(aliases);
    let mut out = String::with_capacity(html.len() + 32);
    let mut rest = html;
    while !rest.is_empty() {
        match rest.find('<') {
            None => {
                out.push_str(&rewrite_text(rest, aliases, names));
                break;
            }
            Some(p) => {
                out.push_str(&rewrite_text(&rest[..p], aliases, names));
                let tail = &rest[p..];
                // a tag or comment runs to the next `>`; a stray `<` with no `>` is text
                match tail.find('>') {
                    Some(q) => {
                        out.push_str(&tail[..=q]);
                        rest = &tail[q + 1..];
                    }
                    None => {
                        out.push_str(&rewrite_text(tail, aliases, names));
                        break;
                    }
                }
            }
        }
    }
    out
}
