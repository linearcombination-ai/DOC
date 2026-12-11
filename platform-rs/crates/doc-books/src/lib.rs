//! doc-books: the 66 books DOC works with, read from scripture-kitchen's `canon` instead of kept in a table of our own.
//!
//! What kitchen decides here (not DOC): which books there are (`canon::books(Canon::Protestant66)`), their order, their
//! three letter codes, their English names and their chapter counts (the `ulb` scheme, the numbering DOC's books follow).
//! What DOC keeps: the shape its code reads (a lower case code, because DOC's file names, request fields and JSON say `gen`,
//! not `GEN`), the two digit book number DOC's file names and HTML ids use (the place among the 66: Matthew is `40`; the
//! spec's file number for Matthew is `41`, which is *not* what DOC writes), and the English spellings it still recognises as English
//! ([`ALSO_ENGLISH`]; DOC prints canon's name, not these).
//!
//! The tables are built once, on first use, from canon's consts. The 66 lower case codes and the two digit numbers are
//! leaked into `'static` strings in that one step (a few hundred bytes for the life of the process), so a row is the
//! `(&'static str, ..)` tuple the readers have always matched on.
//!
//! Dependencies: `canon` (one crate, itself dependent on `mise` only). Builds for wasm. No workspace dependency.

use std::sync::LazyLock;

use canon::{books, scheme, Canon};

/// One book: (lower case code, English name, chapter count), in canonical order.
pub type Row = (&'static str, &'static str, u32);

/// The other spellings of a book's English name DOC still reads as English wherever a source text may write them, as (lower case code, the
/// spelling). Each is one of canon's own aliases of the book (a test ties them), so canon stays the one list: `Song of Solomon` is the older
/// English name of `SNG` (canon's `english` is `Song of Songs`). They are only ever *recognised*; DOC prints canon's name, never one of these.
pub const ALSO_ENGLISH: &[(&str, &str)] = &[("sng", "Song of Solomon")];

/// Whether `name` is the English name of the book `code` (lower case): canon's name or one of [`ALSO_ENGLISH`]. Exact, case sensitive.
pub fn is_english_name(code: &str, name: &str) -> bool {
    BOOKS.iter().any(|(c, n, _)| *c == code && *n == name) || ALSO_ENGLISH.iter().any(|(c, n)| *c == code && *n == name)
}

/// (code, English name) of every name DOC reads as English: [`BOOK_NAMES`] in canonical order, then the [`ALSO_ENGLISH`] spellings. For the parsers that
/// look a book up by the name a text writes; nothing is printed from this list.
pub fn english_names_read() -> Vec<(&'static str, &'static str)> {
    BOOK_NAMES.iter().copied().chain(ALSO_ENGLISH.iter().copied()).collect()
}

/// [`is_english_name`] with ASCII letter case ignored (the comparison the interleaver makes).
pub fn is_english_name_ignore_case(code: &str, name: &str) -> bool {
    let code = code.to_ascii_lowercase();
    BOOKS.iter().any(|(c, n, _)| *c == code && n.eq_ignore_ascii_case(name)) || ALSO_ENGLISH.iter().any(|(c, n)| *c == code && n.eq_ignore_ascii_case(name))
}

fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

/// (code, English name, chapter count) of Genesis to Revelation in canonical order; index = the book's place minus one.
pub static BOOKS: LazyLock<Vec<Row>> = LazyLock::new(|| {
    let ulb = scheme("ulb");
    books(Canon::Protestant66)
        .map(|book| {
            let upper = book.code.to_string();
            let chapters = ulb.and_then(|s| s.chapters(book.code)).map_or(0, u32::from);
            (leak(upper.to_ascii_lowercase()), book.english, chapters)
        })
        .collect()
});

/// (code, two digit book number) in canonical order: the place among the 66, `01` to `66`.
pub static BOOK_NUMBERS: LazyLock<Vec<(&'static str, &'static str)>> = LazyLock::new(|| {
    BOOKS.iter().enumerate().map(|(i, (code, _, _))| (*code, leak(format!("{:02}", i + 1)))).collect()
});

/// (code, English name) in canonical order.
pub static BOOK_NAMES: LazyLock<Vec<(&'static str, &'static str)>> = LazyLock::new(|| BOOKS.iter().map(|(code, name, _)| (*code, *name)).collect());

