//! The compatibility flags of Passages: the platform's `as_built`/`fixed` pattern (`doc_contract::Mode`), one boolean per register entry, a flag named
//! for the **fixed** behaviour it switches on. **The product runs `Compat::fixed()`** (the captain's call: the platform never drops, reorders, glues together or
//! inserts source text; `DOC_PASSAGES_MODE` unset is `fixed`). `Compat::as_built()` reproduces DOC's Python (flags off) except for the two things the captain
//! decided to change in both modes. It exists **only** in a build with the Cargo feature `python-parity` (the comparison with Python in CI and the tests; no product
//! build has it, captain 2026-12-08): a product build refuses `DOC_PASSAGES_MODE=as_built`, and refuses a `-flag` in `DOC_PASSAGES_COMPAT`, because switching a
//! correction off is Python's behaviour. The set of flags Python has (`baseline`) stays, private, as the reference the cache key and the findings describe a set against:
//!
//! * **Pairing** (register P1): the two languages' passages are paired by the identity of the reference, never by position, so lists of unequal length
//!   or in a different order cannot drop or misalign a passage. This is not a flag: there is no mode in which Passages pairs by position.
//! * **Bridges** (P4, [`Compat::bridge_text_under_each_member`]): a verse that a resource writes inside a bridge (`19-20`) shows the bridge's text under
//!   every member, with a note. A named flag, **on in both presets**; switching it off (`-bridge_text_under_each_member`) restores Python's empty cell,
//!   and the finding `bridged_verse_empty` says so.

use doc_contract::Mode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Compat {
    /// P5: a cross-chapter range covers the chapters between its ends (as built they are skipped).
    pub middle_chapters: bool,
    /// D34: the section headings after a verse stay out of the verse (as built they are nested in it).
    pub headings_apart: bool,
    /// The text of a `\w` word is taken as written, with no space around it (as built the sidecar's habit: `nôtre :`). A source transform.
    pub tight_word_markup: bool,
    /// A note leaves no gap in the text (as built it reads `Pai .`). A source transform.
    pub tight_notes: bool,
    /// P12: the verse-list preset sorts verses by number (as built as strings: 19 before 2).
    pub numeric_verse_sort: bool,
    /// P4, captain's option (a): a bridged verse shows the bridge's text under each member with a note. On in both presets.
    pub bridge_text_under_each_member: bool,
    /// A cross-chapter range ends each chapter at the last verse of the numbering scheme the language's Bible follows (kitchen's `canon`, found by sniffing the Bible or from the declared
    /// table); as built, at the last verse of DOC's English table (`BOOK_CHAPTER_VERSES`), which is the same for every Bible and wrong in three chapters.
    pub scheme_verse_counts: bool,
    /// D1, D7, D9 (captain 2026-12-12): a verse's number is the **found** verse's own label as the source wrote it (`4a`, `7The`, `05`, `8,9`), its whole designator, and the text starts after
    /// it. As built the number is the one the reference asked for and the rest of the designator is the start of the text. Looking a verse up by its number is the same either way.
    pub verse_label_as_written: bool,
    /// D6: a reference to `4` prints every verse the source writes with that number (`4a`, `4b`), each with its label. As built `4b` shadows `4a`.
    pub segments_together: bool,
    /// D2: a bridge whose members were all asked for is printed once under its own label, without the note (as built its text is printed once per member, with the note each time); a bridge
    /// of which only some members were asked for is printed once, with the note.
    pub bridge_printed_once: bool,
    /// D3: the first verse of a new chapter in a cell that crosses chapters shows `chapter:verse` (`4:1`) in its raised number. As built it shows the verse alone, which looks like verse 1 of the first chapter.
    pub cross_chapter_number: bool,
    /// D4: a verse the other language's cell prints and this Bible does not have shows its number and a quiet note in the language of the cell (`3 not in this Bible`); as built nothing marks the gap.
    pub missing_verse_note: bool,
    /// R2, R3: the note of a bridge, like the note of a missing verse, stands on a line of its own after the verse text (as built it follows the text in the same line, which a right-to-left
    /// cell draws on the wrong side).
    pub notes_own_line: bool,
    /// Captain, 2026-12-12: a note that sits inside one language's column is written in the language of that column (the bridge note, the quiet note of a missing verse, the line of a passage with no
    /// text, the notice for a language with no verse text): the column's own language, its parent, its approved related gateway, the document's first language, English (`doc_l10n::Labeler::note_words`).
    /// As built every note is in the label language of the first column's set (the notice and the notes read outside the label group) or of its own column's set (the bridge note). The
    /// document-wide words (title, header, footer) stay in the first language's labels either way.
    pub note_language_in_context: bool,
}

