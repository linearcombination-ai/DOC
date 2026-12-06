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
    pdf_document_lang(body, book, title1, title2, year, footer, None)
}

/// The language tag a PDF's `<html lang>` carries for Simplified Chinese text: `zh-Hans`.
pub const HAN_LANG: &str = "zh-Hans";

/// The `lang` of a document whose language is `tag` when it is Simplified Chinese (`zh`, `zh-CN`, `zh-SG`, `zh-Hans…`, Mandarin `cmn` and its Simplified forms, any
/// case, `-` or `_`), else `None`: a Traditional tag (`zh-Hant`, `zh-TW`, `zh-HK`, `zh-MO`) is not answered with Simplified glyph forms, and no other language is
/// touched, so the PDF of every other document stays exactly as it was. The Han font and `lang` step of the Chinese drafts (batch 4a): without `lang`, an engine that
/// finds the `.ttc` of Noto Sans CJK picks its default (Japanese) forms for the same code points.
pub fn han_lang(tag: &str) -> Option<&'static str> {
    let lower = tag.trim().to_lowercase().replace('_', "-");
    let mut parts = lower.split('-');
    if !matches!(parts.next(), Some("zh" | "cmn")) {
        return None;
    }
    let traditional = parts.any(|p| matches!(p, "hant" | "tw" | "hk" | "mo"));
    (!traditional).then_some(HAN_LANG)
}

/// The font stack of Simplified Chinese text: the Noto Sans CJK Simplified face first (a `.ttc` holds the Japanese, Korean, Simplified, Traditional and Hong Kong
/// faces; naming the SC family chooses it whatever the default), Noto Sans after it for what the CJK face lacks. Written only for a document whose `lang` is Chinese.
pub fn han_css() -> String {
    ":lang(zh) { font-family: 'Noto Sans CJK SC', 'Noto Sans'; }".to_string()
}

/// [`pdf_document_with`] for a document of the language `lang` ([`han_lang`]'s answer): `<html lang="…">` and the Han font stack. `None` writes what it always did.
pub fn pdf_document_lang(body: &str, book: &str, title1: &str, title2: &str, year: i32, footer: Option<&str>, lang: Option<&str>) -> String {
    let title = html_escape(py_strip(&format!("{title1} {title2}")));
    let page = match footer {
        Some(f) => crate::css::page_css_with(book, f),
        None => page_css(book),
    };
    let mut sheets = vec![style_css(&LOOK), look_css(), page];
    if body.contains(&format!("class=\"{VERSE_NOTICE_CLASS}\"")) {
        sheets.push(notice_css());
    }
    let html_open = match lang {
        Some(l) => {
            if l.starts_with("zh") {
                sheets.push(han_css());
            }
            format!("<html lang=\"{}\">", html_escape(l))
        }
        None => "<html>".to_string(),
    };
    let style = sheets.join("\n");
    format!("<!doctype html>\n{html_open}<head><meta charset=\"utf-8\"><meta name=\"author\" content=\"DOC\"><title>{title}</title><style>{style}</style></head><body>{}{body}</body></html>\n", front_matter(title1, title2, year))
}
