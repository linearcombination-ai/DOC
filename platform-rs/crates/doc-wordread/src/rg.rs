//! The Reviewer's Guide: the text of the body-level paragraphs, in order (`RgParagraphs`).
//!
//! What `passages/reviewers_guide/parser.py` reads is `doc.paragraphs`: the `w:p` that are direct children of the body. It never reads a paragraph inside a
//! content control (the table of contents is one) or a table. This reader does the same and says what it left out.

use roxmltree::Node;
use serde::{Deserialize, Serialize};

use crate::finding::{Finding, ReadError, Severity};
use crate::package::{check_root, Package};
use crate::xml::{all_text_len, attr, is_w, lost_text, paragraph_text, W};
use crate::Read;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RgParagraphs {
    /// The text of each body-level paragraph, as written (not stripped).
    pub paragraphs: Vec<String>,
}

/// A content control that holds a table of contents (`w:docPartObj` with the gallery "Table of Contents").
fn is_toc(sdt: Node<'_, '_>) -> bool {
    sdt.children()
        .find(|n| is_w(*n, "sdtPr"))
        .and_then(|pr| pr.children().find(|n| is_w(*n, "docPartObj")))
        .and_then(|o| o.children().find(|n| is_w(*n, "docPartGallery")))
        .and_then(|g| attr(g, "val"))
        .is_some_and(|v| v.eq_ignore_ascii_case("Table of Contents"))
}

/// Read a Reviewer's Guide.
pub fn read_rg(bytes: &[u8]) -> Result<Read<RgParagraphs>, ReadError> {
    let mut pkg = Package::open(bytes)?;
    let (main_path, xml) = pkg.main_document()?;
    let doc = roxmltree::Document::parse(&xml).map_err(|e| ReadError::Xml { part: main_path.clone(), message: e.to_string() })?;
    check_root(&main_path, &doc)?;
    let Some(body) = doc.root_element().children().find(|n| is_w(*n, "body")) else {
        return Ok(Read { value: RgParagraphs { paragraphs: Vec::new() }, findings: vec![Finding::new("no_body", Severity::Warning, "the document has no body", None)] });
    };
    let mut findings = Vec::new();
    let mut paragraphs = Vec::new();
    let (mut lost, mut wrappers, mut odd) = (0usize, Vec::<String>::new(), 0usize);
    let (mut tocs, mut toc_chars) = (0usize, 0usize);
    for child in body.children().filter(Node::is_element) {
        let location = format!("body, after paragraph {}", paragraphs.len());
        if child.tag_name().namespace() != Some(W) {
            findings.push(Finding::new("body_element_not_read", Severity::Warning, format!("a body-level `{{{}}}{}` element is not read", child.tag_name().namespace().unwrap_or(""), child.tag_name().name()), Some(location)));
            continue;
        }
        match child.tag_name().name() {
            "p" => {
                lost += lost_text(child, &mut wrappers);
                paragraphs.push(paragraph_text(child, &mut odd));
            }
            "sdt" if is_toc(child) => {
                tocs += 1;
                toc_chars += all_text_len(child);
            }
            "sdt" => findings.push(Finding::new("content_control_not_read", Severity::Warning, format!("a content control that is not a table of contents is not read ({} characters of text)", all_text_len(child)), Some(location))),
            "tbl" => findings.push(Finding::new("table_not_read", Severity::Warning, format!("a table is not read ({} characters of text)", all_text_len(child)), Some(location))),
            "sectPr" | "bookmarkStart" | "bookmarkEnd" | "proofErr" => {}
            other => findings.push(Finding::new("body_element_not_read", Severity::Warning, format!("a body-level `{other}` element is not read ({} characters of text)", all_text_len(child)), Some(location))),
        }
    }
    if tocs > 0 {
        findings.push(Finding::new("table_of_contents_not_read", Severity::Info, format!("{tocs} table of contents ({toc_chars} characters) is not read, by design: it repeats the headings"), Some("body".into())));
    }
    if lost > 0 {
        findings.push(Finding::new("text_outside_runs", Severity::Warning, format!("{lost} piece(s) of paragraph text are inside {} and are not read (only runs and hyperlinks that are direct children of a paragraph are)", wrappers.join(", ")), None));
    }
    if odd > 0 {
        findings.push(Finding::new("unknown_break_type", Severity::Warning, format!("{odd} line break(s) have a type python-docx refuses; read as no text"), None));
    }
    if paragraphs.is_empty() {
        findings.push(Finding::new("no_paragraphs", Severity::Warning, "the document has no body-level paragraph", Some("body".into())));
    }
    Ok(Read { value: RgParagraphs { paragraphs }, findings })
}
