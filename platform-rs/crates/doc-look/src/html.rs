//! The PDF's HTML document (port of python/pdf_look.py `front_matter` and `pdf_document`): the cover and license pages, then the core's proposed-look parts, in
//! the stylesheet of the table.

use crate::css::{look_css, page_css, rtl_css, style_css, LTR_PART_CLASS, RTL_PART_CLASS};
use crate::table::LOOK;
use crate::{html_escape, py_strip};

/// The cover and license pages as the docx has them: the two language strings as `Title` paragraphs, the license block in `License Text` (10 pt).
pub fn front_matter(title1: &str, title2: &str, year: i32) -> String {
    front_matter_preset(title1, title2, year, None)
}

/// The class of the heading that opens the body when it is followed, with nothing but empty paragraphs between, by another heading (the book name, then the resource title): it
/// does not set the running header's resource, the last of the run does ([`lead_titles`]).
pub const LEAD_TITLE_CLASS: &str = "title-lead";
/// The class of the empty span at the end of the front matter that sets the running header's resource before the first body page ([`lead_titles`]).
pub const RESOURCE_PRESET_CLASS: &str = "resource-preset";

const TITLE_OPEN: &str = "<h1 class=\"resource-title\">";
const TITLE_CLOSE: &str = "</h1>";

/// True when `gap` (the HTML between two headings) holds text: anything but tags, white space and `&nbsp;` (an empty `p.line-space`, the wrappers of a part).
fn gap_has_text(gap: &str) -> bool {
    let mut in_tag = false;
    let mut text = String::new();
    for c in gap.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => text.push(c),
            _ => {}
        }
    }
    !py_strip(&text.replace("&nbsp;", "")).is_empty()
}

/// The headings that open the body, as the docx's `plan_sections` takes them: titles that follow each other with nothing but empty paragraphs between (a book name, then the
/// resource title) are one run, and the page's running header names the **last** of them. Returns the body with the title class of each of the run's headings extended by
/// [`LEAD_TITLE_CLASS`] (they set no resource themselves) and the last heading's inner HTML (the front matter's preset of the resource, [`RESOURCE_PRESET_CLASS`]); `None` when the
/// body does not start with a heading.
///
/// Why: a string set by a heading on the page is not the page's `string(resource, start)` for Prince (it is the value the page was entered with, and nothing has set it before page 3,
/// so the header's centre was empty on the first body page) and is the *first* heading's for WeasyPrint (the book name was shown twice). The preset is set on the last front page,
/// where both engines carry it over, and the headings of the run no longer replace it.
pub fn lead_titles(body: &str) -> Option<(String, &str)> {
    let mut out = String::new();
    let mut pos = 0;
    let mut last: Option<&str> = None;
    while let Some(rel) = body[pos..].find(TITLE_OPEN) {
        let start = pos + rel;
        if gap_has_text(&body[pos..start]) {
            break;
        }
        let inner_at = start + TITLE_OPEN.len();
        let Some(close_rel) = body[inner_at..].find(TITLE_CLOSE) else { break };
        out.push_str(&body[pos..start]);
        out.push_str(&format!("<h1 class=\"resource-title {LEAD_TITLE_CLASS}\">"));
        let inner = &body[inner_at..inner_at + close_rel];
        out.push_str(inner);
        out.push_str(TITLE_CLOSE);
        last = Some(inner);
        pos = inner_at + close_rel + TITLE_CLOSE.len();
    }
    let last = last?;
    out.push_str(&body[pos..]);
    Some((out, last))
}

