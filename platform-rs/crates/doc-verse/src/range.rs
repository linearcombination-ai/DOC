//! References: the verse counts and the cross-chapter range of Passages (`verse_text_html`).

#[cfg(feature = "python-parity")]
use crate::book_chapter_verses_gen::BOOK_CHAPTER_VERSES;
use crate::compat::Compat;
use doc_scheme::SchemeId;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RangeError {
    /// Python raises `KeyError` on the book code (`BOOK_CHAPTER_VERSES[book]`).
    #[error("unknown book code `{0}`")]
    UnknownBook(String),
    /// Python raises `KeyError` on the chapter (`[str(chapter)]`).
    #[error("{book} has no chapter {chapter}")]
    UnknownChapter { book: String, chapter: u32 },
    /// Python's `int(...)` raises `ValueError` on a verse number that is not a number.
    #[error("`{0}` is not a verse number")]
    NotANumber(String),
}

/// The English verse count of a chapter (`BOOK_CHAPTER_VERSES[book][str(chapter)]`): DOC's Python table, for the `as_built` comparison only (feature `python-parity`).
#[cfg(feature = "python-parity")]
pub fn english_verse_count(book: &str, chapter: u32) -> Result<u16, RangeError> {
    let (_, counts) = BOOK_CHAPTER_VERSES.iter().find(|(b, _)| *b == book).ok_or_else(|| RangeError::UnknownBook(book.to_string()))?;
    let idx = usize::try_from(chapter).ok().and_then(|c| c.checked_sub(1));
    idx.and_then(|i| counts.get(i)).copied().ok_or_else(|| RangeError::UnknownChapter { book: book.to_string(), chapter })
}

/// The last verse of a chapter. With [`Compat::scheme_counts`] (the product) it is the last verse of the chapter in the numbering scheme `scheme` of the Bible the verses are read
/// from (`eng` when the Bible's own could not be established: `doc-scheme` says so in a finding); without it (the `as_built` comparison, feature `python-parity`) it is DOC's
/// Python table, the same for every Bible. An unknown book or chapter is the error Python's `KeyError` is.
pub fn last_verse(book: &str, chapter: u32, compat: &Compat, scheme: Option<SchemeId>) -> Result<u16, RangeError> {
    #[cfg(feature = "python-parity")]
    if !compat.scheme_counts {
        return english_verse_count(book, chapter);
    }
    #[cfg(not(feature = "python-parity"))]
    let _ = compat; // a product build has no table to fall back to: the scheme is the only source
    let scheme = scheme.unwrap_or_else(SchemeId::fallback);
    if scheme.chapters(book).is_none() {
        return Err(RangeError::UnknownBook(book.to_string()));
    }
    scheme.last_verse(book, chapter).ok_or_else(|| RangeError::UnknownChapter { book: book.to_string(), chapter })
}

/// The `(chapter, verse)` keys a cross-chapter reference covers, in order. As built: the start chapter from `start_verse` to its
/// last verse (English count), then the end chapter from verse 1 to `end_verse`; a chapter between the two is skipped (P5).
/// With `middle_chapters` the chapters between are covered whole. The last verse of a chapter is [`last_verse`]'s, from the Bible's numbering `scheme`.
pub fn cross_chapter_keys(book: &str, start_chapter: u32, start_verse: &str, end_chapter: u32, end_verse: &str, compat: &Compat, scheme: Option<SchemeId>) -> Result<Vec<(u32, u32)>, RangeError> {
    let lo: u32 = start_verse.trim().parse().map_err(|_| RangeError::NotANumber(start_verse.to_string()))?;
    let hi: u32 = end_verse.trim().parse().map_err(|_| RangeError::NotANumber(end_verse.to_string()))?;
    let last_of_start = u32::from(last_verse(book, start_chapter, compat, scheme)?);
    let mut out: Vec<(u32, u32)> = (lo..=last_of_start).map(|v| (start_chapter, v)).collect();
    if compat.middle_chapters {
        for ch in start_chapter.saturating_add(1)..end_chapter {
            let n = u32::from(last_verse(book, ch, compat, scheme)?);
            out.extend((1..=n).map(|v| (ch, v)));
        }
    }
    out.extend((1..=hi).map(|v| (end_chapter, v)));
    Ok(out)
}

