//! The compatibility flags of STET: the platform's `as_built`/`fixed` pattern (`doc_contract::Mode`), one boolean per register entry, a flag named for the
//! **fixed** behaviour it switches on. **The product runs [`Compat::product`]** (the captain's call: STET never drops, glues together or inserts source text, so
//! the six text flags are on, the bridge text and the bullet styles stay on, and, since the captain's call of 2026-12-10, the four reading flags
//! (`badge_counts_references`, `localize_any_tail`, `skip_suspect_rows`, `heading_separator`) are on too). `Compat::as_built()` reproduces
//! DOC's Python exactly and exists **only** in a build with the Cargo feature `python-parity` (the comparison with Python in CI and the tests; no product build has it,
//! captain 2026-12-08), as does [`Compat::parity`], Python plus the two earlier decisions (bridge text, bullet styles). A product build refuses `DOC_STET_MODE=as_built`
//! and a `-flag` in `DOC_STET_COMPAT` (switching a correction off is Python's behaviour); `fixed()` switches every repair on; flags may be switched on by a list
//! (`DOC_STET_COMPAT`). The set of flags Python has (`baseline`) stays, private, as the reference the cache key and the findings describe a set against.
//!
//! The flag the captain asked to *see* before deciding was [`Compat::bullet_styles`] (a definition paragraph whose style name contains "Bullet" is a list item): he saw
//! the off and on samples for Gujarati and Indonesian (round 9) and found ON clearly better, so the default set has it on; it stays switchable (`-bullet_styles`).

use doc_contract::Mode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Compat {
    /// S1: every verse of a range or list is printed (as built only the last survives: the loop assigns instead of appending).
    pub accumulate_verses: bool,
    /// S2: the occurrence total counts references, like the running index (as built the total counts verses, the index references), and the identity of a reference is
    /// its passage alone: the note marker `(*)`, `(**)`, `(***)` is not part of it, so `X` and `X (*)` count together (as built the marker is part of the key).
    pub badge_counts_references: bool,
    /// S3: a verse number inside a bridge (`3` in `3-4`) finds the bridge's text (as built it prints nothing).
    pub bridge_aware_lookup: bool,
    /// S4: the verse parts of a reference are trimmed and read as numbers (as built `" 5"` and `"05"` are kept as written and never found).
    pub lenient_verse_grammar: bool,
    /// S5: the note marker `(*)`, `(**)` or `(***)` at the end of a reference is taken off first and the passage that is left (one verse, a range or a list) is localised as it is without a marker, and the book
    /// name is the language's (as built only `(*)` and `(**)` after a single `chapter:verse`, so any other reference keeps the source language's book name). Any other
    /// tail is not a marker: that reference keeps the source's name, as before.
    pub localize_any_tail: bool,
    /// S6, the captain's switch: a definition paragraph whose style name contains "Bullet" (`STET Definition Bullet`, `List Bullet`) is a list item. As built
    /// only the style `List Paragraph` is, and every other style, "...Bullet" ones included, is read as a plain line.
    pub bullet_styles: bool,
    /// S7: a completely empty row is not an entry (skipped, an `info` finding with its row); a probable header row (the first row of a table with no reference in it)
    /// is kept as an entry and named by a `warning` finding (as built both are entries, silently).
    pub skip_suspect_rows: bool,
    /// S21: the words of an entry are joined with a comma and a space in the heading, with Strong's numbers or without (as built `a,b (G1)` with, `ab` without).
    pub heading_separator: bool,
    /// D34: the section headings after a verse stay out of the verse text (as built the sidecar nests them in it). A verse-layer flag.
    pub headings_apart: bool,
    /// The paragraphs of a verse are joined by a space in the flat text (as built nothing between them). A verse-layer flag.
    pub spaced_flat_text: bool,
    /// The text of a `\w` word is taken as written, with no space around it (as built `nôtre :`). A source transform (verse layer).
    pub tight_word_markup: bool,
    /// A note leaves no gap in the text (as built `Pai .`). A source transform (verse layer).
    pub tight_notes: bool,
    /// D5 (captain 2026-12-12): every verse of a cell is printed with its number, a superscript run of DOC's `VerseNumber` style, in both columns, a cell of one verse included (as built the cell
    /// is flat text with no number).
    pub verse_numbers_shown: bool,
    /// D1, D7, D9: the number is the found verse's own label as the source wrote it (`4a`, `7The`, `05`), the whole designator, and the text starts after it (as built the rest of the designator is the
    /// start of the text). Looking a verse up by its number is the same either way. A verse-layer flag.
    pub verse_label_as_written: bool,
    /// D6: a reference to `4` prints every verse the source writes with that number (`4a`, `4b`), each with its label (as built `4b` shadows `4a`). A verse-layer flag.
    pub segments_together: bool,
    /// D2: a bridge asked for by each of its members is printed once under its own label, without the note (as built, with `accumulate_verses`, its text is printed once per member); a bridge of
    /// which only some members were asked for is printed once with the note.
    pub bridge_printed_once: bool,
    /// D4: a verse the other column prints and this Bible does not have shows its number and a quiet note in the label language (`3 not in this Bible`); as built nothing marks the gap.
    pub missing_verse_note: bool,
    /// Captain, 2026-12-12: a note that sits inside one language's column is written in the language of that column: the notes of the source column (the bridge note, the quiet note of a missing
    /// verse, the line of a cell with no text) in the source language, those of the target column in the target language, and the notice for a language with no verse text in the language it
    /// names; the order is the column's own language, its parent, its approved related gateway, the first language (the source), English (`doc_l10n::Labeler::note_words`). As built every note is
    /// in the source language's words. The header, footer and column titles stay in the source language either way.
    pub note_language_in_context: bool,
}

