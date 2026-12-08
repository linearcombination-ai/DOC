//! `ensure_no_chapter_labels` (DOC's `parsing.py`): the `\cl` lines come out of the book before it is split into chapters, unless the request asks for chapter
//! labels. This is not a repair of the source (a chapter label is a label, not a defect); it was kept out of `usfm_fixes` so that module could become a test-only oracle.

use std::sync::LazyLock;

use fancy_regex::Regex;

static CHAPTER_LABEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\cl\s+[^\n]+").unwrap_or_else(|e| panic!("bad built-in pattern: {e}")));

/// Every `\cl` line removed (the text of the line, not its newline), as Python's `ensure_no_chapter_labels` does.
pub fn remove_chapter_labels(usfm: &str) -> String {
    let mut out = String::with_capacity(usfm.len());
    let mut last = 0;
    for m in CHAPTER_LABEL.find_iter(usfm).filter_map(Result::ok) {
        out.push_str(&usfm[last..m.start()]);
        last = m.end();
    }
    out.push_str(&usfm[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapter_labels_come_out_and_nothing_else_changes() {
        assert_eq!(remove_chapter_labels("\\c 1\n\\cl PASAL 1\n1 Ari\n"), "\\c 1\n\n1 Ari\n");
        assert_eq!(remove_chapter_labels("\\c 1\n\\v 1 Text\n"), "\\c 1\n\\v 1 Text\n");
    }
}
