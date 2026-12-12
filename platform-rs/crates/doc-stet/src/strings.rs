//! STET's strings for its 13 languages (`stet/domain/strings.py`), generated into [`crate::strings_gen`] by `ci/gen_stet_tables.py` (a drift check runs in CI).
//!
//! **Where a document's words come from** (stage 3 of the localization): [`labels_for`] reads them from the catalog through the labeler: the exact tag, its parent, the
//! approved related gateway language, English; only approved text; the header, footer and column titles as one set (`doc_l10n::Group::Stet`). The twelve
//! languages' approved text is in `doc-l10n/catalog/<lang>.json`, and a test holds it equal, word for word, to the generated table below, so the bytes of a STET document
//! did not change. The generated table stays as the record of DOC's Python (the CI drift check) and for that equality; no document reads it.

use doc_l10n::{Group, LabelSet, Labeler, Message};

use crate::strings_gen::STET_STRINGS;

/// One language's strings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strings {
    pub header: &'static str,
    pub footer: &'static str,
    /// Python's `strftime` format of the language, kept as the record of DOC's Python (`ci/gen_stet_tables.py` drift check): **no document reads it**, the footer's time is
    /// ISO in every language.
    pub date_format: &'static str,
    /// `[Source Reference, Target Reference, Status, OK]`.
    pub columns: [&'static str; 4],
    /// The note a bridged cell carries, with `{}` where the bridge's label goes ("Text of the bridge {}."); not Python's (it has no note), in the language's own words.
    pub bridge_note: &'static str,
}

/// The bridge note of each language (round 10: a cell whose text is a bridge's says so). `{}` is the label, such as `19-20`. Translations are the worker's; a native reader
/// should confirm them (the report says so).
pub static BRIDGE_NOTES: [(&str, &str); 13] = [
    ("bg", "\u{422}\u{435}\u{43a}\u{441}\u{442} \u{43d}\u{430} \u{43e}\u{431}\u{435}\u{434}\u{438}\u{43d}\u{435}\u{43d}\u{438}\u{442}\u{435} \u{441}\u{442}\u{438}\u{445}\u{43e}\u{432}\u{435} {}."),
    ("ceb", "Teksto sa gihiusa nga bersikulo {}."),
    ("en", "Text of the bridge {}."),
    ("es-419", "Texto de los vers\u{ed}culos unidos {}."),
    ("fr", "Texte des versets joints {}."),
    ("gu", "\u{0ab8}\u{0a82}\u{0aaf}\u{0ac1}\u{0a95}\u{0acd}\u{0aa4} \u{0a95}\u{0ab2}\u{0aae}\u{0acb}\u{0aa8}\u{0acb} \u{0aaa}\u{0abe}\u{0aa0} {}."),
    ("id", "Teks ayat gabungan {}."),
    ("pt-br", "Texto dos vers\u{ed}culos unidos {}."),
    ("ru", "\u{422}\u{435}\u{43a}\u{441}\u{442} \u{43e}\u{431}\u{44a}\u{435}\u{434}\u{438}\u{43d}\u{451}\u{43d}\u{43d}\u{44b}\u{445} \u{441}\u{442}\u{438}\u{445}\u{43e}\u{432} {}."),
    ("sw", "Maandishi ya mistari iliyounganishwa {}."),
    ("tl", "Teksto ng pinagsamang talata {}."),
    ("tpi", "Tok bilong ol vas i stap wantaim {}."),
    ("vi", "N\u{1ed9}i dung c\u{1ee7}a c\u{e1}c c\u{e2}u g\u{1ed9}p {}."),
];

/// DOC's `KeyError` for a language STET has no strings for.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("KeyError: STET has no strings for the language `{0}`")]
pub struct StringsError(pub String);

/// The English strings, read from the catalog (`stet_*`, `common_bridge_note`); the unit test below holds them equal to the English row of the generated table.
fn english() -> Strings {
    Strings {
        header: doc_l10n::text("stet_header"),
        footer: doc_l10n::text("stet_footer"),
        date_format: STET_STRINGS.iter().find(|(l, ..)| *l == "en").map_or("", |(_, _, _, d, _)| d),
        columns: [
            doc_l10n::text("stet_column_source_reference"),
            doc_l10n::text("stet_column_target_reference"),
            doc_l10n::text("stet_column_status"),
            doc_l10n::text("stet_column_ok"),
        ],
        bridge_note: doc_l10n::bridge_note_template(),
    }
}

