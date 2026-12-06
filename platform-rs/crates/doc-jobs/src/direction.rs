//! The direction of a heart language's content: the language API's `direction` plus a reviewed override file (decision G6 of the right-to-left plan).
//!
//! The API's flag is wrong for some languages (the plan's example: Western Persian, `pes`, is flagged left to right), and a part that is flagged left to right when its
//! text is Arabic script lays the verses out from the wrong edge in Word and PDF. `catalog/direction_overrides.json` lists the languages a reviewer has corrected, with the
//! language's own name as the evidence; [`content_direction`] reads it. A language that is not in the file is the API's, so the output of every other language is what it was.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use doc_model::model::Direction;
use serde::Deserialize;

/// The override file's text (`catalog/direction_overrides.json`).
pub const OVERRIDES_JSON: &str = include_str!("../catalog/direction_overrides.json");

/// One reviewed entry.
#[derive(Clone, Debug, Deserialize)]
pub struct Override {
    /// `ltr` or `rtl`.
    pub direction: String,
    /// The language's own name (the evidence the test reads).
    pub national_name: String,
    /// Why.
    pub reason: String,
}

#[derive(Deserialize)]
struct File {
    overrides: BTreeMap<String, Override>,
}

/// The reviewed overrides, by lower-case language code.
pub fn overrides() -> &'static BTreeMap<String, Override> {
    static CELL: OnceLock<BTreeMap<String, Override>> = OnceLock::new();
    CELL.get_or_init(|| serde_json::from_str::<File>(OVERRIDES_JSON).map(|f| f.overrides).unwrap_or_default())
}

/// The entry for a language tag, if one applies: the tag itself, then its parents (`pes-IR` reads `pes`), lower-case. A tag with a script subtag (four letters: `pes-Latn`,
/// `ur-Deva`) has none: the override is for the language in its usual script, and a text in another script is the API's to say.
pub fn override_for(tag: &str) -> Option<&'static Override> {
    let lower = tag.trim().to_ascii_lowercase().replace('_', "-");
    let parts: Vec<&str> = lower.split('-').collect();
    if parts.iter().skip(1).any(|p| p.len() == 4 && p.chars().all(|c| c.is_ascii_alphabetic())) {
        return None;
    }
    (1..=parts.len()).rev().find_map(|n| overrides().get(&parts[..n].join("-")))
}

/// The direction of the content of language `code`: the reviewed override if there is one, else the API's `direction` (`rtl` in any case; anything else is left to right).
pub fn content_direction(code: &str, api: &str) -> Direction {
    let from = |s: &str| if s.trim().eq_ignore_ascii_case("rtl") { Direction::Rtl } else { Direction::Ltr };
    match override_for(code) {
        Some(o) => from(&o.direction),
        None => from(api),
    }
}
