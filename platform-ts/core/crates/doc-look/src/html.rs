//! The HTML document of a request (port of python/pdf_look.py `front_matter`, `pdf_document` and python/docx_core.py `part_content`, `doc_header`,
//! `html_document`). Three looks: `pdf` (the docx's look as a PDF source), `proposed` (the proposed look's skeleton and CSS) and `doc` (DOC's own
//! header template with the four substitutions `timestring`, `title1`, `title2`, `title3`, around the parts).

use crate::css::{look_css, page_css, style_css};
use crate::table::LOOK;
use crate::{html_escape, py_strip};

const HEADER: &str = include_str!("../assets/header_enclosing.html");
const HEADER_COMPACT: &str = include_str!("../assets/header_compact_enclosing.html");

/// One part of the request: its HTML and whether it asks for a visual separator after it (DOC's `use_section_visual_separator`).
pub struct Part<'a> {
    pub content: &'a str,
    pub separator: bool,
}

/// The cover and license pages as the docx has them: the two language strings as `Title` paragraphs, the license block in `License Text` (10 pt).
pub fn front_matter(title1: &str, title2: &str) -> String {
    let mut out: Vec<String> = vec!["<div class=\"front\">".to_string()];
    for text in [title1, title2] {
        if !text.is_empty() {
            out.push(format!("<h1 class=\"title\">{}</h1>", html_escape(text)));
        }
    }
    out.push("<p class=\"license\" style=\"break-before: page\">©2026 Wycliffe Associates</p>".to_string());
    for (text, _bullet) in LOOK.license {
        if text.is_empty() {
            out.push("<p class=\"license-pad\"></p>".to_string());
            continue;
        }
        match text.split_once('|') {
            Some((lead, rest)) if !rest.is_empty() => out.push(format!("<p class=\"license\"><b>{}</b>{}</p>", html_escape(lead), html_escape(rest))),
            _ => out.push(format!("<p class=\"license\">{}</p>", html_escape(text))),
        }
    }
    out.push("</div>".to_string());
    out.join("\n")
}

/// The whole PDF source: front matter, then the parts. `body` is the core's own HTML (already escaped by the core).
pub fn pdf_document(body: &str, book: &str, title1: &str, title2: &str) -> String {
    let title = html_escape(py_strip(&format!("{title1} {title2}")));
    let style = [style_css(&LOOK), look_css(), page_css(book)].join("\n");
    format!("<!doctype html>\n<html><head><meta charset=\"utf-8\"><title>{title}</title><style>{style}</style></head><body>{}{body}</body></html>\n", front_matter(title1, title2))
}

/// DOC's `compose_document`: the parts' HTML in order, a rule after each part that asks for a visual separator (look `doc` only).
pub fn part_content(parts: &[Part], look: &str) -> String {
    let mut out = String::new();
    for p in parts {
        out.push_str(p.content);
        if p.separator && look == "doc" {
            out.push_str("<hr/>");
        }
    }
    out
}

/// Jinja's rendering of DOC's header templates, as far as they use Jinja: `{%if NAME%}..{% endif %}` and `{{ NAME }}` over four string variables, and
/// the single trailing newline a Jinja template drops. Unknown names are empty (Jinja's default).
pub fn render_template(tpl: &str, vars: &[(&str, &str)]) -> String {
    let value = |name: &str| vars.iter().find(|(n, _)| *n == name).map(|(_, v)| *v).unwrap_or("");
    let mut out = String::with_capacity(tpl.len());
    let mut active: Vec<bool> = Vec::new();
    let mut rest = tpl;
    loop {
        let (open, close) = match (rest.find("{%"), rest.find("{{")) {
            (Some(a), Some(b)) if a < b => (a, "%}"),
            (Some(a), None) => (a, "%}"),
            (_, Some(b)) => (b, "}}"),
            (None, None) => break,
        };
        if active.iter().all(|a| *a) {
            out.push_str(&rest[..open]);
        }
        let after = &rest[open + 2..];
        let Some(end) = after.find(close) else {
            // not a tag after all: keep the text
            if active.iter().all(|a| *a) {
                out.push_str(&rest[open..open + 2]);
            }
            rest = after;
            continue;
        };
        let inner = after[..end].trim();
        if close == "}}" {
            if active.iter().all(|a| *a) {
                out.push_str(value(inner));
            }
        } else if let Some(name) = inner.strip_prefix("if ") {
            active.push(!value(name.trim()).is_empty());
        } else if inner == "endif" {
            active.pop();
        }
        rest = &after[end + 2..];
    }
    if active.iter().all(|a| *a) {
        out.push_str(rest);
    }
    if out.ends_with('\n') {
        out.pop();
    }
    out
}

/// DOC's `document_html_header` for a layout: the compact layouts (`1c_c`, `2c_sl_sr_c`) use the compact template. `timestring` is what Python's
/// `datetime.now().ctime()` gives (the shell supplies it: the core has no clock).
pub fn doc_header(layout: &str, timestring: &str, title1: &str, title2: &str) -> String {
    let tpl = if layout == "1c_c" || layout == "2c_sl_sr_c" { HEADER_COMPACT } else { HEADER };
    render_template(tpl, &[("timestring", timestring), ("title1", title1), ("title2", title2), ("title3", "")])
}

/// Everything a document needs besides the parts.
pub struct Shell<'a> {
    /// `doc`, `proposed` or `pdf`
    pub look: &'a str,
    pub layout: &'a str,
    pub book: &'a str,
    pub title1: &'a str,
    pub title2: &'a str,
    pub timestring: &'a str,
}

/// The document as one HTML text. Look `doc`: DOC's header and footer around the parts (what DOC writes); `pdf`: the docx's look; otherwise the proposed look's
/// skeleton and CSS. Parts are the core's own HTML (already escaped by the core).
pub fn html_document(shell: &Shell, parts: &[Part]) -> String {
    let body = part_content(parts, shell.look);
    match shell.look {
        "pdf" => pdf_document(&body, shell.book, shell.title1, shell.title2),
        "doc" => format!("{}{body}</body></html>", doc_header(shell.layout, shell.timestring, shell.title1, shell.title2)),
        _ => {
            let title = html_escape(py_strip(&format!("{} {}", shell.title1, shell.title2)));
            format!("<!doctype html>\n<html><head><meta charset=\"utf-8\"><title>{title}</title><style>{}</style></head><body>{body}</body></html>\n", style_css(&LOOK))
        }
    }
}
