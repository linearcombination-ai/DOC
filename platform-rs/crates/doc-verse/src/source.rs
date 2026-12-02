//! What the sidecar does to a USFM source before the text is read, as far as the text is concerned.
//!
//! The .NET sidecar writes every `\w` word (a word with Strong's number or lemma: `\w nôtre|strong="G2257"\w*`) as
//! `<span class="word-entry"> nôtre </span>`, spaces inside the element; DOC's `clean_chapter_html` unwraps the span and collapses
//! the spaces (`_normalize_verse_interior`: no space before `, ; .`, none around a hyphen, none after an apostrophe), but a space
//! it does not collapse stays: `:` and `!` after a word come out `nôtre :`, an apostrophe after one `qu 'il`. The model reads the
//! text from onion's mask, which does not add those spaces. [`spaced_words`] puts them back in the source, ahead of the parse,
//! which is the same thing in the one place the verse text can see it. The tight reading (`Compat::tight_word_markup`) leaves
//! the source alone.

use std::borrow::Cow;

use crate::compat::Compat;

/// The gap a note leaves as built: a private-use character put before every note and after it, outside the note, so that it
/// survives onion's mask (which drops the note) and tells `doc_verse::build` where DOC's cleaning cut the verse text.
pub const NOTE_GAP: char = '\u{E000}';

/// The source as the sidecar path reads it under `compat`: with the spaces around `\w` words and the gaps at notes as built; each
/// untouched when its flag (`tight_word_markup`, `tight_notes`) is on.
pub fn for_compat<'a>(source: &'a str, compat: &Compat) -> Cow<'a, str> {
    if compat.tight_word_markup && compat.tight_notes {
        return Cow::Borrowed(source);
    }
    let mut s = Cow::Borrowed(source);
    if !compat.tight_word_markup {
        s = Cow::Owned(spaced_words(&s));
    }
    if !compat.tight_notes {
        s = Cow::Owned(note_gaps(&s));
    }
    s
}

/// [`NOTE_GAP`] before every opening and after every closing `\f`, `\fe`, `\ef`, `\x`, `\ex` (or the `\+` spelling).
pub fn note_gaps(source: &str) -> String {
    let b = source.as_bytes();
    let mut out = String::with_capacity(source.len() + source.len() / 32);
    let mut i = 0;
    let mut last = 0;
    while i < b.len() {
        if b[i] == b'\\' {
            let mut j = i + 1;
            if b.get(j) == Some(&b'+') {
                j += 1;
            }
            let start = j;
            while j < b.len() && b[j].is_ascii_alphabetic() {
                j += 1;
            }
            if matches!(&source[start..j], "f" | "fe" | "ef" | "x" | "ex") {
                match b.get(j) {
                    Some(b' ' | b'\t' | b'\n' | b'\r') => {
                        out.push_str(&source[last..i]);
                        out.push(NOTE_GAP);
                        last = i;
                    }
                    Some(b'*') => {
                        out.push_str(&source[last..j + 1]);
                        out.push(NOTE_GAP);
                        last = j + 1;
                        i = j + 1;
                        continue;
                    }
                    _ => {}
                }
            }
        }
        i += 1;
    }
    out.push_str(&source[last..]);
    out
}

/// A space before every opening `\w` (or `\+w`) and after every closing `\w*` (or `\+w*`). `\wj`, `\wh`, `\wg`, `\wa` are other
/// markers and are left alone.
pub fn spaced_words(source: &str) -> String {
    let b = source.as_bytes();
    let mut out = String::with_capacity(source.len() + source.len() / 16);
    let mut i = 0;
    let mut last = 0;
    while i < b.len() {
        if b[i] == b'\\' {
            let mut j = i + 1;
            if b.get(j) == Some(&b'+') {
                j += 1;
            }
            if b.get(j) == Some(&b'w') {
                match b.get(j + 1) {
                    Some(b' ' | b'\t') => {
                        out.push_str(&source[last..i]);
                        out.push(' ');
                        last = i;
                    }
                    Some(b'*') => {
                        out.push_str(&source[last..j + 2]);
                        out.push(' ');
                        last = j + 2;
                        i = j + 2;
                        continue;
                    }
                    _ => {}
                }
            }
        }
        i += 1;
    }
    out.push_str(&source[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_go_around_w_words_only() {
        assert_eq!(spaced_words("le \\w nôtre|strong=\"G2257\"\\w*: \\v 3"), "le  \\w nôtre|strong=\"G2257\"\\w* : \\v 3");
        assert_eq!(spaced_words("\\wj Jesus\\wj* and \\w a\\w*,"), "\\wj Jesus\\wj* and  \\w a\\w* ,");
        assert_eq!(spaced_words("no words"), "no words");
        assert!(matches!(for_compat("x", &Compat::fixed()), Cow::Borrowed(_)));
    }

    #[test]
    fn notes_get_a_gap_either_side() {
        assert_eq!(note_gaps("Pai\\f + \\ft note\\f*. more"), "Pai\u{E000}\\f + \\ft note\\f*\u{E000}. more");
        assert_eq!(note_gaps("a\\fr 1:1 b \\x - c\\x*"), "a\\fr 1:1 b \u{E000}\\x - c\\x*\u{E000}");
        assert_eq!(note_gaps("\\fig x\\fig*"), "\\fig x\\fig*");
    }
}