pub const FLAG_NAMES: [&str; 18] = [
    "accumulate_verses",
    "badge_counts_references",
    "bridge_aware_lookup",
    "lenient_verse_grammar",
    "localize_any_tail",
    "bullet_styles",
    "skip_suspect_rows",
    "heading_separator",
    "headings_apart",
    "spaced_flat_text",
    "tight_word_markup",
    "tight_notes",
    "verse_numbers_shown",
    "verse_label_as_written",
    "segments_together",
    "bridge_printed_once",
    "missing_verse_note",
    "note_language_in_context",
];

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CompatError {
    #[error("unknown compat flag `{0}` (known: accumulate_verses, badge_counts_references, bridge_aware_lookup, lenient_verse_grammar, localize_any_tail, bullet_styles, skip_suspect_rows, heading_separator, headings_apart, spaced_flat_text, tight_word_markup, tight_notes, verse_numbers_shown, verse_label_as_written, segments_together, bridge_printed_once, missing_verse_note, note_language_in_context)")]
    UnknownFlag(String),
    #[error("unknown mode `{0}` (known: fixed; `as_built` exists only in a build with the Cargo feature `python-parity`)")]
    UnknownMode(String),
    #[error("`-{0}` switches a correction off, which is Python's behaviour: only a build with the Cargo feature `python-parity` (CI and tests) can do that")]
    OffNeedsPythonParity(String),
}