/// One part of a verse reference list (`_verses_for_ref`): a label looked up as written, or a numeric range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefPart {
    Verse(String),
    Range(u32, u32),
}

/// `"1,3-5,8"` into parts, the way Passages reads it: split at `,`, trim, a part with `-` is `lo-hi` by `int()`.
pub fn parse_ref_list(spec: &str) -> Result<Vec<RefPart>, RangeError> {
    let mut out = Vec::new();
    for part in spec.trim().split(',') {
        let part = part.trim();
        if let Some((a, b)) = part.split_once('-') {
            let num = |s: &str| s.trim().parse::<u32>().map_err(|_| RangeError::NotANumber(s.to_string()));
            out.push(RefPart::Range(num(a)?, num(b)?));
        } else {
            out.push(RefPart::Verse(part.to_string()));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scheme(name: &str) -> Option<SchemeId> {
        SchemeId::parse(name)
    }

    #[cfg(feature = "python-parity")]
    fn scheme_of(name: &str) -> Option<SchemeId> {
        scheme(name)
    }

    #[cfg(feature = "python-parity")]
    #[test]
    fn the_as_built_counts_come_from_the_generated_table() {
        assert_eq!(english_verse_count("gen", 1), Ok(31));
        assert_eq!(english_verse_count("jhn", 3), Ok(36));
        assert!(matches!(english_verse_count("xyz", 1), Err(RangeError::UnknownBook(_))));
        assert!(matches!(english_verse_count("gen", 51), Err(RangeError::UnknownChapter { .. })));
        assert!(matches!(english_verse_count("gen", 0), Err(RangeError::UnknownChapter { .. })));
        // the table is DOC's Python's, and it is wrong in three chapters of the Bible a real document reads: the flag `scheme_counts` is what replaces it
        let as_built = Compat::as_built();
        assert_eq!(last_verse("rev", 12, &as_built, scheme("eng")), Ok(17), "as built, whatever the Bible's scheme is");
        assert_eq!(last_verse("act", 19, &as_built, scheme("ulb")), Ok(41));
        assert_eq!(last_verse("2co", 13, &as_built, scheme("ulb")), Ok(14));
    }

    /// Flag off is the old table byte for byte (every chapter of the 66 books), and the old table against the two schemes of the real Bibles differs where the findings say.
    #[cfg(feature = "python-parity")]
    #[test]
    fn flag_off_is_the_old_table_in_every_chapter_and_the_old_table_is_wrong_in_exactly_the_known_chapters() {
        let as_built = Compat::as_built();
        let fixed = Compat::fixed();
        let mut differ_eng: Vec<(String, u32)> = Vec::new();
        let mut differ_ulb: Vec<(String, u32)> = Vec::new();
        let mut chapters = 0;
        for book in SchemeId::parse("ulb").unwrap().books() {
            for chapter in 1..=u32::from(SchemeId::parse("ulb").unwrap().chapters(&book).unwrap()) {
                chapters += 1;
                let old = english_verse_count(&book, chapter).unwrap();
                for scheme in ["eng", "ulb", "org"] {
                    assert_eq!(last_verse(&book, chapter, &as_built, scheme_of(scheme)), Ok(old), "flag off ignores the scheme: {book} {chapter}");
                }
                if last_verse(&book, chapter, &fixed, scheme_of("eng")) != Ok(old) {
                    differ_eng.push((book.clone(), chapter));
                }
                if last_verse(&book, chapter, &fixed, scheme_of("ulb")) != Ok(old) {
                    differ_ulb.push((book.clone(), chapter));
                }
            }
        }
        assert_eq!(chapters, 1189);
        assert_eq!(differ_eng, vec![("rev".to_string(), 12)], "DOC's table against `eng`");
        assert_eq!(differ_ulb, vec![("act".to_string(), 19), ("2co".to_string(), 13), ("rev".to_string(), 12)], "DOC's table against `ulb`");
    }

    #[test]
    fn the_counts_are_the_schemes_of_the_bible() {
        let fixed = Compat::fixed();
        assert_eq!(last_verse("gen", 1, &fixed, scheme("eng")), Ok(31));
        assert_eq!(last_verse("jhn", 3, &fixed, scheme("ulb")), Ok(36));
        assert_eq!(last_verse("rev", 12, &fixed, scheme("eng")), Ok(18));
        assert_eq!(last_verse("rev", 12, &fixed, scheme("ulb")), Ok(18));
        // the three chapters the old table got wrong are each Bible's own: not the `ulb` table for every Bible
        assert_eq!(last_verse("act", 19, &fixed, scheme("ulb")), Ok(40));
        assert_eq!(last_verse("act", 19, &fixed, scheme("eng")), Ok(41));
        assert_eq!(last_verse("2co", 13, &fixed, scheme("ulb")), Ok(13));
        assert_eq!(last_verse("2co", 13, &fixed, scheme("eng")), Ok(14));
        // no scheme known: `eng`
        assert_eq!(last_verse("act", 19, &fixed, None), Ok(41));
        // Joel and Malachi have the Hebrew chapters in `org`
        assert_eq!(last_verse("jol", 4, &fixed, scheme("org")), Ok(21));
        assert!(matches!(last_verse("jol", 4, &fixed, scheme("eng")), Err(RangeError::UnknownChapter { .. })));
        assert!(matches!(last_verse("xyz", 1, &fixed, None), Err(RangeError::UnknownBook(_))));
        assert!(matches!(last_verse("gen", 51, &fixed, None), Err(RangeError::UnknownChapter { .. })));
        assert!(matches!(last_verse("gen", 0, &fixed, None), Err(RangeError::UnknownChapter { .. })));
    }

    #[cfg(feature = "python-parity")]
    #[test]
    fn cross_chapter_as_built_skips_the_middle() {
        let keys = cross_chapter_keys("jhn", 3, "35", 5, "2", &Compat::as_built(), None).unwrap();
        assert_eq!(keys, vec![(3, 35), (3, 36), (5, 1), (5, 2)]);
    }

    #[test]
    fn cross_chapter_fixed_covers_the_middle_with_the_schemes_counts() {
        let keys = cross_chapter_keys("jhn", 3, "35", 5, "2", &Compat::fixed(), scheme("eng")).unwrap();
        assert_eq!(keys.len(), 2 + 54 + 2);
        assert!(keys.contains(&(4, 54)));
        // a range from Acts 19:39 to 20:2 ends chapter 19 at the Bible's own last verse
        let ulb = cross_chapter_keys("act", 19, "39", 20, "2", &Compat::fixed(), scheme("ulb")).unwrap();
        let eng = cross_chapter_keys("act", 19, "39", 20, "2", &Compat::fixed(), scheme("eng")).unwrap();
        assert_eq!(ulb.iter().filter(|(c, _)| *c == 19).map(|(_, v)| *v).collect::<Vec<_>>(), vec![39, 40]);
        assert_eq!(eng.iter().filter(|(c, _)| *c == 19).map(|(_, v)| *v).collect::<Vec<_>>(), vec![39, 40, 41]);
    }

    #[test]
    fn reference_lists() {
        assert_eq!(parse_ref_list("1,3-5,8").unwrap(), vec![RefPart::Verse("1".into()), RefPart::Range(3, 5), RefPart::Verse("8".into())]);
        assert!(parse_ref_list("3-x").is_err());
    }
}
