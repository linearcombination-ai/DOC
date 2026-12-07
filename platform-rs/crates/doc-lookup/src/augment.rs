//! The repositories DOC adds to the data API's "Primary" answer, and the one language row (`bg`) DOC adds to the language lists.
//!
//! DOC (`add_data_not_supplied_by_data_api`, `fetch_non_primary_source_data`) copies six repositories' metadata by hand and asks a second query for `bg`.
//! Here the platform keeps only DOC's **policy**, a short list of repository URLs (`wanted` in `catalog/augmented_repos.json`, written by
//! `ci/refresh_augmented_repos.py`, which also checks it against DOC's Python list), and asks the API for exactly those URLs
//! (`repo_url: {_in: [wanted]}`, [`query_text`]) to get their language name, national name, direction and resource type.
//! The one type the API names differently (`en_tn_condensed` is `tn`, DOC says `tn-condensed`) is the `resource_type` override of its `wanted` entry.
//!
//! Nothing beyond the wanted list can enter: [`resolve`] keeps only rows whose URL is wanted (the answer of the query is not trusted to be exactly
//! the list), and the Primary query is not touched. When the query fails, or the API leaves out a wanted URL, the committed `rows`
//! of the snapshot stand in for it ([`fallback`], with a finding); the language list is never emptied for it.

use std::sync::LazyLock;

use doc_contract::{Finding, FindingCode, Severity};
use serde_json::Value;

use crate::catalog::{Language, RepoEntry};

/// The committed snapshot (`ci/refresh_augmented_repos.py` writes it; CI's `--check` keeps it equal to DOC's Python list).
pub const SNAPSHOT_TEXT: &str = include_str!("../catalog/augmented_repos.json");

/// One entry of DOC's wanted list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub repo_url: String,
    /// DOC's name of the type, where it is not the API's (`tn-condensed`).
    pub resource_type: Option<String>,
    /// The row's language also goes into the language lists (`bg`, which has no Primary content).
    pub language_row: bool,
}

/// The committed snapshot, parsed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    /// The day the API was read.
    pub date: String,
    /// The exact query text of that day.
    pub query: String,
    pub wanted: Vec<Wanted>,
    /// One row per wanted URL, in the order of `wanted`, with DOC's resource type.
    pub rows: Vec<RepoEntry>,
}

fn text(v: &Value, key: &str) -> Result<String, String> {
    v.get(key).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("{key} missing or not a string"))
}