impl Compat {
    /// DOC's Python: the reference a set is described against (the cache key hashes the difference). Not a mode.
    const fn baseline() -> Compat {
        Compat {
            accumulate_verses: false,
            badge_counts_references: false,
            bridge_aware_lookup: false,
            lenient_verse_grammar: false,
            localize_any_tail: false,
            bullet_styles: false,
            skip_suspect_rows: false,
            heading_separator: false,
            headings_apart: false,
            spaced_flat_text: false,
            tight_word_markup: false,
            tight_notes: false,
            verse_numbers_shown: false,
            verse_label_as_written: false,
            segments_together: false,
            bridge_printed_once: false,
            missing_verse_note: false,
            note_language_in_context: false,
        }
    }
    /// Whether the text of DOC's Python is what this set produces (every text flag off: `as_built()`, `parity()`): the comparison with Python then also reads the book names its way.
    #[cfg(feature = "python-parity")]
    pub const fn python_text(&self) -> bool {
        !(self.accumulate_verses || self.lenient_verse_grammar || self.headings_apart || self.spaced_flat_text || self.tight_word_markup || self.tight_notes)
    }
    /// DOC's Python exactly: the comparison with it in CI and the tests (feature `python-parity`; a product build has no such set).
    #[cfg(feature = "python-parity")]
    pub const fn as_built() -> Compat {
        Compat::baseline()
    }
    /// DOC's Python plus **two decisions of the captain** (the oracle sets of the tests; feature `python-parity`): the text of a bridge under every member verse
    /// ([`Compat::bridge_aware_lookup`], round 8) and the bullet styles ([`Compat::bullet_styles`], round 9). Every other register entry stays as built.
    /// Before the captain's call on the text flags this was what STET ran with; now it is only the comparison set of the tests (`-bridge_aware_lookup,-bullet_styles`
    /// on it is `as_built()`).
    #[cfg(feature = "python-parity")]
    pub const fn parity() -> Compat {
        let mut c = Compat::baseline();
        c.bridge_aware_lookup = true;
        c.bullet_styles = true;
        c
    }
    /// The set STET runs with when nothing says otherwise (**the captain's call**: no source text dropped, glued together or inserted): [`Compat::parity`] plus the
    /// six text-affecting flags `accumulate_verses`, `spaced_flat_text`, `headings_apart`, `tight_word_markup`, `tight_notes` and `lenient_verse_grammar`.
    /// The four reading flags (`badge_counts_references`, `heading_separator`, `localize_any_tail`, `skip_suspect_rows`) are on too (the captain, 2026-12-10).
    pub const fn product() -> Compat {
        let mut c = Compat::baseline();
        c.bridge_aware_lookup = true;
        c.bullet_styles = true;
        c.accumulate_verses = true;
        c.spaced_flat_text = true;
        c.headings_apart = true;
        c.tight_word_markup = true;
        c.tight_notes = true;
        c.lenient_verse_grammar = true;
        c.badge_counts_references = true;
        c.localize_any_tail = true;
        c.skip_suspect_rows = true;
        c.heading_separator = true;
        c.verse_numbers_shown = true;
        c.verse_label_as_written = true;
        c.segments_together = true;
        c.bridge_printed_once = true;
        c.missing_verse_note = true;
        c.note_language_in_context = true;
        c
    }
    pub const fn fixed() -> Compat {
        Compat {
            accumulate_verses: true,
            badge_counts_references: true,
            bridge_aware_lookup: true,
            lenient_verse_grammar: true,
            localize_any_tail: true,
            bullet_styles: true,
            skip_suspect_rows: true,
            heading_separator: true,
            headings_apart: true,
            spaced_flat_text: true,
            tight_word_markup: true,
            tight_notes: true,
            verse_numbers_shown: true,
            verse_label_as_written: true,
            segments_together: true,
            bridge_printed_once: true,
            missing_verse_note: true,
            note_language_in_context: true,
        }
    }
    pub const fn from_mode(mode: Mode) -> Compat {
        match mode {
            #[cfg(feature = "python-parity")]
            Mode::AsBuilt => Compat::as_built(),
            Mode::Fixed => Compat::fixed(),
        }
    }

    fn flags(&self) -> [bool; 18] {
        [
            self.accumulate_verses,
            self.badge_counts_references,
            self.bridge_aware_lookup,
            self.lenient_verse_grammar,
            self.localize_any_tail,
            self.bullet_styles,
            self.skip_suspect_rows,
            self.heading_separator,
            self.headings_apart,
            self.spaced_flat_text,
            self.tight_word_markup,
            self.tight_notes,
            self.verse_numbers_shown,
            self.verse_label_as_written,
            self.segments_together,
            self.bridge_printed_once,
            self.missing_verse_note,
            self.note_language_in_context,
        ]
    }

