//! The in-document notes about the chapters whose source text has a problem a reader of the document can see (task `doc-rs-findings-notes-doc`, captain, 2026-12-08).
//!
//! The findings of the source text (`doc_usfm::source_findings`, one record per resource, book and code in `<key>.findings.json`) say what is wrong with it. Four of those
//! effects are visible to a reader, and only those get a note in the document, at the start of each chapter they touch:
//!
//! 1. verses run together: `verse-number-glued`;
//! 2. a chapter without verse numbers: `chapter-without-verse-markers`, `verse-number-bare`;
//! 3. verses missing, repeated or out of order: `verse-duplicate`, `verse-out-of-order`, `verse-without-designator`, `chapter-duplicate`, `chapter-out-of-order`, `chapter-gap`;
//! 4. a note that was not closed: `unclosed-note`. Footnotes and cross references print in Bible documents, and the parser ends the note at the next verse or chapter marker, so the text of the
//!    same verse after the missing `\f*` is printed in the note and not in the verse (task `doc-rs-unclosed-note-chapter-note`, captain, 2026-12-08).
//!
//! Every other finding (cosmetic ones: stray markers, HTML in the text, merge-conflict lines, a malformed designator) stays in the findings file and gets no note.
//! A chapter gets **one** note however many findings touch it: the general sentence, then one sentence per effect in the order above (up to four) ([`SourceNoteWords::note`]).
//!
//! The chapters are those of the hits themselves (the findings record names at most twelve chapters, the hits all of them). A hit before the first chapter has no chapter and
//! no note. The words are DOC's own and never name a tool; the notes are for Bible documents (the USFM books of the document), not for Passages or STET.

use std::collections::BTreeMap;

use doc_canon::source_findings::Hit;
use doc_l10n::SourceNoteWords;

/// The four effects a reader sees in one chapter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Effects {
    pub run_together: bool,
    pub no_verse_numbers: bool,
    pub irregular: bool,
    pub unclosed_note: bool,
}

impl Effects {
    pub fn any(self) -> bool {
        self.run_together || self.no_verse_numbers || self.irregular || self.unclosed_note
    }
}

/// The effect a finding code has on a reader, if any.
pub fn effect_of(code: &str, into: &mut Effects) {
    match code {
        "verse-number-glued" => into.run_together = true,
        "chapter-without-verse-markers" | "verse-number-bare" => into.no_verse_numbers = true,
        "verse-duplicate" | "verse-out-of-order" | "verse-without-designator" | "chapter-duplicate" | "chapter-out-of-order" | "chapter-gap" => into.irregular = true,
        "unclosed-note" => into.unclosed_note = true,
        _ => {}
    }
}

/// The effects of the hits on each chapter (by the chapter's number); only chapters with an effect are in the map.
pub fn chapter_effects(hits: &[Hit]) -> BTreeMap<u32, Effects> {
    let mut by_chapter: BTreeMap<u32, Effects> = BTreeMap::new();
    for h in hits.iter().filter(|h| h.chapter > 0) {
        let mut e = by_chapter.get(&h.chapter).copied().unwrap_or_default();
        effect_of(&h.code, &mut e);
        if e.any() {
            by_chapter.insert(h.chapter, e);
        }
    }
    by_chapter
}

/// The quiet look of the note in DOC's own HTML (the Word document and the PDF in its look style the class: 9 pt, grey, italic).
pub const HTML_STYLE: &str = "font-size:9pt;font-style:italic;color:#767676";

/// The note of one chapter as the HTML of one paragraph: `p.verse-notice` (the class of the notice for a language with no verse text, which the Word writer and the PDF's
/// look already style), with the look written on the paragraph for DOC's own HTML, which has no style for it.
pub fn note_html(text: &str, html_shape: bool) -> String {
    let escaped = crate::html::escape_html(text);
    if html_shape {
        format!("<p class=\"{}\" style=\"{HTML_STYLE}\">{escaped}</p>", doc_look::html::VERSE_NOTICE_CLASS)
    } else {
        format!("<p class=\"{}\">{escaped}</p>", doc_look::html::VERSE_NOTICE_CLASS)
    }
}

/// The note of each chapter of a book (by chapter number) that has one, as HTML paragraphs, and how many there are.
pub fn notes_for_book(hits: &[Hit], words: &SourceNoteWords, html_shape: bool) -> BTreeMap<u32, String> {
    chapter_effects(hits).into_iter().filter_map(|(n, e)| words.note(e.run_together, e.no_verse_numbers, e.irregular, e.unclosed_note).map(|t| (n, note_html(&t, html_shape)))).collect()
}
