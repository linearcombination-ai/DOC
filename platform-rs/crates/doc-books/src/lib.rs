//! doc-books: the 66 books DOC works with, read from scripture-kitchen's `canon` instead of kept in a table of our own.
//!
//! What kitchen decides here (not DOC): which books there are (`canon::books(Canon::Protestant66)`), their order, their
//! three letter codes, their English names and their chapter counts (the `ulb` scheme, the numbering DOC's books follow).
//! What DOC keeps: the shape its code reads (a lower case code, because DOC's file names, request fields and JSON say `gen`,
//! not `GEN`), the two digit book number DOC's file names and HTML ids use (the place among the 66: Matthew is `40`; the
//! spec's file number for Matthew is `41`, which is *not* what DOC writes), and the one English wording below.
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

/// DOC's English wording where it is not canon's own `english` name, as (canon code, the wording).
///
/// `SNG`: DOC has always written `Song of Solomon` (it is the name DOC's documents show when a language has no name of its own for the
/// book, the name its `english_book_name_in_source` finding looks for first, and the name a language's own repository is compared
/// with). Canon's `english` is `Song of Songs` and keeps `Song of Solomon` as an alias. Taking canon's name would change that
/// text, so this row keeps it; [`tests`] prove the wording is one of canon's own aliases for the book, so the two cannot drift
/// apart. Dropping the row is a captain's call (the fallback name of one book changes).
const WORDING: &[(&str, &str)] = &[("SNG", "Song of Solomon")];

fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn english_of(code: &str, canon_english: &'static str) -> &'static str {
    WORDING.iter().find(|(c, _)| *c == code).map_or(canon_english, |(_, w)| *w)
}

/// (code, English name, chapter count) of Genesis to Revelation in canonical order; index = the book's place minus one.
pub static BOOKS: LazyLock<Vec<Row>> = LazyLock::new(|| {
    let ulb = scheme("ulb");
    books(Canon::Protestant66)
        .map(|book| {
            let upper = book.code.to_string();
            let chapters = ulb.and_then(|s| s.chapters(book.code)).map_or(0, u32::from);
            (leak(upper.to_ascii_lowercase()), english_of(&upper, book.english), chapters)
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
    fn the_wording_rows_name_a_book_and_are_one_of_canons_own_names() {
        for (code, wording) in WORDING {
            let bytes: [u8; 3] = code.as_bytes().try_into().unwrap_or([0; 3]);
            let book = canon::book(canon::BookKey::new(bytes));
            assert!(book.is_some(), "{code} is not a canon book");
            assert!(book.is_some_and(|b| b.aliases.contains(wording)), "{wording} is not one of canon's aliases of {code}");
            assert_ne!(book.map(|b| b.english), Some(*wording), "{code}: canon's own name is the same, the row is not needed");
        }
        assert_eq!(BOOKS.iter().find(|b| b.0 == "sng").map(|b| b.1), Some("Song of Solomon"));
        assert_eq!(BOOKS.iter().find(|b| b.0 == "sng").map(|b| b.1), Some(english_of("SNG", "Song of Songs")));
    }
}
