//! What a verse's number says in print: the one implementation DOC, Passages and STET share (captain 2026-12-12, decisions D1, D3, D8, D9 of the verse numbering scout).
//!
//! The text of a number is decided by the **core** (pure data, no I/O) and written by the **writer**:
//!
//! * [`text`]: the source's own label **as written**, `5`, `4a`, `8,9`, `5-6`, `05`, `7The` (D1, D7), and, for the first verse of a new chapter inside a cross-chapter
//!   passage, the chapter in front of it, `4:1` (D3). The label is the **found** verse's own: nothing here depends on the number that was asked for (D9), so a later mapping of one
//!   numbering to another changes which verse is found and nothing in how a number is printed.
//! * [`fenced`]: the text of the run the writer sets. In a right-to-left column the number is its own right-to-left run with a right-to-left mark on each side (D8: the fence
//!   DOC's Word body, Passages and STET all use, [`crate::html::fence_verse_number`]); a left-to-right column has no marks.
//! * [`is_plain`]: whether a label is only a number or a range of numbers; the findings of STET and Passages say when a printed label is not.
//!
//! Every writer keeps only "which run style" (`VerseNumber`, superscript, the same bytes in the three Word documents) and "which fence": no copy of this logic remains in an app.

/// The number text: `label` as the source wrote it, with `chapter:` in front of it when `chapter` is given.
pub fn text(label: &str, chapter: Option<u32>) -> String {
    match chapter {
        Some(c) => format!("{c}:{label}"),
        None => label.to_string(),
    }
}

/// The text of a number run as the writer sets it: fenced with a right-to-left mark on each side for a right-to-left column, as it is otherwise. A blank number is never fenced.
pub fn fenced(text: &str, rtl: bool) -> String {
    if rtl && !text.trim().is_empty() {
        crate::html::fence_verse_number(text)
    } else {
        text.to_string()
    }
}

/// Whether `label` is a plain number (`5`, `05`) or a range of two (`5-6`): digits and at most one hyphen between two digit runs. A segment letter (`4a`), a list (`8,9`), a word
/// glued to the number (`7The`) or a quotation mark (`8"`) is not.
pub fn is_plain(label: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    match label.split_once('-') {
        Some((a, b)) => digits(a) && digits(b),
        None => digits(label),
    }
}

/// How many verses a label names: `5-6` is two, `8,9` is two, `4` and `4a` are one; `None` for a label that is not digits with a dash or commas (`7The`).
pub fn member_count(label: &str) -> Option<u32> {
    let mut n = 0u32;
    for part in label.split(',') {
        let part = part.trim();
        match part.split_once(['-', '\u{2013}']) {
            Some((a, b)) => {
                let (a, b): (u32, u32) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
                if a > b {
                    return None;
                }
                n += b - a + 1;
            }
            None => {
                part.parse::<u32>().ok()?;
                n += 1;
            }
        }
    }
    Some(n)
}

/// The finding code of STET and Passages for a printed label that is not a plain number (`4a`, `8,9`, `7The`): severity `info`, one record per printed label, the place of the cell in
/// `location`/`reference`. The page's note lists the places as examples (`doc_jobs::findings_summary`).
pub const NOT_PLAIN_CODE: &str = "verse_label_not_plain";

/// The English text of [`NOT_PLAIN_CODE`] for one label of the text of `lang`.
pub fn not_plain_message(lang: &str, label: &str) -> String {
    doc_l10n::fmt("finding_verse_label_not_plain", &[("lang", lang.into()), ("label", label.into())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_names_as_many_verses_as_its_range_and_list_hold() {
        assert_eq!(member_count("5-6"), Some(2));
        assert_eq!(member_count("8,9"), Some(2));
        assert_eq!(member_count("8,10-11"), Some(3));
        assert_eq!(member_count("4"), Some(1));
        assert_eq!(member_count("4a"), None);
        assert_eq!(member_count("7The"), None);
        assert_eq!(member_count("6-5"), None);
    }

    #[test]
    fn the_text_is_the_label_as_written_with_the_chapter_in_front_when_given() {
        assert_eq!(text("5", None), "5");
        assert_eq!(text("4a", None), "4a");
        assert_eq!(text("7The", None), "7The");
        assert_eq!(text("05", None), "05", "a leading zero prints as written (D7)");
        assert_eq!(text("5-6", None), "5-6");
        assert_eq!(text("1", Some(4)), "4:1");
        assert_eq!(text("", None), "");
    }

    #[test]
    fn only_a_right_to_left_column_fences_and_a_blank_number_never() {
        assert_eq!(fenced("16", false), "16");
        assert_eq!(fenced("16", true), "\u{200F}16\u{200F}");
        assert_eq!(fenced("4:1", true), "\u{200F}4:1\u{200F}");
        assert_eq!(fenced(" ", true), " ");
        assert_eq!(fenced("", true), "");
        assert_eq!(fenced("16", true), crate::html::fence_verse_number("16"), "the one fence of the three documents");
    }

    #[test]
    fn a_plain_label_is_a_number_or_a_range() {
        for plain in ["5", "05", "12", "5-6", "10-12"] {
            assert!(is_plain(plain), "{plain}");
        }
        for odd in ["4a", "4b", "8,9", "7The", "8\"", "", "-", "5-", "-6", "5-6-7", "a", "5 6", "\u{663}"] {
            assert!(!is_plain(odd), "{odd:?}");
        }
    }
}
