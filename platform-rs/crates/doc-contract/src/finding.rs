//! Findings: what the as-built code swallows, returned instead (captain: keep names as written
//! and return findings; nothing is ruled on defect flags until the content team rules).

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

// The doc comment of this type is the schema description of the OpenAPI document (utoipa), which a product build must not use to mention the parity mode: the notes are plain comments.
// `as_built` reproduces DOC's FastAPI responses including its defects. It exists **only** in a build with the Cargo feature `python-parity` (the comparison with DOC's Python
// in CI and the unit tests): without the feature there is no `AsBuilt` value, no emulation code behind it, and nothing a request, a header or an environment variable
// could select (captain, 2026-12-08; guarded by `doc-jobs/tests/no_python_parity.rs`). No product manifest enables the feature.
/// The platform's behaviour: `fixed` repairs the defects the earlier reports found, reports what it skipped or substituted as findings, and is the only mode of a product build.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// DOC's behaviour with its defects (comparison and tests only; feature `python-parity`).
    #[cfg(feature = "python-parity")]
    AsBuilt,
    #[default]
    Fixed,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            #[cfg(feature = "python-parity")]
            Mode::AsBuilt => "as_built",
            Mode::Fixed => "fixed",
        }
    }
    /// `fixed` always; `as_built` (and its spellings) only in a `python-parity` build: in a product build it is not a mode and parses to `None`.
    pub fn parse(s: &str) -> Option<Mode> {
        match s.trim().to_ascii_lowercase().as_str() {
            #[cfg(feature = "python-parity")]
            "as_built" | "as-built" | "asbuilt" => Some(Mode::AsBuilt),
            "fixed" => Some(Mode::Fixed),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum FindingCode {
    /// A data-API row was skipped (invalid), where DOC discards the whole catalog.
    CatalogRowInvalid,
    /// The data API could not be reached; the last good catalog was served.
    CatalogServedStale,
    /// A repository could not be fetched (clone failed or timed out after retries).
    RepoUnavailable,
    /// A repository refresh failed; the previous copy was served.
    RepoServedStale,
    /// A file in a repository could not be read or decoded.
    RepoUnreadable,
    /// A repository names a book code that is not a canonical book (DOC raises KeyError and
    /// returns an empty list for the whole language).
    UnknownBookCode,
    /// The owner prefix of a repository name was stripped (`update_repo_components`).
    OwnerPrefixStripped,
    /// A book had no name in the resource; kitchen's national name was used.
    NameFromKitchen,
    /// A book had no name anywhere in the requested language; the English name was used.
    NameFellBackToEnglish,
    /// The resource's own name equals the English name in a non-English language.
    NameLooksEnglish,
    /// `front/title.txt` holds more than one line; the first non-empty line was used.
    TitleFileMultiline,
    /// A manifest could not be read or has an unexpected shape.
    ManifestUnreadable,
    /// DOC's name normalisation would have changed the name as written.
    NameNormalisationWouldChange,
    /// The source's `\h` is entirely upper case and `\toc1` or `\toc2` is the same word in capital case: that spelling is the book's name.
    BookNameFromToc,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Finding {
    pub code: FindingCode,
    pub severity: Severity,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub lang: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub repo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub book: Option<String>,
    pub detail: String,
}

impl Finding {
    pub fn new(code: FindingCode, severity: Severity, detail: impl Into<String>) -> Finding {
        Finding { code, severity, lang: None, repo: None, book: None, detail: detail.into() }
    }
    pub fn lang(mut self, v: &str) -> Finding {
        self.lang = Some(v.to_string());
        self
    }
    pub fn repo(mut self, v: &str) -> Finding {
        self.repo = Some(v.to_string());
        self
    }
    pub fn book(mut self, v: &str) -> Finding {
        self.book = Some(v.to_string());
        self
    }
}