    /// Switch single flags on top of this set: a comma list turns names on, a name with `-` in front turns it off (`bullet_styles,-heading_separator`).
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
                "accumulate_verses" => self.accumulate_verses = on,
                "badge_counts_references" => self.badge_counts_references = on,
                "bridge_aware_lookup" => self.bridge_aware_lookup = on,
                "lenient_verse_grammar" => self.lenient_verse_grammar = on,
                "localize_any_tail" => self.localize_any_tail = on,
                "bullet_styles" => self.bullet_styles = on,
                "skip_suspect_rows" => self.skip_suspect_rows = on,
                "heading_separator" => self.heading_separator = on,
                "headings_apart" => self.headings_apart = on,
                "spaced_flat_text" => self.spaced_flat_text = on,
                "tight_word_markup" => self.tight_word_markup = on,
                "tight_notes" => self.tight_notes = on,
                "verse_numbers_shown" => self.verse_numbers_shown = on,
                "verse_label_as_written" => self.verse_label_as_written = on,
                "segments_together" => self.segments_together = on,
                "bridge_printed_once" => self.bridge_printed_once = on,
                "missing_verse_note" => self.missing_verse_note = on,
                "note_language_in_context" => self.note_language_in_context = on,
                other => return Err(CompatError::UnknownFlag(other.to_string())),
            }
        }
        Ok(self)
    }

    /// `DOC_STET_MODE` (unset: [`Compat::product`], the captain's set; `fixed`: every repair; `as_built`, Python exactly, only in a `python-parity` build) and `DOC_STET_COMPAT` (the
    /// individual flags on top of it; a `-flag` only in a `python-parity` build).
    pub fn from_env() -> Result<Compat, CompatError> {
        Compat::from_values(std::env::var("DOC_STET_MODE").ok().as_deref(), std::env::var("DOC_STET_COMPAT").ok().as_deref())
    }

    /// [`Compat::from_env`] over given values (the environment is read in one place, so tests need not touch it). An empty value is no override (the compose
    /// files pass empty strings for an unset variable).
    pub fn from_values(mode: Option<&str>, flags: Option<&str>) -> Result<Compat, CompatError> {
        let base = match mode.map(str::trim).filter(|m| !m.is_empty()) {
            None => Compat::product(),
            #[cfg(feature = "python-parity")]
            Some(m) if m.eq_ignore_ascii_case("as_built") => Compat::as_built(),
            Some(m) if m.eq_ignore_ascii_case("fixed") => Compat::fixed(),
            Some(other) => return Err(CompatError::UnknownMode(other.to_string())),
        };
        match flags.map(str::trim).filter(|f| !f.is_empty()) {
            Some(list) => base.with_overrides(list),
            None => Ok(base),
        }
    }

    /// The verse layer's view of this set (`doc-verse`).
    pub const fn verse(&self) -> doc_verse::Compat {
        doc_verse::Compat {
            bridge_aware_lookup: self.bridge_aware_lookup,
            middle_chapters: false,
            headings_apart: self.headings_apart,
            spaced_flat_text: self.spaced_flat_text,
            tight_word_markup: self.tight_word_markup,
            tight_notes: self.tight_notes,
            // STET reads no verse counts (it has no cross-chapter range)
            scheme_counts: false,
            label_as_written: self.verse_label_as_written,
            segments_together: self.segments_together,
        }
    }

    /// The flags that are on, in declaration order.
    pub fn on(&self) -> Vec<&'static str> {
        FLAG_NAMES.iter().zip(self.flags()).filter(|(_, on)| *on).map(|(n, _)| *n).collect()
    }

    /// How this set differs from Python's (`baseline`): `+name` for a flag on that the preset has off. Empty for Python's own.
    pub fn differences_from_as_built(&self) -> Vec<String> {
        let base = Compat::baseline().flags();
        FLAG_NAMES.iter().zip(self.flags()).zip(base).filter(|((_, now), b)| now != b).map(|((n, now), _)| format!("{}{n}", if now { '+' } else { '-' })).collect()
    }
}

