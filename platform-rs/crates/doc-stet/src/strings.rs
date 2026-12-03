//! STET's strings for its 13 languages (`stet/domain/strings.py`), generated into [`crate::strings_gen`] by `ci/gen_stet_tables.py` (a drift check runs in CI).

use crate::strings_gen::STET_STRINGS;

/// One language's strings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strings {
    pub header: &'static str,
    pub footer: &'static str,
    /// A `strftime` format (`%d`, `%m`, `%Y`, `%H`, `%M`, `%S`).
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
    ("gu", "\u{0a38}\u{0a82}\u{0aaf}\u{0ac1}\u{0a95}\u{0acd}\u{0aa4} \u{0a95}\u{0ab2}\u{0aae}\u{0acb}\u{0aa8}\u{0acb} \u{0aaa}\u{0abe}\u{0aa0} {}."),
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

pub fn strings_for(lang: &str) -> Result<Strings, StringsError> {
    STET_STRINGS
        .iter()
        .find(|(l, ..)| *l == lang)
        .map(|(l, header, footer, date_format, columns)| Strings { header, footer, date_format, columns: *columns, bridge_note: BRIDGE_NOTES.iter().find(|(n, _)| n == l).map_or("Text of the bridge {}.", |(_, t)| t) })
        .ok_or_else(|| StringsError(lang.to_string()))
}

/// The languages STET has strings for, in the table's order.
pub fn languages() -> Vec<&'static str> {
    STET_STRINGS.iter().map(|(l, ..)| *l).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