/// The strings of a language. English is read from the catalog. The other twelve languages' bytes still come from the generated table and [`BRIDGE_NOTES`], as built:
/// their header, footer and column titles are approved in the catalog and a test holds the catalog equal to the table; the bridge notes are drafts (not read).
pub fn strings_for(lang: &str) -> Result<Strings, StringsError> {
    if lang == "en" {
        return Ok(english());
    }
    STET_STRINGS
        .iter()
        .find(|(l, ..)| *l == lang)
        .map(|(l, header, footer, date_format, columns)| Strings { header, footer, date_format, columns: *columns, bridge_note: BRIDGE_NOTES.iter().find(|(n, _)| n == l).map_or(doc_l10n::bridge_note_template(), |(_, t)| t) })
        .ok_or_else(|| StringsError(lang.to_string()))
}

/// The words of one STET document, from the catalog. (The time of the footer is not a word: it is ISO in every language, `doc_l10n::iso_timestamp`.)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StetLabels {
    pub header: String,
    pub footer: String,
    /// `[Source Reference, Target Reference, Status, OK]`.
    pub columns: [String; 4],
    /// The note a bridged cell carries, `{}` where the bridge's label goes.
    pub bridge_note: String,
    /// The line under the reference of a passage whose cell has no text ("No text is available for this passage."), in the label language.
    pub no_passage_note: String,
    /// The notice a document carries under its header for a language with no verse text, `{}` where the language's name goes.
    pub no_verse_note: String,
    /// The quiet note after the number of a verse the other column has and this Bible does not ("not in this Bible"), in the label language.
    pub missing_note: String,
    /// The label set the header, footer and columns were read from: the language that answered, the chain step, the catalog version.
    pub set: LabelSet,
}

/// The language whose labels a STET document is written in: **the source language** (`lang0`), as STET has always had it (captain, round 13: tentative). This is the one
/// switch: to make STET follow the target language, return `lang1_code` here.
pub fn label_language(req: &crate::model::StetRequest) -> &str {
    &req.lang0_code
}

/// The bridge note the twelve languages have always had ([`BRIDGE_NOTES`]), as an ICU message with `{label}`, for the language `lang` (lower case): what the shared note resolver
/// ([`doc_l10n::Labeler::note_words`]) reads after a language's approved text and before a machine draft. None of the notes holds an apostrophe or a brace but its `{}`.
pub fn bridge_legacy(lang: &str) -> Option<String> {
    BRIDGE_NOTES.iter().find(|(l, _)| *l == lang).map(|(_, t)| t.replace("{}", "{label}"))
}

/// The notes of a STET document, each in the language of the column it sits in (`note_language_in_context`): the source column's in the source language, the target column's in the
/// target language, by the order of [`doc_l10n::Labeler::note_words`] with the document's first language ([`label_language`], the source) and English after the column's own.
///
/// **The bridge note of the source column** keeps the wording the twelve languages have always had ([`bridge_legacy`], today's bytes: read after approved text and before a draft). The
/// target column does not read that table: its wording is a draft in the catalog's own words ("still a draft ... nothing includes"), so it is read, like every unapproved text, only under the
/// approval switch `draft` (from the catalog's draft) and not as the source column's old words under `required`.
pub fn document_notes(labeler: &Labeler, req: &crate::model::StetRequest) -> doc_l10n::DocumentNotes {
    let first = label_language(req);
    let legacy = |lang: &str| bridge_legacy(lang);
    doc_l10n::DocumentNotes { columns: vec![labeler.column_notes(&req.lang0_code, first, Some(&legacy)), labeler.column_notes(&req.lang1_code, first, None)] }
}

