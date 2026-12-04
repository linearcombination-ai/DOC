//! The PDF's HTML document (port of python/pdf_look.py `front_matter` and `pdf_document`): the cover and license pages, then the core's proposed-look parts, in
//! the stylesheet of the table.

use crate::css::{look_css, page_css, style_css};
use crate::table::LOOK;
use crate::{html_escape, py_strip};

/// The cover and license pages as the docx has them: the two language strings as `Title` paragraphs, the license block in `License Text` (10 pt).
pub fn front_matter(title1: &str, title2: &str, year: i32) -> String {
    let mut out: Vec<String> = vec!["<div class=\"front\">".to_string()];
    for text in [title1, title2] {
        if !text.is_empty() {
            out.push(format!("<h1 class=\"title\">{}</h1>", html_escape(text)));
        }
    }
    out.push(format!("<p class=\"license\" style=\"break-before: page\">©{year} Wycliffe Associates</p>"));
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
pub fn pdf_document(body: &str, book: &str, title1: &str, title2: &str, year: i32) -> String {
    pdf_document_with(body, book, title1, title2, year, None)
}

/// [`pdf_document`] with the footer text of the document's label set ([`crate::css::marked_footer`]); `None`: the English footer, as always before.
/// The class of the notice paragraph a document carries for a language with no verse text (`<p class="verse-notice">`): the bridge note's quiet look (9 pt, grey)
/// in italic. It has no style of the style table (a document without the notice is then byte for byte what it was): the docx writer gives its runs these properties
/// directly, and the PDF gets [`notice_css`] only when the body has the class.
pub const VERSE_NOTICE_CLASS: &str = "verse-notice";
pub const NOTICE_COLOR: &str = "767676";
pub const NOTICE_HALF_POINTS: u32 = 18;

/// The CSS rule of the notice paragraph.
pub fn notice_css() -> String {
    format!("p.{VERSE_NOTICE_CLASS} {{ font-style: italic; font-size: {}pt; color: #{NOTICE_COLOR}; }}", NOTICE_HALF_POINTS / 2)
}

pub fn pdf_document_with(body: &str, book: &str, title1: &str, title2: &str, year: i32, footer: Option<&str>) -> String {
    let title = html_escape(py_strip(&format!("{title1} {title2}")));
    let page = match footer {
        Some(f) => crate::css::page_css_with(book, f),
        None => page_css(book),
    };
    let mut sheets = vec![style_css(&LOOK), look_css(), page];
    if body.contains(&format!("class=\"{VERSE_NOTICE_CLASS}\"")) {
        sheets.push(notice_css());
    }
    let style = sheets.join("\n");
    format!("<!doctype html>\n<html><head><meta charset=\"utf-8\"><meta name=\"author\" content=\"DOC\"><title>{title}</title><style>{style}</style></head><body>{}{body}</body></html>\n", front_matter(title1, title2, year))
}