/// Parse a snapshot file's text.
pub fn parse(source: &str) -> Result<Snapshot, String> {
    let v: Value = serde_json::from_str(source).map_err(|e| e.to_string())?;
    let wanted = v
        .get("wanted")
        .and_then(Value::as_array)
        .ok_or("wanted missing")?
        .iter()
        .map(|w| {
            Ok(Wanted {
                repo_url: text(w, "repo_url")?,
                resource_type: w.get("resource_type").and_then(Value::as_str).map(str::to_string),
                language_row: w.get("language_row").and_then(Value::as_bool).unwrap_or(false),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let rows = v
        .get("rows")
        .and_then(Value::as_array)
        .ok_or("rows missing")?
        .iter()
        .map(|r| {
            let lang = r.get("language").ok_or("row without language")?;
            Ok(RepoEntry {
                repo_url: text(r, "repo_url")?,
                resource_type: text(r, "resource_type")?,
                language: Language {
                    english_name: text(lang, "english_name")?,
                    ietf_code: text(lang, "ietf_code")?,
                    national_name: text(lang, "national_name")?,
                    direction: text(lang, "direction")?,
                },
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    if rows.len() != wanted.len() || rows.iter().zip(&wanted).any(|(r, w)| r.repo_url != w.repo_url) {
        return Err("rows are not one per wanted URL in the same order".into());
    }
    Ok(Snapshot { date: text(&v, "_date")?, query: text(&v, "_query")?, wanted, rows })
}

static SNAPSHOT: LazyLock<Snapshot> = LazyLock::new(|| parse(SNAPSHOT_TEXT).unwrap_or_default());

/// The committed snapshot. (A malformed file would be an empty snapshot; a test holds the committed file parseable, with six rows.)
pub fn snapshot() -> &'static Snapshot {
    &SNAPSHOT
}

/// The query text for a wanted list, laid out like DOC's two queries; the snapshot records the same bytes (`_query`).
pub fn build_query(urls: &[&str]) -> String {
    let listed = urls.iter().map(|u| format!("{u:?}")).collect::<Vec<_>>().join(", ");
    format!(
        "\nquery MyQuery {{\n  git_repo(\n    where: {{repo_url: {{_in: [{listed}]}}}}\n  ) {{\n    repo_url\n    content {{\n      resource_type\n      language {{\n        english_name\n        ietf_code\n        national_name\n        direction\n      }}\n    }}\n  }}\n}}\n    "
    )
}

static QUERY: LazyLock<String> = LazyLock::new(|| {
    let urls: Vec<&str> = snapshot().wanted.iter().map(|w| w.repo_url.as_str()).collect();
    build_query(&urls)
});

/// The query the platform sends for the augmented repositories: only the wanted URLs.
pub fn query_text() -> &'static str {
    &QUERY
}

/// The snapshot rows as the stand-in for a failed or incomplete answer, with the finding that says so.
pub fn fallback(reason: &str) -> (Vec<RepoEntry>, Vec<Finding>) {
    let s = snapshot();
    let finding = Finding::new(
        FindingCode::CatalogServedStale,
        Severity::Warning,
        format!("the augmented repositories could not be read from the data API ({reason}); the committed snapshot of {} stands in, the language list is unchanged", s.date),
    );
    (s.rows.clone(), vec![finding])
}

/// DOC's augmented rows from what the API answered: one per wanted URL, in the order of the wanted list, metadata from the API, the type DOC names
/// where the wanted entry overrides it. A row of any other URL is ignored (nothing beyond the wanted list may enter). A wanted URL the API did not
/// answer is served from the snapshot, with a finding.
pub fn resolve(live: &[RepoEntry]) -> (Vec<RepoEntry>, Vec<Finding>) {
    let s = snapshot();
    let mut out = Vec::with_capacity(s.wanted.len());
    let mut missing: Vec<&str> = Vec::new();
    for (w, stored) in s.wanted.iter().zip(&s.rows) {
        match live.iter().find(|r| r.repo_url == w.repo_url) {
            Some(row) => {
                let mut row = row.clone();
                if let Some(t) = &w.resource_type {
                    row.resource_type = t.clone();
                }
                out.push(row);
            }
            None => {
                missing.push(w.repo_url.as_str());
                out.push(stored.clone());
            }
        }
    }
    let findings = if missing.is_empty() {
        Vec::new()
    } else {
        vec![Finding::new(
            FindingCode::CatalogServedStale,
            Severity::Warning,
            format!("the data API did not answer {} of the wanted augmented repositories ({}); their rows come from the committed snapshot of {}", missing.len(), missing.join(", "), s.date),
        )]
    };
    (out, findings)
}

/// The rows (of resolved ones) whose language also goes into the language lists: DOC's second query's `bg`.
pub fn language_rows(resolved: &[RepoEntry]) -> Vec<RepoEntry> {
    let s = snapshot();
    resolved.iter().filter(|r| s.wanted.iter().any(|w| w.language_row && w.repo_url == r.repo_url)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live(url: &str, rt: &str, code: &str, national: &str) -> RepoEntry {
        RepoEntry {
            repo_url: url.into(),
            resource_type: rt.into(),
            language: Language { english_name: format!("{code}-en"), ietf_code: code.into(), national_name: national.into(), direction: "ltr".into() },
        }
    }

    #[test]
    fn the_committed_snapshot_parses_and_its_query_is_the_one_sent() {
        let s = parse(SNAPSHOT_TEXT).unwrap();
        assert_eq!(s.wanted.len(), 7, "DOC's six and the Rust-only zh_cuv");
        assert_eq!(s.rows.len(), 7);
        let urls: Vec<&str> = s.wanted.iter().map(|w| w.repo_url.as_str()).collect();
        assert_eq!(build_query(&urls), s.query, "the snapshot records exactly the query the platform sends");
        assert_eq!(query_text(), s.query);
        for u in &urls {
            assert!(s.query.contains(&format!("{u:?}")));
        }
        assert!(!s.query.contains("Primary") && !s.query.contains("status"), "no status filter: the query is by URL only");
    }

    /// What DOC adds today (the Python literals), with the one deliberate difference (the API's national name of Indonesian).
    #[test]
    fn the_snapshot_rows_are_what_doc_adds_today() {
        let rows = &snapshot().rows;
        let got: Vec<(&str, &str, &str, &str, &str)> = rows
            .iter()
            .map(|r| (r.repo_url.rsplit('/').next().unwrap_or(""), r.resource_type.as_str(), r.language.ietf_code.as_str(), r.language.english_name.as_str(), r.language.national_name.as_str()))
            .collect();
        assert_eq!(
            got,
            vec![
                ("bg_bpb", "bpb", "bg", "Bulgarian", "български език"),
                ("en_tn_condensed", "tn-condensed", "en", "English", "English"),
                ("id_tbi", "tbi", "id", "Indonesian", "Bahasa Indonesia"),
                ("id_ayt", "ayt", "id", "Indonesian", "Bahasa Indonesia"),
                ("id_tq", "tq", "id", "Indonesian", "Bahasa Indonesia"),
                ("id_tw", "tw", "id", "Indonesian", "Bahasa Indonesia"),
                // Rust only, not DOC's (docs/AUGMENTED.md, "zh_cuv"): the Chinese Union Version, catalog status Active
                ("zh_cuv", "cuv", "zh", "Chinese", "中文 - Zhōngwén"),
            ]
        );
        assert!(rows.iter().all(|r| r.language.direction == "ltr"));
    }

    #[test]
    fn resolve_takes_the_api_metadata_applies_the_override_and_ignores_unwanted_rows() {
        let s = snapshot();
        let mut answer: Vec<RepoEntry> = s.rows.iter().cloned().collect();
        answer[1].resource_type = "tn".into(); // the API's word for en_tn_condensed
        answer[3].language.national_name = "Bahasa Baru".into(); // the API changed a name: it is taken
        answer.push(live("https://content.bibletranslationtools.org/WA-Catalog/id_ulb", "ulb", "id", "x"));
        answer.push(live("https://content.bibletranslationtools.org/WA-Catalog/xx_ulb", "ulb", "xx", "Not offered"));
        let (rows, findings) = resolve(&answer);
        assert!(findings.is_empty());
        assert_eq!(rows.len(), 7);
        assert_eq!(rows[1].resource_type, "tn-condensed");
        assert_eq!(rows[3].language.national_name, "Bahasa Baru");
        assert!(rows.iter().all(|r| r.language.ietf_code != "xx" && !r.repo_url.ends_with("id_ulb")), "a row nobody asked for does not enter");
    }

    #[test]
    fn a_wanted_url_the_api_did_not_answer_comes_from_the_snapshot_with_a_finding() {
        let s = snapshot();
        let (rows, findings) = resolve(&s.rows[..4]);
        assert_eq!(rows, s.rows);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].detail.contains("id_tq") && findings[0].detail.contains("id_tw") && findings[0].detail.contains("zh_cuv"));
        let (rows, findings) = fallback("timeout");
        assert_eq!(rows, s.rows);
        assert_eq!(findings.len(), 1);
    }

    #[test]
    fn the_rust_only_entry_is_marked_in_the_file_and_adds_no_language() {
        let file: Value = serde_json::from_str(SNAPSHOT_TEXT).unwrap();
        let marks: Vec<(String, bool)> = file["wanted"].as_array().unwrap().iter().map(|w| (w["repo_url"].as_str().unwrap().rsplit('/').next().unwrap().to_string(), w["rust_only"] == true)).collect();
        assert_eq!(marks.iter().filter(|(_, m)| *m).map(|(n, _)| n.as_str()).collect::<Vec<_>>(), vec!["zh_cuv"], "{marks:?}");
        assert!(marks.last().is_some_and(|(n, m)| n == "zh_cuv" && *m), "after DOC's six, in the order the check expects");
        // zh is a Primary language already: the row brings its repository, not a language
        assert!(language_rows(&snapshot().rows).iter().all(|r| r.language.ietf_code != "zh"));
    }

    #[test]
    fn only_the_language_row_feeds_the_language_lists() {
        let rows = &snapshot().rows;
        let lang = language_rows(rows);
        assert_eq!(lang.len(), 1);
        assert_eq!(lang[0].language.ietf_code, "bg");
    }
}
