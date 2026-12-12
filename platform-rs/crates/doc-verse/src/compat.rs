//! The compatibility flags of the verse layer. `fixed()` repairs what the earlier reports registered (every flag on). A flag is named for the **fixed** behaviour it
//! switches on. `as_built()` reproduces DOC's Python apps (every flag off) and exists **only** in a build with the Cargo feature `python-parity` (the comparison with
//! DOC's Python in CI and the tests; no product build has it): a product build has no way to turn a flag off, by code or by setting.

use doc_contract::Mode;

/// One flag per register entry; see each field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "python-parity", derive(Default))] // the default of the derive is Python's set (every flag off): the product has no such default
pub struct Compat {
    /// S3/P4: a verse number inside a bridge (`3` in `3-4`) finds the bridge. As built the map is keyed by the label as the
    /// sidecar printed it, so `3` finds nothing and the verse prints empty.
    pub bridge_aware_lookup: bool,
    /// P5: a cross-chapter range covers every verse of the chapters between the two ends. As built it takes the tail of the
    /// first chapter and the head of the last, and silently skips any chapter in between.
    pub middle_chapters: bool,
    /// D34: the section headings that follow a verse stay out of the verse text. As built the sidecar nests them in the verse.
    pub headings_apart: bool,
    /// The paragraphs of a verse are joined by a space in a flat text (fixed). As built STET runs the stripped paragraph texts
    /// together with nothing between them (the skipped content test expects `"...for me,and his name"`).
    pub spaced_flat_text: bool,
    /// The text of a `\w` word (and of nothing else) is taken as written, with no space around it. As built the sidecar sets every
    /// `\w` word in spaces (`<span class="word-entry"> word </span>`): a `\w*` that is followed at once by `:` or `!` (French
    /// `\w nôtre|strong="G2257"\w*:`) comes out `nôtre :`, an apostrophe after a word `qu 'il`. See [`crate::source::for_compat`].
    pub tight_word_markup: bool,
    /// A footnote or cross reference leaves no gap in the text: `Pai\f + ...\f*.` reads `Pai.`. As built DOC's cleaning splits the
    /// verse at every note caller and joins the pieces with a line break, so the text reads `Pai .` (a space before the punctuation,
    /// which the cleaning's own `\s+([,;.])` never gets to remove). See [`crate::source::NOTE_GAP`].
    pub tight_notes: bool,
    /// A cross-chapter range ends each chapter at the last verse of the numbering scheme the Bible follows (kitchen's `canon`, found by `doc-scheme`: sniffed, or declared in its table).
    /// As built the last verse comes from DOC's English table `BOOK_CHAPTER_VERSES`, which is neither `eng` (Revelation 12 has 17 verses in it, 18 in `eng` and in every real Bible) nor
    /// `ulb` (Acts 19 has 41 and 2 Corinthians 13 has 14 in it, 40 and 13 in the English ULB), and is the same for every Bible.
    pub scheme_counts: bool,
    /// D1, D7 (captain 2026-12-12): a verse's number is the label **as the source wrote it** (`4a`, `7The`, `05`, `8,9`), the whole designator, and the text starts after it. As built the
    /// label is the leading number or range and the rest (a segment letter, the first word of a verse written without a space, a list's tail) is moved into the text: `[`VerseText::label`]`.
    pub label_as_written: bool,
    /// D6: a reference to `4` finds every verse the source writes with that number (`4a` and `4b`), each printed with its own label. As built the later one shadows the earlier.
    pub segments_together: bool,
}

/// The flag names, in declaration order, for the environment list and for reports.
pub const FLAG_NAMES: [&str; 9] = ["bridge_aware_lookup", "middle_chapters", "headings_apart", "spaced_flat_text", "tight_word_markup", "tight_notes", "scheme_counts", "label_as_written", "segments_together"];

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CompatError {
    #[error("unknown compat flag `{0}` (known: bridge_aware_lookup, middle_chapters, headings_apart, spaced_flat_text, tight_word_markup, tight_notes, scheme_counts, label_as_written, segments_together)")]
    UnknownFlag(String),
    #[error("`-{0}` switches a correction off, which is Python's behaviour: only a build with the Cargo feature `python-parity` (CI and tests) can do that")]
    OffNeedsPythonParity(String),
}

