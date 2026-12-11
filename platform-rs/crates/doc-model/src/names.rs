//! The name port: the only way the core asks "what is this book called in this language?"
//! from outside the resource itself. The implementation lives in the adapter crate
//! (`doc-canon`, the single place that imports scripture-kitchen); the core never names a
//! kitchen type.
//!
//! Policy (captain): names are used as the resource provides them (keep-as-written);
//! kitchen is the fallback; every decision is returned as a finding.

use crate::model::BookCode;

/// A name from outside the resource.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProvidedName {
    pub text: String,
    /// The locale the provider actually answered in (`"fr"` for `fr`; `"en"` when it fell back).
    pub locale: String,
    /// True when the provider had no name in the requested language and answered in a
    /// fallback locale (English).
    pub is_fallback: bool,
}

/// What a provider made of a repository's manifest (a Resource Container `manifest.yaml`, a BTT Writer `manifest.json`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ManifestReading {
    /// This provider cannot read manifests (no data): the caller goes on as if the repository had none.
    Unavailable,
    /// Nothing could be read from it; the text says why.
    Unreadable(String),
    /// One `(lower case book code, title)` per project that names a book, in the order the file lists them. The title is empty when the manifest gives none.
    Books(Vec<(String, String)>),
}

pub trait NameProvider {
    /// The long national name of `book` in `lang` (a DOC language code such as `pt-br`).
    fn national_name(&self, lang: &str, book: BookCode) -> Option<ProvidedName>;
    /// Chapter count of `book` in the provider's default (`ulb`) numbering.
    fn chapter_count(&self, book: BookCode) -> Option<u32>;
    /// Reads a repository's manifest: `file_name` (its path or its name) says which format it is, `text` is the file. Never fails: what could not be read comes back as
    /// [`ManifestReading::Unreadable`]. The provider's (kitchen's `bento`) rules are the rules; the caller finds the file and keeps what it makes of the answer.
    fn read_manifest(&self, _file_name: &str, _text: &str) -> ManifestReading {
        ManifestReading::Unavailable
    }
    /// The lines of a Writer repository's `front/title.txt`: each trimmed, the empty ones left out (kitchen's `bttwriter` rule). `None` when the provider has no such rule.
    fn writer_title_lines(&self, _text: &str) -> Option<Vec<String>> {
        None
    }
}

/// A provider with no data: the as-built behaviour (no fallback exists).
pub struct NoNames;
impl NameProvider for NoNames {
    fn national_name(&self, _lang: &str, _book: BookCode) -> Option<ProvidedName> {
        None
    }
    fn chapter_count(&self, _book: BookCode) -> Option<u32> {
        None
    }
}