pub const FLAG_NAMES: [&str; 14] = [
    "middle_chapters",
    "headings_apart",
    "tight_word_markup",
    "tight_notes",
    "numeric_verse_sort",
    "bridge_text_under_each_member",
    "scheme_verse_counts",
    "verse_label_as_written",
    "segments_together",
    "bridge_printed_once",
    "cross_chapter_number",
    "missing_verse_note",
    "notes_own_line",
    "note_language_in_context",
];

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CompatError {
    #[error("unknown compat flag `{0}` (known: middle_chapters, headings_apart, tight_word_markup, tight_notes, numeric_verse_sort, bridge_text_under_each_member, scheme_verse_counts, verse_label_as_written, segments_together, bridge_printed_once, cross_chapter_number, missing_verse_note, notes_own_line, note_language_in_context)")]
    UnknownFlag(String),
    #[error("unknown mode `{0}` (known: fixed; `as_built` exists only in a build with the Cargo feature `python-parity`)")]
    UnknownMode(String),
    #[error("`-{0}` switches a correction off, which is Python's behaviour: only a build with the Cargo feature `python-parity` (CI and tests) can do that")]
    OffNeedsPythonParity(String),
}

impl Compat {
    /// DOC's Python (but for the two decisions made in both modes): the reference a set is described against (the cache key hashes the difference). Not a mode.
    pub(crate) const fn baseline() -> Compat {
        Compat { middle_chapters: false, headings_apart: false, tight_word_markup: false, tight_notes: false, numeric_verse_sort: false, bridge_text_under_each_member: true, scheme_verse_counts: false, verse_label_as_written: false, segments_together: false, bridge_printed_once: false, cross_chapter_number: false, missing_verse_note: false, notes_own_line: false, note_language_in_context: false }
    }
    /// DOC's Python: the comparison with it in CI and the tests (feature `python-parity`; a product build has no such set).
    #[cfg(feature = "python-parity")]
    pub const fn as_built() -> Compat {
        Compat::baseline()
    }
    pub const fn fixed() -> Compat {
        Compat { middle_chapters: true, headings_apart: true, tight_word_markup: true, tight_notes: true, numeric_verse_sort: true, bridge_text_under_each_member: true, scheme_verse_counts: true, verse_label_as_written: true, segments_together: true, bridge_printed_once: true, cross_chapter_number: true, missing_verse_note: true, notes_own_line: true, note_language_in_context: true }
    }
    pub const fn from_mode(mode: Mode) -> Compat {
        match mode {
            #[cfg(feature = "python-parity")]
            Mode::AsBuilt => Compat::as_built(),
            Mode::Fixed => Compat::fixed(),
        }
    }

    fn flags(&self) -> [bool; 14] {
        [
            self.middle_chapters,
            self.headings_apart,
            self.tight_word_markup,
            self.tight_notes,
            self.numeric_verse_sort,
            self.bridge_text_under_each_member,
            self.scheme_verse_counts,
            self.verse_label_as_written,
            self.segments_together,
            self.bridge_printed_once,
            self.cross_chapter_number,
            self.missing_verse_note,
            self.notes_own_line,
            self.note_language_in_context,
        ]
    }

    /// Switch single flags on top of this set: a comma list turns names on, a name with `-` in front turns it off (`middle_chapters,-bridge_text_under_each_member`).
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
                "middle_chapters" => self.middle_chapters = on,
                "headings_apart" => self.headings_apart = on,
                "tight_word_markup" => self.tight_word_markup = on,
                "tight_notes" => self.tight_notes = on,
                "numeric_verse_sort" => self.numeric_verse_sort = on,
                "bridge_text_under_each_member" => self.bridge_text_under_each_member = on,
                "scheme_verse_counts" => self.scheme_verse_counts = on,
                "verse_label_as_written" => self.verse_label_as_written = on,
                "segments_together" => self.segments_together = on,
                "bridge_printed_once" => self.bridge_printed_once = on,
                "cross_chapter_number" => self.cross_chapter_number = on,
                "missing_verse_note" => self.missing_verse_note = on,
                "notes_own_line" => self.notes_own_line = on,
                "note_language_in_context" => self.note_language_in_context = on,
                other => return Err(CompatError::UnknownFlag(other.to_string())),
            }
        }
        Ok(self)
    }

    /// `DOC_PASSAGES_MODE` (`fixed` when unset: the captain's call; `as_built`, DOC's Python for the comparison with it, only in a `python-parity` build) and
    /// `DOC_PASSAGES_COMPAT` (the individual flags on top of it; a `-flag` only in a `python-parity` build).
    pub fn from_env() -> Result<Compat, CompatError> {
        Compat::from_values(std::env::var("DOC_PASSAGES_MODE").ok().as_deref(), std::env::var("DOC_PASSAGES_COMPAT").ok().as_deref())
    }

    /// [`Compat::from_env`] over given values (the environment is read in one place, so tests need not touch it).
    pub fn from_values(mode: Option<&str>, flags: Option<&str>) -> Result<Compat, CompatError> {
        let base = match mode.map(str::trim).filter(|m| !m.is_empty()) {
            None => Compat::fixed(),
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

    /// The verse layer's view of this set (`doc-verse`): the bridge-aware lookup is the bridge flag.
    pub const fn verse(&self) -> doc_verse::Compat {
        doc_verse::Compat {
            bridge_aware_lookup: self.bridge_text_under_each_member,
            middle_chapters: self.middle_chapters,
            headings_apart: self.headings_apart,
            spaced_flat_text: false,
            tight_word_markup: self.tight_word_markup,
            tight_notes: self.tight_notes,
            scheme_counts: self.scheme_verse_counts,
            label_as_written: self.verse_label_as_written,
            segments_together: self.segments_together,
        }
    }

    /// The flags that are on, in declaration order.
    pub fn on(&self) -> Vec<&'static str> {
        FLAG_NAMES.iter().zip(self.flags()).filter(|(_, on)| *on).map(|(n, _)| *n).collect()
    }

    /// How this set differs from Python's (`baseline`): `+name` for a flag on that the preset has off, `-name` for one off that it has on. Empty for the default.
    pub fn differences_from_as_built(&self) -> Vec<String> {
        let base = Compat::baseline().flags();
        FLAG_NAMES.iter().zip(self.flags()).zip(base).filter(|((_, now), b)| now != b).map(|((n, now), _)| format!("{}{n}", if now { '+' } else { '-' })).collect()
    }
}