/// [`front_matter`] with the resource the first body page's running header names (`preset`, the inner HTML of a heading): an empty, hidden span at the end of the last front page.
pub fn front_matter_preset(title1: &str, title2: &str, year: i32, preset: Option<&str>) -> String {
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
    if let Some(title) = preset {
        out.push(format!("<span class=\"{RESOURCE_PRESET_CLASS}\">{title}</span>"));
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

/// The right-to-left mark (U+200F): a strong right-to-left character with no glyph. A verse number in right-to-left text is fenced with one on each side ([`fence_verse_number`]).
///
/// Why: the number is digits, and digits are weak characters: after a left-to-right letter a digit becomes left-to-right too (rule W7 of the bidi algorithm) and the neutrals between
/// the two (the full stop and the space that end the verse before it) join that run. A verse that ends in a Latin name, a URL or a numeral run (`…USFM.`) followed by the
/// number of the next verse therefore draws the full stop and the number on the wrong side of the run, and a verse that *begins* with a Latin run reads `2Word` as one left-to-right
/// word with the number on the wrong side. One mark before the number makes the number's preceding strong character right to left (the number stays a number, drawn left to right,
/// the neutrals before it take the paragraph's direction); one after it ends the number's run before a Latin letter. It does the work of an isolate (U+2068 … U+2069, or `<bdi>`)
/// in the two cases that occur, with a character every bidi engine knows: Word's own algorithm and both PDF engines (Prince, WeasyPrint) implement it, whereas the isolates are
/// newer than Word's bidi and not all of its versions are known to read them. Only in right-to-left parts; a left-to-right part has no marks.
pub const VERSE_NUMBER_MARK: char = '\u{200F}';

/// The text of a verse number fenced with [`VERSE_NUMBER_MARK`] on each side.
pub fn fence_verse_number(number: &str) -> String {
    format!("{VERSE_NUMBER_MARK}{number}{VERSE_NUMBER_MARK}")
}

/// Whether `c` is a letter of a right-to-left script (the blocks of Hebrew, Arabic, Syriac, Thaana, N'Ko and the Arabic presentation forms).
fn is_rtl_letter(c: char) -> bool {
    c.is_alphabetic() && matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF)
}

/// `text` (the words of a right-to-left paragraph) with each parenthesised group of left-to-right letters, as in a language's own name followed by its English name
/// (`اردو (Urdu)`), fenced with [`VERSE_NUMBER_MARK`] on each side of the group: `RLM(Urdu)RLM`.
///
/// Why: the two parentheses are neutral, and in a right-to-left paragraph the closing one sits between the Latin word and whatever follows. When that is the end of the
/// paragraph it takes the paragraph's direction but the opening one (between the Arabic word and the Latin one) can end up left to right, or the other way round when more
/// Latin text follows (`(Urdu)/English`): the pair then stands on one side of the word. A right-to-left mark outside each parenthesis makes both of them take the paragraph's
/// direction (the same mark the verse numbers use, which Word 2013 and the PDF engines read), so they enclose the word and are mirrored as in Arabic text. A group with a
/// right-to-left letter in it, or with no letter, and a text with no group are returned as they are, so a left-to-right document (which never calls this) has no marks.
pub fn fence_ltr_parenthesized(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        let Some(len) = rest[open..].find(')') else { break };
        let inner = &rest[open + 1..open + len];
        let ltr = inner.chars().any(char::is_alphabetic) && !inner.chars().any(|c| is_rtl_letter(c) || c == '(');
        out.push_str(&rest[..open]);
        let group = &rest[open..=open + len];
        if ltr && !out.ends_with(VERSE_NUMBER_MARK) {
            out.push(VERSE_NUMBER_MARK);
            out.push_str(group);
            out.push(VERSE_NUMBER_MARK);
        } else {
            out.push_str(group);
        }
        rest = &rest[open + len + 1..];
    }
    out.push_str(rest);
    out
}

/// The left-to-right mark (U+200E): the mirror of [`VERSE_NUMBER_MARK`], a strong left-to-right character with no glyph.
pub const LTR_MARK: char = '\u{200E}';

/// The first letter of `text`, if it is one of a right-to-left script.
fn starts_with_rtl_letter(text: &str) -> bool {
    text.chars().find(|c| c.is_alphabetic()).is_some_and(is_rtl_letter)
}

