//! The compatibility flags of STET: the platform's `as_built`/`fixed` pattern (`doc_contract::Mode`), one boolean per register entry, a flag named for the
//! **fixed** behaviour it switches on. `Compat::as_built()` reproduces DOC's Python exactly (captain: STET exactly as DOC traditionally makes it); `fixed()`
//! switches every repair on; single flags are overridable by a list (`DOC_STET_MODE`, `DOC_STET_COMPAT`).
//!
//! The flag the captain asked to *see* before deciding was [`Compat::bullet_styles`] (a definition paragraph whose style name contains "Bullet" is a list item): he saw
//! the off and on samples for Gujarati and Indonesian (round 9) and found ON clearly better, so the default set has it on; it stays switchable (`-bullet_styles`).

use doc_contract::Mode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Compat {
    /// S1: every verse of a range or list is printed (as built only the last survives: the loop assigns instead of appending).
    pub accumulate_verses: bool,
    /// S2: the occurrence total counts references, like the running index (as built the total counts verses, the index references).
    pub badge_counts_references: bool,
    /// S3: a verse number inside a bridge (`3` in `3-4`) finds the bridge's text (as built it prints nothing).
    pub bridge_aware_lookup: bool,
    /// S4: the verse parts of a reference are trimmed and read as numbers (as built `" 5"` and `"05"` are kept as written and never found).
    pub lenient_verse_grammar: bool,
    /// S5: the tail of a reference may carry any `(...)` comment and a range (as built only `(*)` and `(**)` after `chapter:verse`, so any other reference
    /// keeps the source language's book name).
    pub localize_any_tail: bool,
    /// S6, the captain's switch: a definition paragraph whose style name contains "Bullet" (`STET Definition Bullet`, `List Bullet`) is a list item. As built
    /// only the style `List Paragraph` is, and every other style, "...Bullet" ones included, is read as a plain line.
    pub bullet_styles: bool,
    /// S7: a row with no word and no reference, and a leading row with neither reference nor bold list (a header), are not entries (as built they are).
    pub skip_suspect_rows: bool,
    /// S21: the words of an entry without Strong's numbers are joined with `, ` in the heading (as built `,`-less: `abc` for `a`, `b`, `c`).
    pub heading_separator: bool,
    /// D34: the section headings after a verse stay out of the verse text (as built the sidecar nests them in it). A verse-layer flag.
    pub headings_apart: bool,
    /// The paragraphs of a verse are joined by a space in the flat text (as built nothing between them). A verse-layer flag.
    pub spaced_flat_text: bool,
    /// The text of a `\w` word is taken as written, with no space around it (as built `nôtre :`). A source transform (verse layer).
    pub tight_word_markup: bool,
    /// A note leaves no gap in the text (as built `Pai .`). A source transform (verse layer).
    pub tight_notes: bool,
}

pub const FLAG_NAMES: [&str; 12] = [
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
];

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CompatError {
    #[error("unknown compat flag `{0}` (known: accumulate_verses, badge_counts_references, bridge_aware_lookup, lenient_verse_grammar, localize_any_tail, bullet_styles, skip_suspect_rows, heading_separator, headings_apart, spaced_flat_text, tight_word_markup, tight_notes)")]
    UnknownFlag(String),
    #[error("unknown mode `{0}` (known: as_built, fixed)")]
    UnknownMode(String),
}

