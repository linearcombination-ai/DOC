//! References: the English verse counts and the cross-chapter range of Passages (`verse_text_html`).

use crate::book_chapter_verses_gen::BOOK_CHAPTER_VERSES;
use crate::compat::Compat;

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

/// The English verse count of a chapter (`BOOK_CHAPTER_VERSES[book][str(chapter)]`).
pub fn english_verse_count(book: &str, chapter: u32) -> Result<u16, RangeError> {
    let (_, counts) = BOOK_CHAPTER_VERSES.iter().find(|(b, _)| *b == book).ok_or_else(|| RangeError::UnknownBook(book.to_string()))?;
    let idx = usize::try_from(chapter).ok().and_then(|c| c.checked_sub(1));
    idx.and_then(|i| counts.get(i)).copied().ok_or_else(|| RangeError::UnknownChapter { book: book.to_string(), chapter })
}

/// The `(chapter, verse)` keys a cross-chapter reference covers, in order. As built: the start chapter from `start_verse` to its
/// last verse (English count), then the end chapter from verse 1 to `end_verse`; a chapter between the two is skipped (P5).
/// With `middle_chapters` the chapters between are covered whole.
pub fn cross_chapter_keys(book: &str, start_chapter: u32, start_verse: &str, end_chapter: u32, end_verse: &str, compat: &Compat) -> Result<Vec<(u32, u32)>, RangeError> {
    let lo: u32 = start_verse.trim().parse().map_err(|_| RangeError::NotANumber(start_verse.to_string()))?;
    let hi: u32 = end_verse.trim().parse().map_err(|_| RangeError::NotANumber(end_verse.to_string()))?;
    let last_of_start = u32::from(english_verse_count(book, start_chapter)?);
    let mut out: Vec<(u32, u32)> = (lo..=last_of_start).map(|v| (start_chapter, v)).collect();
    if compat.middle_chapters {
        for ch in start_chapter.saturating_add(1)..end_chapter {
            let n = u32::from(english_verse_count(book, ch)?);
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

    #[test]
    fn counts_come_from_the_generated_table() {
        assert_eq!(english_verse_count("gen", 1), Ok(31));
        assert_eq!(english_verse_count("jhn", 3), Ok(36));
        assert!(matches!(english_verse_count("xyz", 1), Err(RangeError::UnknownBook(_))));
        assert!(matches!(english_verse_count("gen", 51), Err(RangeError::UnknownChapter { .. })));
        assert!(matches!(english_verse_count("gen", 0), Err(RangeError::UnknownChapter { .. })));
    }

    #[test]
    fn cross_chapter_as_built_skips_the_middle() {
        let keys = cross_chapter_keys("jhn", 3, "35", 5, "2", &Compat::as_built()).unwrap();
        assert_eq!(keys, vec![(3, 35), (3, 36), (5, 1), (5, 2)]);
        let keys = cross_chapter_keys("jhn", 3, "35", 5, "2", &Compat::fixed()).unwrap();
        assert_eq!(keys.len(), 2 + 54 + 2);
        assert!(keys.contains(&(4, 54)));
    }

    #[test]
    fn reference_lists() {
        assert_eq!(parse_ref_list("1,3-5,8").unwrap(), vec![RefPart::Verse("1".into()), RefPart::Range(3, 5), RefPart::Verse("8".into())]);
        assert!(parse_ref_list("3-x").is_err());
    }
}