impl Default for Compat {
    /// The product's set: every correction on.
    fn default() -> Self {
        Compat::fixed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_overrides_and_differences() {
        assert_eq!(Compat::as_built().on(), vec!["bridge_text_under_each_member"], "the bridge rule is on in both presets");
        assert_eq!(Compat::fixed().on().len(), FLAG_NAMES.len());
        assert!(Compat::as_built().differences_from_as_built().is_empty());
        assert_eq!(
            Compat::fixed().differences_from_as_built(),
            vec![
                "+middle_chapters",
                "+headings_apart",
                "+tight_word_markup",
                "+tight_notes",
                "+numeric_verse_sort",
                "+scheme_verse_counts",
                "+verse_label_as_written",
                "+segments_together",
                "+bridge_printed_once",
                "+cross_chapter_number",
                "+missing_verse_note",
                "+notes_own_line",
                "+note_language_in_context"
            ]
        );
        let c = Compat::as_built().with_overrides("middle_chapters, -bridge_text_under_each_member").unwrap();
        assert_eq!(c.differences_from_as_built(), vec!["+middle_chapters", "-bridge_text_under_each_member"]);
        assert_eq!(Compat::as_built().with_overrides("nope"), Err(CompatError::UnknownFlag("nope".into())));
    }

    /// The six corrections of the product default, one by one: each is on when nothing is set, and each can be switched off by name (the comparison with Python).
    #[test]
    fn every_text_flag_is_on_in_the_product_default() {
        let c = Compat::from_values(None, None).unwrap();
        assert!(c.middle_chapters && c.headings_apart && c.tight_word_markup && c.tight_notes && c.numeric_verse_sort && c.bridge_text_under_each_member && c.scheme_verse_counts && c.verse_label_as_written && c.segments_together && c.bridge_printed_once && c.cross_chapter_number && c.missing_verse_note && c.notes_own_line && c.note_language_in_context);
        let v = c.verse();
        assert!(v.middle_chapters && v.headings_apart && v.tight_word_markup && v.tight_notes && v.bridge_aware_lookup && v.scheme_counts);
        for flag in ["middle_chapters", "headings_apart", "tight_word_markup", "tight_notes", "numeric_verse_sort", "scheme_verse_counts"] {
            let off = Compat::from_values(None, Some(format!("-{flag}").as_str())).unwrap();
            assert_eq!(off.differences_from_as_built().len(), 12, "-{flag}: only that flag is off");
            assert!(!off.on().contains(&flag));
        }
    }

    #[test]
    fn mode_and_flags_from_values() {
        assert_eq!(Compat::from_values(None, None), Ok(Compat::fixed()), "nothing set: the product's set, every correction on");
        assert_eq!(Compat::from_values(Some(""), Some("")), Ok(Compat::fixed()), "the compose files pass empty strings for an unset variable");
        assert_eq!(Compat::default(), Compat::fixed());
        assert_eq!(Compat::from_values(Some("fixed"), None), Ok(Compat::fixed()));
        assert_eq!(Compat::from_values(Some("as_built"), None), Ok(Compat::as_built()), "Python's set stays reachable, by name");
        assert_eq!(Compat::from_values(Some("as_built"), Some("-bridge_text_under_each_member")).map(|c| c.on().len()), Ok(0), "the comparison with Python pins as_built less the bridge flag");
        assert_eq!(Compat::from_values(Some("as_built"), Some("  ")), Ok(Compat::as_built()), "an empty flag list (the compose default) is no override");
        assert_eq!(Compat::from_values(Some(" As_Built "), Some("numeric_verse_sort")).map(|c| c.numeric_verse_sort), Ok(true));
        assert_eq!(Compat::from_values(Some("loose"), None), Err(CompatError::UnknownMode("loose".into())));
        assert!(Compat::fixed().verse().bridge_aware_lookup && !Compat::fixed().verse().spaced_flat_text);
    }
}
