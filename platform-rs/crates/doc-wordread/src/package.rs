//! The package: the zip, the main document part, and the paragraph styles (python-docx's `Document(path)`).

use std::io::Read;

use crate::finding::{Finding, ReadError, Severity};
use crate::xml::{attr, is_w, W};

/// An unpacked part larger than this is refused (a zip bomb, or a file that is not a word list).
const LIMIT: u64 = 512 * 1024 * 1024;
const REL_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const OFFICE_DOCUMENT: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";
const STYLES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles";

pub struct Package {
    archive: zip::ZipArchive<std::io::Cursor<Vec<u8>>>,
}

impl Package {
    pub fn open(bytes: &[u8]) -> Result<Package, ReadError> {
        let archive = zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).map_err(|e| ReadError::NotZip(e.to_string()))?;
        Ok(Package { archive })
    }

    pub fn part(&mut self, name: &str) -> Result<Option<String>, ReadError> {
        let file = match self.archive.by_name(name) {
            Ok(f) => f,
            Err(zip::result::ZipError::FileNotFound) => return Ok(None),
            Err(e) => return Err(ReadError::NotZip(format!("{name}: {e}"))),
        };
        let mut text = String::new();
        let mut limited = file.take(LIMIT + 1);
        limited.read_to_string(&mut text).map_err(|e| ReadError::Xml { part: name.to_string(), message: e.to_string() })?;
        if text.len() as u64 > LIMIT {
            return Err(ReadError::TooLarge { part: name.to_string(), limit: LIMIT });
        }
        Ok(Some(text))
    }

    /// The target of the first relationship of `rels` (a `.rels` part) with this type, as a package path relative to `base`.
    fn target(&mut self, rels: &str, rel_type: &str, base: &str) -> Result<Option<String>, ReadError> {
        let Some(text) = self.part(rels)? else { return Ok(None) };
        let doc = roxmltree::Document::parse(&text).map_err(|e| ReadError::Xml { part: rels.to_string(), message: e.to_string() })?;
        for n in doc.root_element().children().filter(|n| n.is_element() && n.tag_name().namespace() == Some(REL_NS) && n.tag_name().name() == "Relationship") {
            if n.attribute("Type") == Some(rel_type) {
                let Some(target) = n.attribute("Target") else { continue };
                return Ok(Some(match target.strip_prefix('/') {
                    Some(abs) => abs.to_string(),
                    None => format!("{base}{target}"),
                }));
            }
        }
        Ok(None)
    }

    /// The main document part's path (`word/document.xml` unless the package says otherwise) and its XML text.
    pub fn main_document(&mut self) -> Result<(String, String), ReadError> {
        let path = self.target("_rels/.rels", OFFICE_DOCUMENT, "")?.unwrap_or_else(|| "word/document.xml".to_string());
        match self.part(&path)? {
            Some(t) => Ok((path, t)),
            None => Err(ReadError::MissingPart(path)),
        }
    }

    /// The styles part of the main document, parsed.
    pub fn styles(&mut self, main_path: &str) -> Result<Option<Styles>, ReadError> {
        let (dir, file) = main_path.rsplit_once('/').map_or(("", main_path), |(d, f)| (d, f));
        let rels = if dir.is_empty() { format!("_rels/{file}.rels") } else { format!("{dir}/_rels/{file}.rels") };
        let base = if dir.is_empty() { String::new() } else { format!("{dir}/") };
        let path = self.target(&rels, STYLES, &base)?.unwrap_or_else(|| format!("{base}styles.xml"));
        let Some(text) = self.part(&path)? else { return Ok(None) };
        Ok(Some(Styles::parse(&path, &text)?))
    }
}

struct StyleRow {
    id: Option<String>,
    kind: String,
    default: bool,
    name: Option<String>,
}

/// python-docx's `Styles`: lookup by id and type, and the default style of a type.
pub struct Styles {
    rows: Vec<StyleRow>,
    pub findings: Vec<Finding>,
}

/// python-docx's `BabelFish.internal2ui`: the names Word stores in lower case are shown as the user interface shows them.
fn ui_name(internal: &str) -> String {
    const ALIASES: [(&str, &str); 12] = [
        ("caption", "Caption"),
        ("footer", "Footer"),
        ("header", "Header"),
        ("heading 1", "Heading 1"),
        ("heading 2", "Heading 2"),
        ("heading 3", "Heading 3"),
        ("heading 4", "Heading 4"),
        ("heading 5", "Heading 5"),
        ("heading 6", "Heading 6"),
        ("heading 7", "Heading 7"),
        ("heading 8", "Heading 8"),
        ("heading 9", "Heading 9"),
    ];
    ALIASES.iter().find(|(i, _)| *i == internal).map_or_else(|| internal.to_string(), |(_, u)| (*u).to_string())
}

impl Styles {
    fn parse(path: &str, text: &str) -> Result<Styles, ReadError> {
        let doc = roxmltree::Document::parse(text).map_err(|e| ReadError::Xml { part: path.to_string(), message: e.to_string() })?;
        let mut rows = Vec::new();
        let mut findings = Vec::new();
        for s in doc.root_element().children().filter(|n| is_w(*n, "style")) {
            let default = match attr(s, "default") {
                None => false,
                Some("1" | "true" | "on") => true,
                Some("0" | "false" | "off") => false,
                Some(other) => {
                    findings.push(Finding::new("style_flag_unreadable", Severity::Warning, format!("w:default={other:?} on a style is not an on/off value; read as off"), Some(path.to_string())));
                    false
                }
            };
            let name = s.children().find(|n| is_w(*n, "name")).and_then(|n| attr(n, "val")).map(ui_name);
            rows.push(StyleRow { id: attr(s, "styleId").map(str::to_string), kind: attr(s, "type").unwrap_or("paragraph").to_string(), default, name });
        }
        Ok(Styles { rows, findings })
    }

    /// `paragraph.style.name`: the paragraph's own style by id; the default paragraph style when it has none, or names one the styles part lacks.
    /// The outer `Option` is "a style was found"; the inner is its name (a style may have none). The flag says the id was not found.
    pub fn paragraph_style_name(&self, style_id: Option<&str>) -> (Option<Option<String>>, bool) {
        let default = || self.rows.iter().find(|r| r.kind == "paragraph" && r.default).map(|r| r.name.clone());
        match style_id {
            None => (default(), false),
            Some(id) => match self.rows.iter().find(|r| r.id.as_deref() == Some(id)) {
                Some(r) if r.kind == "paragraph" => (Some(r.name.clone()), false),
                _ => (default(), true),
            },
        }
    }
}

/// The `w:pStyle` id of a paragraph.
pub fn paragraph_style_id<'a>(p: roxmltree::Node<'a, 'a>) -> Option<&'a str> {
    let ppr = p.children().find(|n| is_w(*n, "pPr"))?;
    let ps = ppr.children().find(|n| is_w(*n, "pStyle"))?;
    attr(ps, "val")
}

pub fn check_root(part: &str, doc: &roxmltree::Document<'_>) -> Result<(), ReadError> {
    let root = doc.root_element();
    if root.tag_name().namespace() == Some(W) && root.tag_name().name() == "document" {
        Ok(())
    } else {
        Err(ReadError::NotWordprocessingMl { part: part.to_string(), root: format!("{{{}}}{}", root.tag_name().namespace().unwrap_or(""), root.tag_name().name()) })
    }
}