/// The words of a STET document in `lang`: the header, footer and column titles of the set the labeler resolves (all approved, all of one language), and the
/// bridge note. A language that has no approved set and is not English is a `StringsError`, as it always was (DOC's `KeyError`): STET needs a source Word file
/// for it too.
///
/// **The bridge note** is not part of the set: it is a draft in the twelve languages (their approved text is the header, footer and columns only). It is the
/// approved catalog message of the label language when there is one; else the twelve languages' wording that has always been in [`BRIDGE_NOTES`] (today's bytes, not
/// read from the catalog's draft folder, which nothing includes); else English.
pub fn labels_for(labeler: &Labeler, lang: &str) -> Result<StetLabels, StringsError> {
    let set = labeler.resolve(Group::Stet, lang);
    if set.is_english() && lang != "en" {
        return Err(StringsError(lang.to_string()));
    }
    let template = |source: &str| Message::new(source).format(&set.language, &[("label", "{}".into())]).ok();
    let bridge_note = labeler
        .store()
        .readable_approved(&set.language, "common_bridge_note")
        .and_then(|e| template(e.message.source()))
        .or_else(|| BRIDGE_NOTES.iter().find(|(l, _)| *l == set.language).map(|(_, t)| (*t).to_string()))
        .unwrap_or_else(|| doc_l10n::bridge_note_template().to_string());
    // the notice is outside the group too (an id with the prefix `stet_` would be in it, and a language without it would lose its whole approved set): the approved message of the label language when there is one (none is yet), else English
    // (with the approval switch on `draft` a draft of the notice is read too: `Labeler::resolve` has then marked the set and folded the notice into its version, so the cache key follows the text)
    let notice = labeler.store().readable_kind(&set.language, "common_stet_no_verse_text");
    let no_verse_note = notice
        .and_then(|(e, _)| Message::new(e.message.source()).format(&set.language, &[("language", "{}".into())]).ok())
        .unwrap_or_else(|| doc_l10n::fmt("common_stet_no_verse_text", &[("language", "{}".into())]));
    Ok(StetLabels {
        header: set.text("stet_header"),
        footer: set.text("stet_footer"),
        columns: [set.text("stet_column_source_reference"), set.text("stet_column_target_reference"), set.text("stet_column_status"), set.text("stet_column_ok")],
        bridge_note,
        no_passage_note: labeler
            .store()
            .readable(&set.language, "common_no_passage_text")
            .and_then(|e| Message::new(e.message.source()).format(&set.language, &[]).ok())
            .unwrap_or_else(|| doc_l10n::text("common_no_passage_text").to_string()),
        no_verse_note,
        missing_note: labeler
            .store()
            .readable(&set.language, "common_verse_missing_note")
            .and_then(|e| Message::new(e.message.source()).format(&set.language, &[]).ok())
            .unwrap_or_else(|| doc_l10n::text("common_verse_missing_note").to_string()),
        set,
    })
}