impl Compat {
    pub const fn as_built() -> Compat {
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
        }
    }
    /// The set STET runs with when nothing says otherwise: DOC's Python plus **two decisions of the captain**: the text of a bridge under every member verse
    /// ([`Compat::bridge_aware_lookup`], round 8; Python prints nothing for a verse inside a bridge) and the bullet styles ([`Compat::bullet_styles`], round 9: a
    /// "...Bullet" paragraph is a list item and its typed leading bullet is stripped). Every other register entry stays as built. `as_built()` is still Python
    /// exactly, for the comparisons with it; `-bridge_aware_lookup,-bullet_styles` on this set is `as_built()`.
    pub const fn standard() -> Compat {
        let mut c = Compat::as_built();
        c.bridge_aware_lookup = true;
        c.bullet_styles = true;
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
        }
    }
    pub const fn from_mode(mode: Mode) -> Compat {
        match mode {
            Mode::AsBuilt => Compat::as_built(),
            Mode::Fixed => Compat::fixed(),
        }
    }

    fn flags(&self) -> [bool; 12] {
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
        ]
    }

    /// Switch single flags on top of this set: a comma list turns names on, a name with `-` in front turns it off (`bullet_styles,-heading_separator`).
    pub fn with_overrides(mut self, list: &str) -> Result<Compat, CompatError> {
        for raw in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let (on, name) = match raw.strip_prefix('-') {
                Some(n) => (false, n),
                None => (true, raw),
            };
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
                other => return Err(CompatError::UnknownFlag(other.to_string())),
            }
        }
        Ok(self)
    }

    /// `DOC_STET_MODE` (unset: [`Compat::standard`], DOC's Python plus the bridge text and the bullet styles; `as_built`: Python exactly; `fixed`: every repair) and `DOC_STET_COMPAT` (the individual flags on top of it).
    pub fn from_env() -> Result<Compat, CompatError> {
        Compat::from_values(std::env::var("DOC_STET_MODE").ok().as_deref(), std::env::var("DOC_STET_COMPAT").ok().as_deref())
    }

    /// [`Compat::from_env`] over given values (the environment is read in one place, so tests need not touch it). An empty value is no override (the compose
    /// files pass empty strings for an unset variable).
    pub fn from_values(mode: Option<&str>, flags: Option<&str>) -> Result<Compat, CompatError> {
        let base = match mode.map(str::trim).filter(|m| !m.is_empty()) {
            None => Compat::standard(),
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
        }
    }

    /// The flags that are on, in declaration order.
    pub fn on(&self) -> Vec<&'static str> {
        FLAG_NAMES.iter().zip(self.flags()).filter(|(_, on)| *on).map(|(n, _)| *n).collect()
    }

    /// How this set differs from `as_built()`: `+name` for a flag on that the preset has off. Empty for the default.
    pub fn differences_from_as_built(&self) -> Vec<String> {
        let base = Compat::as_built().flags();
        FLAG_NAMES.iter().zip(self.flags()).zip(base).filter(|((_, now), b)| now != b).map(|((n, now), _)| format!("{}{n}", if now { '+' } else { '-' })).collect()
    }
}

impl Default for Compat {
    fn default() -> Self {
        Compat::standard()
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
        assert_eq!(Compat::from_values(None, None), Ok(Compat::standard()), "nothing set: the default set (as built plus the bridge text)");
        assert_eq!(Compat::from_values(Some(""), Some("")), Ok(Compat::standard()), "the compose files pass empty strings for an unset variable");
        assert_eq!(Compat::from_values(Some("as_built"), None), Ok(Compat::as_built()), "as_built is Python exactly");
        assert_eq!(Compat::from_values(None, Some("-bridge_aware_lookup,-bullet_styles")), Ok(Compat::as_built()), "the default set less its two flags is Python exactly");
        assert_eq!(Compat::from_values(None, Some("-bullet_styles")).map(|c| c.on()), Ok(vec!["bridge_aware_lookup"]), "the bullet flag stays switchable");
        assert_eq!(Compat::from_values(Some("fixed"), None), Ok(Compat::fixed()));
        assert_eq!(Compat::from_values(Some("as_built"), Some("  ")), Ok(Compat::as_built()), "an empty list is no override");
        assert_eq!(Compat::standard().on(), vec!["bridge_aware_lookup", "bullet_styles"]);
        assert_eq!(Compat::default(), Compat::standard());
        assert!(Compat::standard().bullet_styles, "the bullet styles flag is on by default (the captain's call, round 9)");
        assert_eq!(Compat::from_values(Some(""), Some("bullet_styles")).map(|c| c.bullet_styles), Ok(true));
        assert_eq!(Compat::from_values(Some("loose"), None), Err(CompatError::UnknownMode("loose".into())));
        assert!(Compat::fixed().verse().bridge_aware_lookup && Compat::fixed().verse().spaced_flat_text && !Compat::fixed().verse().middle_chapters);
    }
}
