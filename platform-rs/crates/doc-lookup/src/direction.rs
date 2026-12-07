//! The catalog's own `direction` of a language (`LangDirEnum`: `ltr` or `rtl`), read from the rows the shell already has, for the table documents (STET, Passages): which
//! way a column's text reads is `doc_jobs::direction::content_direction` of this and the reviewed override list (decision G6 of the right-to-left plan). A language the
//! catalog does not list answers `ltr`; nothing here guesses from the script of the text.

use crate::catalog::RepoEntry;

/// The API's direction of the language `code` (any case): the first catalog row of that language decides; `ltr` when there is none.
pub fn api_direction<'a>(rows: &'a [RepoEntry], code: &str) -> &'a str {
    rows.iter().find(|r| r.language.ietf_code.eq_ignore_ascii_case(code)).map_or("ltr", |r| r.language.direction.trim())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Language;

    fn row(code: &str, direction: &str) -> RepoEntry {
        RepoEntry { repo_url: format!("https://example.org/{code}_ulb"), resource_type: "ulb".into(), language: Language { english_name: "X".into(), ietf_code: code.into(), national_name: "X".into(), direction: direction.into() } }
    }

    #[test]
    fn the_catalog_says_and_an_unknown_language_reads_left_to_right() {
        let rows = vec![row("qxr", "rtl"), row("sw", "ltr")];
        assert_eq!(api_direction(&rows, "qxr"), "rtl");
        assert_eq!(api_direction(&rows, "QXR"), "rtl");
        assert_eq!(api_direction(&rows, "sw"), "ltr");
        assert_eq!(api_direction(&rows, "xx"), "ltr");
        assert_eq!(api_direction(&[], "qxr"), "ltr");
    }
}