/// `text` (a line that starts left to right, as the DOC title page line `Urdu (اردو): {books} کے لیے {resources}` does) with each parenthesised group of right-to-left letters
/// **that is followed by right-to-left letters** fenced with [`LTR_MARK`] on each side: `Urdu LRM(اردو)LRM: …`.
///
/// Why: the closing parenthesis, the colon and the space after it are neutral, and when what follows is Arabic-script text again (the tail of the Urdu, Persian and Arabic frames) they
/// lie between two right-to-left letters, so rule N1 of the classic bidi algorithm makes them right to left: the `)` is then mirrored and drawn at the far side of the tail and the
/// group is left without its closing parenthesis (`Urdu (` … `: (اردو`). A left-to-right mark on each side of the group makes the parentheses and the colon take the line's direction
/// (the opening one is between the Latin name and the mark, the closing one between the Arabic name and the mark), so the group is enclosed. The mark is the one Word 2013 reads (no
/// isolates: not all Word versions do). **Only the Word writer calls it**: an engine that implements the paired-bracket rule (N0, Unicode 6.3 and later: Prince, WeasyPrint through
/// fribidi, browsers) already gives both brackets the direction of the Latin name before them, and the mark would cost a right-to-left paragraph the space before the group.
/// A group with a left-to-right letter, with no letter or with a nested `(`, a group followed by no right-to-left letter (the end of the line, or Latin text: the neutrals then take
/// the left-to-right direction as they are) and a text with no group are returned as they are, and so is a group already fenced: the function is idempotent.
pub fn fence_rtl_parenthesized(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        let Some(len) = rest[open..].find(')') else { break };
        let inner = &rest[open + 1..open + len];
        let after = &rest[open + len + 1..];
        let rtl = inner.chars().any(is_rtl_letter) && !inner.chars().any(|c| (c.is_alphabetic() && !is_rtl_letter(c)) || c == '(') && starts_with_rtl_letter(after);
        out.push_str(&rest[..open]);
        if rtl && !out.ends_with(LTR_MARK) {
            out.push(LTR_MARK);
        }
        out.push_str(&rest[open..=open + len]);
        if rtl && !after.starts_with(LTR_MARK) {
            out.push(LTR_MARK);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The DOC title page line as the Word writer writes it: a line that starts in Latin (a left-to-right paragraph) has the Arabic-script group after the language's name fenced
/// ([`fence_rtl_parenthesized`]); a line that starts in Arabic script (a right-to-left paragraph, where the group is enclosed already) and any line with no such group are returned as
/// they are, so the line of every language whose frame is not Arabic script is byte for byte what it was.
pub fn fence_title_line(line: &str) -> String {
    if starts_with_rtl_letter(line) {
        line.to_string()
    } else {
        fence_rtl_parenthesized(line)
    }
}

/// The class of the caller of a footnote or cross reference (`<sup class="doc-note-caller">`, in the text and at the head of its note) and of the reference at the head of a
/// note (`<b class="doc-note-ref">1:2</b>`). Both are digits and punctuation, so in a right-to-left part they are fenced like a verse number ([`fence_verse_number`]).
pub const NOTE_CALLER_CLASS: &str = "doc-note-caller";
pub const NOTE_REF_CLASS: &str = "doc-note-ref";

/// `content` with the text of each element that begins with `open` (up to the next `close`) passed through `fence`; the rest of the markup is untouched.
fn fence_elements(content: &str, open: &str, close: &str, fence: fn(&str) -> String) -> String {
    let mut out = String::with_capacity(content.len() + 16);
    let mut rest = content;
    while let Some(at) = rest.find(open) {
        let Some(gt) = rest[at..].find('>') else { break };
        let (before, after_open) = rest.split_at(at + gt + 1);
        out.push_str(before);
        match after_open.find(close) {
            Some(end) => {
                out.push_str(&fence(&after_open[..end]));
                rest = &after_open[end..];
            }
            None => {
                rest = after_open;
            }
        }
    }
    out.push_str(rest);
    out
}

/// A verse number, a note reference or a caller's text fenced; an empty one stays empty.
fn fence_text(text: &str) -> String {
    if text.is_empty() {
        String::new()
    } else {
        fence_verse_number(text)
    }
}

/// The inside of a caller: a footnote's is a link (`<a ...>1</a>`) whose text is fenced, a cross reference's is the text itself.
fn fence_caller_inner(inner: &str) -> String {
    if inner.starts_with("<a ") {
        if let Some(gt) = inner.find('>') {
            let (open, rest) = inner.split_at(gt + 1);
            if let Some(end) = rest.find("</a>") {
                return format!("{open}{}{}", fence_text(&rest[..end]), &rest[end..]);
            }
        }
    }
    fence_text(inner)
}

/// The HTML of a right-to-left part with each verse number (`<sup class="vn">N</sup>`), each note caller (`<sup class="doc-note-caller" ...>`) and each note reference
/// (`<b class="doc-note-ref">`) fenced ([`fence_verse_number`]); the rest of the markup is untouched.
pub fn fence_verse_numbers_in_html(content: &str) -> String {
    let numbers = fence_elements(content, "<sup class=\"vn\">", "</sup>", fence_verse_number_text);
    let callers = fence_elements(&numbers, &format!("<sup class=\"{NOTE_CALLER_CLASS}\""), "</sup>", fence_caller_inner);
    fence_elements(&callers, &format!("<b class=\"{NOTE_REF_CLASS}\">"), "</b>", fence_text)
}

fn fence_verse_number_text(number: &str) -> String {
    fence_verse_number(number)
}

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
    format!("<div class=\"{RTL_PART_CLASS}\" dir=\"rtl\"{lang_attr}>{}</div>", fence_verse_numbers_in_html(content))
}

/// [`pdf_document_lang`] for a document whose own direction is `rtl` (the label set's language is right to left): `<html dir="rtl">` too. A document that has a right-to-left part
/// ([`part_html`]) or the direction itself also gets the mirrored rules ([`rtl_css`]), and a document of Arabic, Persian or Urdu text (`lang`, or a part's) the font rule of its
/// language ([`rtl_font_css`]), written after the look's own sheets. With `rtl` false and no such part the document is [`pdf_document_lang`]'s, byte for byte.
#[allow(clippy::too_many_arguments)]
pub fn pdf_document_dir(body: &str, book: &str, title1: &str, title2: &str, year: i32, footer: Option<&str>, lang: Option<&str>, rtl: bool) -> String {
    pdf_document_full(body, book, title1, title2, year, footer, None, lang, rtl)
}

/// [`pdf_document_dir`] with the "Generated on" line of the footer (`generated`, the text as printed; [`crate::css::page_css_full`]). `None`: the document of `pdf_document_dir`, byte for byte.
#[allow(clippy::too_many_arguments)]
pub fn pdf_document_full(body: &str, book: &str, title1: &str, title2: &str, year: i32, footer: Option<&str>, generated: Option<&str>, lang: Option<&str>, rtl: bool) -> String {
    let title = html_escape(py_strip(&format!("{title1} {title2}")));
    let page = match (footer, generated) {
        (_, Some(g)) => crate::css::page_css_full(book, footer.unwrap_or(&crate::css::english_footer()), Some(g), rtl),
        (Some(f), None) => crate::css::page_css_dir(book, f, rtl),
        (None, None) if rtl => crate::css::page_css_dir(book, &crate::css::english_footer(), true),
        (None, None) => page_css(book),
    };
    let mut sheets = vec![style_css(&LOOK), look_css(), page];
    if body.contains(&format!("class=\"{VERSE_NOTICE_CLASS}\"")) {
        sheets.push(notice_css());
    }
    if body.contains(&format!(" {}\"", crate::css::PAGE_BREAK_CLASS)) {
        sheets.push(crate::css::page_break_css());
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
    let (body, preset) = match lead_titles(body) {
        Some((marked, last)) => (std::borrow::Cow::Owned(marked), Some(last.to_string())),
        None => (std::borrow::Cow::Borrowed(body), None),
    };
    format!("<!doctype html>\n{html_open}<head><meta charset=\"utf-8\"><meta name=\"author\" content=\"DOC\"><title>{title}</title><style>{style}</style></head><body>{}{body}</body></html>\n", front_matter_preset(title1, title2, year, preset.as_deref()))
}