/// The languages STET has strings for, in the table's order.
pub fn languages() -> Vec<&'static str> {
    STET_STRINGS.iter().map(|(l, ..)| *l).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// English is read from the catalog (`stet_*`, `common_bridge_note`); the generated table's English row (Python's) and the catalog say the same words.
    #[test]
    fn english_is_read_from_the_catalog_and_equals_the_generated_row() {
        let row = STET_STRINGS.iter().find(|(l, ..)| *l == "en").map(|(_, h, f, d, c)| (*h, *f, *d, *c));
        let en = strings_for("en").unwrap_or(Strings { header: "", footer: "", date_format: "", columns: [""; 4], bridge_note: "" });
        assert_eq!(Some((en.header, en.footer, en.date_format, en.columns)), row);
        assert_eq!(en.bridge_note, "Text of the bridge {}.");
        assert_eq!(en.bridge_note, BRIDGE_NOTES.iter().find(|(l, _)| *l == "en").map(|(_, t)| *t).unwrap_or(""));
        assert_eq!(en.header, doc_l10n::text("stet_header"));
    }

    /// The twelve other languages' header, footer and column titles are approved in the catalog (`doc-l10n/catalog/<lang>.json` with its states file; captain,
    /// 2026-12-04; source: DLR's Word files) and are read through the store; their bridge notes are drafts (`catalog/draft/<lang>.json`), not read. The generated table and
    /// `BRIDGE_NOTES` still supply the bytes: this holds the approved text and the drafts equal to them, so output is unchanged and the two cannot drift.
    #[test]
    fn the_approved_catalog_text_and_the_bridge_drafts_equal_the_live_tables() {
        let drafts: [(&str, &str); 12] = [
            ("bg", include_str!("../../doc-l10n/catalog/draft/bg.json")),
            ("ceb", include_str!("../../doc-l10n/catalog/draft/ceb.json")),
            ("es-419", include_str!("../../doc-l10n/catalog/draft/es-419.json")),
            ("fr", include_str!("../../doc-l10n/catalog/draft/fr.json")),
            ("gu", include_str!("../../doc-l10n/catalog/draft/gu.json")),
            ("id", include_str!("../../doc-l10n/catalog/draft/id.json")),
            ("pt-br", include_str!("../../doc-l10n/catalog/draft/pt-br.json")),
            ("ru", include_str!("../../doc-l10n/catalog/draft/ru.json")),
            ("sw", include_str!("../../doc-l10n/catalog/draft/sw.json")),
            ("tl", include_str!("../../doc-l10n/catalog/draft/tl.json")),
            ("tpi", include_str!("../../doc-l10n/catalog/draft/tpi.json")),
            ("vi", include_str!("../../doc-l10n/catalog/draft/vi.json")),
        ];
        let mut langs: Vec<&str> = languages().into_iter().filter(|l| *l != "en").collect();
        langs.sort_unstable();
        let mut have: Vec<&str> = drafts.iter().map(|(l, _)| *l).collect();
        have.sort_unstable();
        assert_eq!(langs, have, "one entry per language of the table (but English)");
        for (lang, text) in drafts {
            let d: std::collections::BTreeMap<String, String> = serde_json::from_str(text).unwrap_or_default();
            let live = strings_for(lang).unwrap_or(Strings { header: "", footer: "", date_format: "", columns: [""; 4], bridge_note: "" });
            let read = |id: &str| doc_l10n::store().lookup(lang, id).and_then(|(_, _, e)| e.message.plain().map(str::to_string)).unwrap_or_else(|| "<missing>".to_string());
            assert_eq!(read("stet_header"), live.header, "{lang}");
            assert_eq!(read("stet_footer"), live.footer, "{lang}");
            assert_eq!([read("stet_column_source_reference"), read("stet_column_target_reference"), read("stet_column_status"), read("stet_column_ok")], live.columns.map(str::to_string), "{lang}");
            assert_eq!(d.get("common_bridge_note").map(|t| t.replace("{label}", "{}")).unwrap_or_default(), live.bridge_note, "{lang}");
            // the languages with drafts of the document labels (the test round's es-419, fr, id and the gateway-language batches' ceb, gu, pt-br, ru, sw, tl, tpi, vi) hold more than the bridge note;
            // bg holds the bridge note only
            if !["es-419", "fr", "id", "ceb", "gu", "pt-br", "ru", "sw", "tl", "tpi", "vi"].contains(&lang) {
                assert_eq!(d.len(), 1, "{lang}: the bridge note and nothing else is a draft");
            }
        }
    }

    #[test]
    fn thirteen_languages_each_with_four_columns() {
        assert_eq!(languages(), vec!["bg", "ceb", "en", "es-419", "fr", "gu", "id", "pt-br", "ru", "sw", "tl", "tpi", "vi"]);
        let en = strings_for("en").unwrap_or(Strings { header: "", footer: "", date_format: "", columns: [""; 4], bridge_note: "" });
        assert_eq!((en.header, en.footer, en.date_format), ("Spiritual Terms Evaluation Tool (STET)", "Generated on", "%m/%d/%Y %H:%M:%S"));
        assert_eq!(en.columns, ["Source Reference", "Target Reference", "Status", "OK"]);
        assert_eq!(strings_for("xx"), Err(StringsError("xx".into())));
        for l in languages() {
            let s = strings_for(l).unwrap_or(en);
            assert!(s.bridge_note.contains("{}") && s.bridge_note.ends_with('.'), "{l}: the bridge note has a place for the label");
            assert!(!s.header.is_empty() && !s.footer.is_empty() && s.columns.iter().all(|c| !c.is_empty()), "{l}");
        }
    }
}
