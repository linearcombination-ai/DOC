//! doc-kitchen: `doc_model::names::NameProvider` on kitchen's `canon` crate. Same adapter as the
//! P3 `doc-canon` crate's `KitchenCanon`, without that crate's USFM, stitching and interleaver
//! dependencies (onion, mise words), which P4 does not need. It also holds the two readings of repository files that
//! the book list needs and kitchen already does (H3): [`read_manifest`] (`bento`) and [`writer_title_lines`] (`bttwriter`);
//! `doc-canon`'s adapter answers the same port questions by calling these two. The conformance test pins the kitchen surface used:
//! `locale_for`, `name`, `Form::Short`, `scheme("ulb")`, `BookKey`, `bento::read`, `bttwriter::stitch::tree_from_files`.

use canon::{BookKey, Form};
use doc_model::model::BookCode;
use doc_model::names::{ManifestReading, NameProvider, ProvidedName};

pub struct KitchenCanon;

impl KitchenCanon {
    /// The kitchen version the adapter was written against (logged at startup).
    pub const KITCHEN_VERSION: &'static str = "v0.1.29 (c1e0125053cd4aadbffc6ae023901dc8a6b1b5a2)";

    /// The canon locale a DOC language code resolves to, if kitchen holds names for it.
    pub fn locale_for(lang: &str) -> Option<&'static str> {
        canon::locale_for(lang)
    }
}

fn key(book: BookCode) -> Option<BookKey> {
    let code = book.as_str().to_ascii_uppercase();
    let bytes: [u8; 3] = code.as_bytes().try_into().ok()?;
    Some(BookKey::new(bytes))
}

impl NameProvider for KitchenCanon {
    fn national_name(&self, lang: &str, book: BookCode) -> Option<ProvidedName> {
        let locale = canon::locale_for(lang);
        let asked: Vec<&str> = locale.into_iter().collect();
        let named = canon::name(key(book)?, &asked, Form::Short)?;
        // a language kitchen holds nothing for, or a book it lacks in that language, comes back in
        // English: that is a fallback, not a national name
        let is_fallback = locale.is_none() || named.locale != locale.unwrap_or("");
        Some(ProvidedName { text: named.text.to_string(), locale: named.locale.to_string(), is_fallback })
    }

    fn chapter_count(&self, book: BookCode) -> Option<u32> {
        canon::scheme("ulb")?.chapters(key(book)?).map(u32::from)
    }

    fn read_manifest(&self, file_name: &str, text: &str) -> ManifestReading {
        read_manifest(file_name, text)
    }

    fn writer_title_lines(&self, text: &str) -> Option<Vec<String>> {
        Some(writer_title_lines(text))
    }
}

/// Reads a repository's manifest with kitchen's `bento` (the format comes from the file name: `manifest.yaml` is a Resource Container, `manifest.json` a BTT Writer
/// project). Never fails: a file `bento` cannot read is [`ManifestReading::Unreadable`] with its own sentence. One `(lower case code, title)` per project that names a book
/// of canon's table, in file order; bento's other findings (a translated title, a number written for text, the language) are not shown.
pub fn read_manifest(file_name: &str, text: &str) -> ManifestReading {
    let read = bento::read(file_name, text.as_bytes());
    let Some(manifest) = read.manifest else {
        let why = read.findings.iter().find(|f| f.severity == bento::Severity::Error).map_or_else(|| "the manifest could not be read".to_string(), |f| f.message.clone());
        return ManifestReading::Unreadable(why);
    };
    let books = manifest.books.iter().map(|b| (b.book.to_string().to_ascii_lowercase(), b.title.values().next().cloned().unwrap_or_default())).collect();
    ManifestReading::Books(books)
}

/// The lines of a Writer repository's `front/title.txt` by kitchen's `bttwriter` rule: split on newlines, each trimmed as JavaScript's `trim` does, the empty ones left out.
pub fn writer_title_lines(text: &str) -> Vec<String> {
    bttwriter::stitch::tree_from_files([("front/title.txt", text)]).title
}

#[cfg(test)]
mod conformance {
    use super::*;

    #[test]
    fn kitchen_surface_used_by_the_adapter() {
        let mat = BookCode::parse("mat").unwrap();
        let es = KitchenCanon.national_name("es-419", mat).unwrap();
        assert_eq!(es.text, "Mateo");
        assert!(!es.is_fallback);
        let none = KitchenCanon.national_name("zai", mat).unwrap();
        assert!(none.is_fallback, "a language kitchen holds no table for answers in English");
        assert_eq!(KitchenCanon.chapter_count(mat), Some(28));
        assert_eq!(KitchenCanon::locale_for("pt-PT"), Some("pt-br"));
    }

    #[test]
    fn manifests_are_read_by_bento_and_never_fail() {
        let rc = "dublin_core:\n  identifier: ulb\n  language:\n    identifier: fr\nprojects:\n  - identifier: mat\n    title: Matthieu\n    path: ./41-MAT.usfm\n  - identifier: jhn\n    title: Jean\n    path: ./44-JHN.usfm\n";
        assert_eq!(
            read_manifest("manifest.yaml", rc),
            ManifestReading::Books(vec![("mat".into(), "Matthieu".into()), ("jhn".into(), "Jean".into())])
        );
        // the shallowest or a nested file: the format comes from the name's end
        assert!(matches!(read_manifest("fr_ulb/manifest.yaml", rc), ManifestReading::Books(b) if b.len() == 2));
        // a Writer project is one book
        assert_eq!(
            read_manifest("manifest.json", r#"{"project": {"id": "gen", "name": "Genesis"}, "target_language": {"id": "xx"}}"#),
            ManifestReading::Books(vec![("gen".into(), "Genesis".into())])
        );
        // a title kitchen reads as text (a number), an unknown book and an entry without a title
        let odd = "projects:\n  - identifier: mrk\n    title: 2\n  - identifier: zzz\n    title: Nope\n  - identifier: luk\n";
        assert_eq!(read_manifest("manifest.yaml", odd), ManifestReading::Books(vec![("mrk".into(), "2".into()), ("luk".into(), String::new())]));
        assert!(matches!(read_manifest("manifest.json", "{not json"), ManifestReading::Unreadable(why) if !why.is_empty()));
        assert!(matches!(read_manifest("README.md", "x"), ManifestReading::Unreadable(_)));
    }

    #[test]
    fn a_writer_title_is_its_non_empty_trimmed_lines() {
        assert_eq!(writer_title_lines("  Second Samuel \r\n\n\u{feff} Part two\n\n"), vec!["Second Samuel".to_string(), "Part two".to_string()]);
        assert!(writer_title_lines(" \n\t\n").is_empty());
        assert_eq!(KitchenCanon.writer_title_lines("Ruth\n"), Some(vec!["Ruth".to_string()]));
    }
}