impl Default for Compat {
    /// The product's set ([`Compat::product`]).
    fn default() -> Self {
        Compat::product()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_overrides_and_differences() {
        assert!(Compat::as_built().on().is_empty(), "as built is Python");
        assert_eq!(Compat::fixed().on().len(), FLAG_NAMES.len());
        assert!(Compat::as_built().differences_from_as_built().is_empty());
        let c = Compat::as_built().with_overrides("bullet_styles").unwrap_or_default();
        assert_eq!(c.differences_from_as_built(), vec!["+bullet_styles"]);
        assert!(c.bullet_styles && !c.accumulate_verses);
        let c = Compat::fixed().with_overrides("-bullet_styles, -heading_separator").unwrap_or_default();
        assert!(!c.bullet_styles && !c.heading_separator && c.accumulate_verses);
        assert_eq!(Compat::as_built().with_overrides("nope"), Err(CompatError::UnknownFlag("nope".into())));
    }

    #[test]
    fn mode_and_flags_from_values() {
        assert_eq!(Compat::from_values(None, None), Ok(Compat::product()), "nothing set: the product's set");
        assert_eq!(Compat::from_values(Some(""), Some("")), Ok(Compat::product()), "the compose files pass empty strings for an unset variable");
        assert_eq!(Compat::from_values(Some("as_built"), None), Ok(Compat::as_built()), "as_built is Python exactly, reachable by name");
        assert_eq!(Compat::from_values(Some("as_built"), Some("bridge_aware_lookup,bullet_styles")), Ok(Compat::parity()));
        assert_eq!(Compat::from_values(Some("fixed"), None), Ok(Compat::fixed()));
        assert_eq!(Compat::from_values(Some("as_built"), Some("  ")), Ok(Compat::as_built()), "an empty list is no override");
        assert_eq!(Compat::default(), Compat::product());
        assert_eq!(Compat::parity().on(), vec!["bridge_aware_lookup", "bullet_styles"]);
        assert!(Compat::product().bullet_styles, "the bullet styles flag stays on (the captain's call, round 9)");
        assert_eq!(Compat::from_values(Some(""), Some("-bullet_styles")).map(|c| c.bullet_styles), Ok(false), "the bullet flag stays switchable");
        assert_eq!(Compat::from_values(Some("loose"), None), Err(CompatError::UnknownMode("loose".into())));
        assert!(Compat::fixed().verse().bridge_aware_lookup && Compat::fixed().verse().spaced_flat_text && !Compat::fixed().verse().middle_chapters);
    }

    /// The product default has all twelve flags on: the six text flags, the two earlier decisions and the four reading flags (S2, S5, S7, S21; the captain, 2026-12-10).
    #[test]
    fn the_product_default_has_every_flag_on_one_by_one() {
        let c = Compat::from_values(None, None).unwrap();
        assert!(c.accumulate_verses && c.spaced_flat_text && c.headings_apart && c.tight_word_markup && c.tight_notes && c.lenient_verse_grammar);
        assert!(c.bridge_aware_lookup && c.bullet_styles, "the two earlier decisions stay on");
        assert!(c.badge_counts_references && c.heading_separator && c.localize_any_tail && c.skip_suspect_rows, "the four reading flags are on since 2026-12-10");
        assert_eq!(c.on().len(), FLAG_NAMES.len());
        let v = c.verse();
        assert!(v.headings_apart && v.spaced_flat_text && v.tight_word_markup && v.tight_notes && v.bridge_aware_lookup);
        for flag in FLAG_NAMES {
            let off = Compat::from_values(None, Some(format!("-{flag}").as_str()));
            #[cfg(feature = "python-parity")]
            {
                let off = off.unwrap();
                assert!(!off.on().contains(&flag), "-{flag} switches it off by name");
                assert_eq!(off.on().len(), FLAG_NAMES.len() - 1, "-{flag}: only that flag changes");
            }
            #[cfg(not(feature = "python-parity"))]
            assert_eq!(off, Err(CompatError::OffNeedsPythonParity(flag.to_string())), "a product build cannot switch a correction off");
        }
    }
}
