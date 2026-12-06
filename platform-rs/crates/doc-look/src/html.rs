//! The PDF's HTML document (port of python/pdf_look.py `front_matter` and `pdf_document`): the cover and license pages, then the core's proposed-look parts, in
//! the stylesheet of the table.

use crate::css::{look_css, page_css, rtl_css, style_css, LTR_PART_CLASS, RTL_PART_CLASS};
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
    pdf_document_dir(body, book, title1, title2, year, footer, lang, false)
}

/// The language of an Arabic-script label set whose words are right to left, as the `lang` of the PDF's `<html>` and the key of its font rule: `ar` (for `arb`, `ar`, `ar-EG`),
/// `fa` (`fa`, `fa-IR`) or `ur` (`ur`, `ur-PK`, `ur-Arab`); any case, `-` or `_`. `None` for every other tag, including `ur-Deva` (Devanagari, left to right) and any other script
/// subtag. The same rule decides the Word writer's right-to-left label language (`doc_docx::script::label_language`), so the two outputs of one document agree.
pub fn rtl_label_language(tag: &str) -> Option<&'static str> {
    let lower = tag.trim().to_lowercase().replace('_', "-");
    let mut parts = lower.split('-');
    let primary = match parts.next()? {
        "arb" | "ar" => "ar",
        "fa" => "fa",
        "ur" => "ur",
        _ => return None,
    };
    if parts.any(|p| p.len() == 4 && p != "arab") {
        return None;
    }
    Some(primary)
}

/// The font rule of Arabic-script text in the PDF: the engines fall back per glyph from Noto Sans (which has no Arabic) to whatever the system offers, so the document names
/// its faces (the ones `containers/core.Dockerfile` installs with `fonts-noto`): Noto Naskh Arabic for Arabic and Persian (Noto Sans Arabic after it, then Noto Sans for the
/// Latin and digits), **Noto Nastaliq Urdu for Urdu** (decision G3: the PDF is Nastaliq, Word keeps its default face until the captain confirms Nastaliq on a machine), and a taller
/// line for Nastaliq, whose letters stand high above and low below the line. `lang` is `ar`, `fa` or `ur`; anything else: no rule.
///
/// **Where it applies** (measured with Prince 17, `crates/doc-look/examples/rtl_label_pdf.rs`): to the document's right-to-left parts (`div.rtl`, with the part's own `lang` or the
/// document's) and to the title lines of the title page, **not** to every element (`body *`, as the first version had it): a left-to-right part of such a document
/// (`div.ltr`, the common case of Arabic-script labels round English or other left-to-right content) keeps the look's own face and line, where `body *` gave it twice the line
/// pitch (24 pt for a list the look sets at 12 pt) and, for Urdu, Nastaliq's own Latin letters, digits and its narrow space. Urdu's stack puts **Noto Sans first**: it has no
/// Arabic, so every Arabic letter still comes from Nastaliq, and the Latin letters, digits and spaces of a mixed line (DOC, PDF, a URL, 2026) are the look's own.
pub fn rtl_font_css(lang: &str) -> String {
    let (stack, extra) = match lang {
        "ar" | "fa" => ("'Noto Naskh Arabic', 'Noto Sans Arabic', 'Noto Sans'", ""),
        "ur" => ("'Noto Sans', 'Noto Nastaliq Urdu', 'Noto Naskh Arabic'", " line-height: 2;"),
        _ => return String::new(),
    };
    let part = crate::css::RTL_PART_CLASS;
    let selectors = [
        format!("html:lang({lang}) div.{part}"),
        format!("html:lang({lang}) div.{part} *"),
        format!("html:lang({lang}) div.front h1"),
        format!("div.{part}:lang({lang})"),
        format!("div.{part}:lang({lang}) *"),
    ];
    format!("{} {{ font-family: {stack};{extra} }}", selectors.join(", "))
}

/// A part's HTML as it goes into the PDF's body: itself when its direction is the document's (a left-to-right part of a left-to-right document is the string it always was),
/// else a `div` that sets it. A right-to-left part is `<div class="rtl" dir="rtl" lang="…">` (the class carries [`crate::css::rtl_css`]; `lang` is the part's language when it
/// has one and it is a plain tag, so the Arabic-script font rule applies to it), a left-to-right part of a right-to-left document `<div class="ltr" dir="ltr">`.
pub fn part_html(content: &str, part_rtl: bool, document_rtl: bool, lang: Option<&str>) -> String {
    if part_rtl == document_rtl && !part_rtl {
        return content.to_string();
    }
    if !part_rtl {
        return format!("<div class=\"{LTR_PART_CLASS}\" dir=\"ltr\">{content}</div>");
    }
    let lang_attr = lang
        .map(|l| rtl_label_language(l).map_or_else(|| l.trim().to_string(), str::to_string))
        .filter(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .map(|l| format!(" lang=\"{l}\""))
        .unwrap_or_default();
    format!("<div class=\"{RTL_PART_CLASS}\" dir=\"rtl\"{lang_attr}>{content}</div>")
}

/// [`pdf_document_lang`] for a document whose own direction is `rtl` (the label set's language is right to left): `<html dir="rtl">` too. A document that has a right-to-left part
/// ([`part_html`]) or the direction itself also gets the mirrored rules ([`rtl_css`]), and a document of Arabic, Persian or Urdu text (`lang`, or a part's) the font rule of its
/// language ([`rtl_font_css`]), written after the look's own sheets. With `rtl` false and no such part the document is [`pdf_document_lang`]'s, byte for byte.
#[allow(clippy::too_many_arguments)]
pub fn pdf_document_dir(body: &str, book: &str, title1: &str, title2: &str, year: i32, footer: Option<&str>, lang: Option<&str>, rtl: bool) -> String {
    let title = html_escape(py_strip(&format!("{title1} {title2}")));
    let page = match footer {
        Some(f) => crate::css::page_css_dir(book, f, rtl),
        None if rtl => crate::css::page_css_dir(book, &crate::css::english_footer(), true),
        None => page_css(book),
    };
    let mut sheets = vec![style_css(&LOOK), look_css(), page];
    if body.contains(&format!("class=\"{VERSE_NOTICE_CLASS}\"")) {
        sheets.push(notice_css());
    }
    let dir = if rtl { " dir=\"rtl\"" } else { "" };
    let html_open = match lang {
        Some(l) => {
            if l.starts_with("zh") {
                sheets.push(han_css());
            }
            format!("<html lang=\"{}\"{dir}>", html_escape(l))
        }
        None => format!("<html{dir}>"),
    };
    if rtl || body.contains(&format!("<div class=\"{RTL_PART_CLASS}\"")) {
        sheets.push(rtl_css(&LOOK));
    }
    for l in ["ar", "fa", "ur"] {
        if lang == Some(l) || body.contains(&format!(" lang=\"{l}\"")) {
            sheets.push(rtl_font_css(l));
        }
    }
    let style = sheets.join("\n");
    format!("<!doctype html>\n{html_open}<head><meta charset=\"utf-8\"><meta name=\"author\" content=\"DOC\"><title>{title}</title><style>{style}</style></head><body>{}{body}</body></html>\n", front_matter(title1, title2, year))
}