/// The place of a lower case code among the 66 (0 for Genesis), or `None`.
pub fn index_of(code: &str) -> Option<usize> {
    BOOKS.iter().position(|(c, _, _)| *c == code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixty_six_books_genesis_to_revelation() {
        assert_eq!(BOOKS.len(), 66);
        assert_eq!(BOOKS.first().map(|b| b.0), Some("gen"));
        assert_eq!(BOOKS.last().map(|b| b.0), Some("rev"));
        assert_eq!(index_of("mal"), Some(38));
        assert_eq!(index_of("mat"), Some(39));
        assert_eq!(index_of("jud"), Some(64));
        assert_eq!(index_of("GEN"), None);
        assert_eq!(index_of("tob"), None);
    }

    #[test]
    fn codes_are_three_lower_case_characters_and_names_are_not_empty_or_repeated() {
        let mut names = std::collections::BTreeSet::new();
        for (code, name, chapters) in BOOKS.iter() {
            assert_eq!(code.len(), 3, "{code}");
            assert!(code.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase()), "{code}");
            assert!(!name.is_empty() && *chapters > 0, "{code}");
            assert!(names.insert(*name), "{name} twice");
        }
    }

    #[test]
    fn chapter_counts_are_the_english_ones() {
        let chapters = |code: &str| BOOKS.iter().find(|(c, _, _)| *c == code).map(|b| b.2);
        assert_eq!(chapters("gen"), Some(50));
        assert_eq!(chapters("psa"), Some(150));
        assert_eq!(chapters("mal"), Some(4));
        assert_eq!(chapters("mat"), Some(28));
        assert_eq!(chapters("jhn"), Some(21));
        assert_eq!(chapters("2co"), Some(13));
        assert_eq!(chapters("jud"), Some(1));
        assert_eq!(chapters("rev"), Some(22));
        assert_eq!(BOOKS.iter().map(|b| b.2).sum::<u32>(), 1189);
    }

    #[test]
    fn book_numbers_are_the_place_among_the_66_not_the_spec_file_number() {
        assert_eq!(BOOK_NUMBERS.len(), 66);
        assert_eq!(BOOK_NUMBERS[0], ("gen", "01"));
        assert_eq!(BOOK_NUMBERS[38], ("mal", "39"));
        assert_eq!(BOOK_NUMBERS[39], ("mat", "40"));
        assert_eq!(BOOK_NUMBERS[65], ("rev", "66"));
        assert_eq!(canon::book(canon::BookKey::new(*b"MAT")).map(|b| b.usfm_number), Some("41"));
    }

    #[test]
    fn names_and_books_agree() {
        assert_eq!(BOOK_NAMES.len(), 66);
        for ((c1, n1), (c2, n2, _)) in BOOK_NAMES.iter().zip(BOOKS.iter()) {
            assert_eq!((c1, n1), (c2, n2));
        }
    }

    #[test]
    fn the_english_name_is_canons_and_the_also_english_spellings_are_canons_aliases() {
        for (code, spelling) in ALSO_ENGLISH {
            let upper = code.to_ascii_uppercase();
            let bytes: [u8; 3] = upper.as_bytes().try_into().unwrap_or([0; 3]);
            let book = canon::book(canon::BookKey::new(bytes));
            assert!(book.is_some_and(|b| b.aliases.contains(spelling)), "{spelling} is not one of canon's aliases of {code}");
            assert_ne!(book.map(|b| b.english), Some(*spelling), "{code}: canon's own name, the row is not needed");
        }
        for (code, name, _) in BOOKS.iter() {
            let upper = code.to_ascii_uppercase();
            let bytes: [u8; 3] = upper.as_bytes().try_into().unwrap_or([0; 3]);
            assert_eq!(canon::book(canon::BookKey::new(bytes)).map(|b| b.english), Some(*name), "{code}: DOC's name is canon's, unchanged");
        }
        assert_eq!(BOOKS.iter().find(|b| b.0 == "sng").map(|b| b.1), Some("Song of Songs"));
    }

    #[test]
    fn song_of_solomon_and_song_of_songs_are_both_english() {
        assert!(is_english_name("sng", "Song of Songs"));
        assert!(is_english_name("sng", "Song of Solomon"));
        assert!(!is_english_name("sng", "song of solomon"));
        assert!(is_english_name_ignore_case("SNG", "song of solomon"));
        assert!(is_english_name_ignore_case("sng", "SONG OF SONGS"));
        assert!(!is_english_name("sng", "Wimbo Ulio Bora"));
        assert!(!is_english_name("ecc", "Song of Solomon"));
        assert!(is_english_name("gen", "Genesis"));
        let read = english_names_read();
        assert_eq!(read.len(), 67);
        assert_eq!(read.iter().filter(|(c, _)| *c == "sng").map(|(_, n)| *n).collect::<Vec<_>>(), ["Song of Songs", "Song of Solomon"]);
        assert_eq!(&read[..66], BOOK_NAMES.as_slice());
    }
}