impl Compat {
    #[cfg(feature = "python-parity")]
    pub const fn as_built() -> Compat {
        Compat { bridge_aware_lookup: false, middle_chapters: false, headings_apart: false, spaced_flat_text: false, tight_word_markup: false, tight_notes: false, scheme_counts: false, label_as_written: false, segments_together: false }
    }
    pub const fn fixed() -> Compat {
        Compat { bridge_aware_lookup: true, middle_chapters: true, headings_apart: true, spaced_flat_text: true, tight_word_markup: true, tight_notes: true, scheme_counts: true, label_as_written: true, segments_together: true }
    }
    pub const fn from_mode(mode: Mode) -> Compat {
        match mode {
            #[cfg(feature = "python-parity")]
            Mode::AsBuilt => Compat::as_built(),
            Mode::Fixed => Compat::fixed(),
        }
    }

    /// Switch single flags on top of this set: a comma list of flag names turns them on, a name with a `-` in front turns it off
    /// (`DOC_STET_COMPAT=bridge_aware_lookup,-headings_apart`). Blank entries are ignored.
    pub fn with_overrides(mut self, list: &str) -> Result<Compat, CompatError> {
        for raw in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let (on, name) = match raw.strip_prefix('-') {
                Some(n) => (false, n),
                None => (true, raw),
            };
            #[cfg(not(feature = "python-parity"))]
            {
                if !on {
                    return Err(CompatError::OffNeedsPythonParity(name.to_string()));
                }
            }
            match name {
                "bridge_aware_lookup" => self.bridge_aware_lookup = on,
                "middle_chapters" => self.middle_chapters = on,
                "headings_apart" => self.headings_apart = on,
                "spaced_flat_text" => self.spaced_flat_text = on,
                "tight_word_markup" => self.tight_word_markup = on,
                "tight_notes" => self.tight_notes = on,
                "scheme_counts" => self.scheme_counts = on,
                "label_as_written" => self.label_as_written = on,
                "segments_together" => self.segments_together = on,
                other => return Err(CompatError::UnknownFlag(other.to_string())),
            }
        }
        Ok(self)
    }

    /// The mode's preset with the overrides of the environment variable `var` (`DOC_STET_COMPAT` or `DOC_PASSAGES_COMPAT`) on
    /// top. An unset or empty variable changes nothing.
    pub fn from_env(mode: Mode, var: &str) -> Result<Compat, CompatError> {
        let base = Compat::from_mode(mode);
        match std::env::var(var) {
            Ok(list) => base.with_overrides(&list),
            Err(_) => Ok(base),
        }
    }

    /// The flags that are on, for the findings file of a document and for the cache key of a mixed set.
    pub fn on(&self) -> Vec<&'static str> {
        let v = [self.bridge_aware_lookup, self.middle_chapters, self.headings_apart, self.spaced_flat_text, self.tight_word_markup, self.tight_notes, self.scheme_counts, self.label_as_written, self.segments_together];
        FLAG_NAMES.iter().zip(v).filter(|(_, on)| *on).map(|(n, _)| *n).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_and_overrides() {
        assert!(Compat::as_built().on().is_empty());
        assert_eq!(Compat::fixed().on().len(), FLAG_NAMES.len());
        let c = Compat::as_built().with_overrides(" bridge_aware_lookup , middle_chapters ").unwrap();
        assert_eq!(c.on(), vec!["bridge_aware_lookup", "middle_chapters"]);
        let c = Compat::fixed().with_overrides("-headings_apart").unwrap();
        assert!(!c.headings_apart && c.bridge_aware_lookup);
        assert_eq!(Compat::as_built().with_overrides("nope"), Err(CompatError::UnknownFlag("nope".into())));
        assert_eq!(Compat::from_mode(Mode::Fixed), Compat::fixed());
    }
}
