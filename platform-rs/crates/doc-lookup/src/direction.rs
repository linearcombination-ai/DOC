//! Whether a language's text reads right to left, for the table documents (STET, Passages): the catalog's own `direction` of the language (`LangDirEnum`: `ltr` or `rtl`),
//! read from the rows the shell already has. A language the catalog does not list answers left to right, and so does a spelling the catalog does not know; nothing here
//! guesses from the script of the text. (The plan's decision G6, a reviewed override list for codes whose API flag is wrong, is not applied in this function: it would
//! be one more argument here.)

use crate::catalog::RepoEntry;

/// The API's direction of the language `code` (any case), `true` for `rtl`: the first catalog row of that language decides.
pub fn catalog_rtl(rows: &[RepoEntry], code: &str) -> bool {
    rows.iter().find(|r| r.language.ietf_code.eq_ignore_ascii_case(code)).is_some_and(|r| r.language.direction.trim().eq_ignore_ascii_case("rtl"))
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
        assert!(catalog_rtl(&rows, "qxr") && catalog_rtl(&rows, "QXR"));
        assert!(!catalog_rtl(&rows, "sw") && !catalog_rtl(&rows, "xx") && !catalog_rtl(&[], "qxr"));
    }
}
