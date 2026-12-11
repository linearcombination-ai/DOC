//! Book names inside the text of notes, questions and words: `Rom 12:18`, `(Jude 1:8)`, `1 John 3:4`.
//!
//! Captain's rule: DOC localizes what it generates itself (verse headings, running headers, the title page,
//! references it inserts) and leaves every reference that came from the source text exactly as written. This
//! module therefore only **finds** them: [`find_english_refs`] reads the visible text of a piece of html and returns
//! the references that start with an English book name, abbreviation or USFM code followed by `chapter:verse`
//! (tags are never read, so a link's target or any attribute is not a hit; the text of a link is). The readers count
//! them per (language, resource, book) and the pipeline reports them as the finding `english_book_name_in_source`.
//!
//! The text itself is never changed. (Until commit e9664c4e the same matcher rewrote the name to the language's own
//! one; that path is gone, see `docs/L10N.md`.)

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
    for (code, name, _) in BOOKS.iter() {
        push(&name.to_lowercase(), code, true);
        push(code, code, false);
    }
    for (code, name) in doc_model::tables::ALSO_ENGLISH {
        if let Some((c, _, _)) = BOOKS.iter().find(|(c, _, _)| c == code) {
            push(&name.to_lowercase(), c, true);
        }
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
/// allowed around the colon). Returns the end of the name's own text (past the full stop when it belongs to an abbreviation)
/// and the end of the reference (past the verse digits).
fn reference_follows(chars: &[char], name_end: usize, full: bool) -> Option<(usize, usize)> {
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
    let end = digits(j)?;
    Some((end_of_name, end))
}

/// One reference found in the text: the book it names, the name as written (without a final full stop) and the whole
/// reference as written (`Rom 12:18`), for a sample.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookRef {
    /// Lower-case USFM code of the book the English name, abbreviation or code stands for.
    pub code: &'static str,
    pub written: String,
    pub reference: String,
}

/// The references of one run of visible text (no tags in it), in reading order.
fn scan_text(text: &str, aliases: &[Alias], out: &mut Vec<BookRef>) {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let boundary = i == 0 || !(chars[i - 1].is_alphanumeric() || chars[i - 1] == '_');
        // the longest name that starts a reference decides, whether or not the language has a name for that book: `2 John 1:3`
        // is one reference to 2 John and is not read again as `John 1:3`
        let found = boundary
            .then(|| {
                aliases.iter().find_map(|a| {
                    let end = match_alias(&chars, i, a)?;
                    let (name_end, ref_end) = reference_follows(&chars, end, a.full)?;
                    Some((name_end, ref_end, a.code))
                })
            })
            .flatten();
        match found {
            Some((name_end, ref_end, code)) => {
                let written: String = chars[i..name_end].iter().collect();
                out.push(BookRef { code, written: written.trim_end_matches('.').to_string(), reference: chars[i..ref_end].iter().collect() });
                i = ref_end;
            }
            None => i += 1,
        }
    }
}

/// Every reference in the visible text of `html` that starts with an English book name, abbreviation or USFM code, in reading
/// order. Tags (and comments) are skipped as they are, so no `href`, `id` or other attribute can be a hit; the text between tags
/// is read, link text included. Nothing is changed: this only reads.
pub fn find_english_refs(html: &str) -> Vec<BookRef> {
    static ALIASES: std::sync::OnceLock<Vec<Alias>> = std::sync::OnceLock::new();
    let aliases = ALIASES.get_or_init(aliases);
    let mut out = Vec::new();
    let mut rest = html;
    while !rest.is_empty() {
        match rest.find('<') {
            None => {
                scan_text(rest, aliases, &mut out);
                break;
            }
            Some(p) => {
                scan_text(&rest[..p], aliases, &mut out);
                let tail = &rest[p..];
                // a tag or comment runs to the next `>`; a stray `<` with no `>` is text
                match tail.find('>') {
                    Some(q) => rest = &tail[q + 1..],
                    None => {
                        scan_text(tail, aliases, &mut out);
                        break;
                    }
                }
            }
        }
    }
    out
}

/// The references of `refs` the language wrote with an *English* name where it has its own: `names` is the language's own name for each
/// book it has one for (lower-case USFM code to name; only names that differ from the English one). A book with no own name is not
/// reported (nothing to say it should read otherwise), and neither is a reference whose written name is the language's own name
/// (case ignored, the right-to-left mark of a fenced name ignored).
pub fn in_english_where_language_has_a_name<'a>(refs: &'a [BookRef], names: &BTreeMap<String, String>) -> Vec<&'a BookRef> {
    refs.iter()
        .filter(|r| match names.get(r.code).map(|n| n.trim().trim_matches('\u{200F}')).filter(|n| !n.is_empty()) {
            Some(own) => !own.to_lowercase().eq(&r.written.to_lowercase()),
            None => false,
        })
        .collect()
}
