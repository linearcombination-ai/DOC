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
}

/// DOC's `KeyError` for a language STET has no strings for.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("KeyError: STET has no strings for the language `{0}`")]
pub struct StringsError(pub String);

pub fn strings_for(lang: &str) -> Result<Strings, StringsError> {
    STET_STRINGS
        .iter()
        .find(|(l, ..)| *l == lang)
        .map(|(_, header, footer, date_format, columns)| Strings { header, footer, date_format, columns: *columns })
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
        let en = strings_for("en").unwrap_or(Strings { header: "", footer: "", date_format: "", columns: [""; 4] });
        assert_eq!((en.header, en.footer, en.date_format), ("Spiritual Terms Evaluation Tool (STET)", "Generated on", "%m/%d/%Y %H:%M:%S"));
        assert_eq!(en.columns, ["Source Reference", "Target Reference", "Status", "OK"]);
        assert_eq!(strings_for("xx"), Err(StringsError("xx".into())));
        for l in languages() {
            let s = strings_for(l).unwrap_or(en);
            assert!(!s.header.is_empty() && !s.footer.is_empty() && s.columns.iter().all(|c| !c.is_empty()), "{l}");
        }
    }
}
