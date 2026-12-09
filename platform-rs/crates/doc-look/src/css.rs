//! The PDF's stylesheet from the table (port of style_table.py `css`, and pdf_look.py `look_css`, `page_css`).
//!
//! Numbers print the way Rust prints a float (`12`, not Python's `12.0`): the same CSS value, so the goldens are compared after normalising `.0`.

use crate::table::{Line, Look, LOOK};
use crate::IMAGE2_PNG;

fn line(l: Line) -> String {
    if l.0 == "exact" {
        format!("{}pt", l.1)
    } else {
        format!("{}", l.1)
    }
}

/// The per-style rules. Word adds a paragraph's space-after and the next paragraph's space-before; CSS margins collapse to the larger. So the space before
/// is written as `padding-top` (it does not collapse) and the space after as `margin-bottom`. A style with contextual spacing has no space between two of
/// its own paragraphs: the rule takes it only on the last of a run (`:last-child`). A character style gets only its character properties.
pub fn style_css(p: &Look) -> String {
    let pg = &p.page;
    let mut r: Vec<String> = vec![
        format!("@page {{ size: {}in {}in; margin: {}in {}in {}in {}in; }}", pg.width_in, pg.height_in, pg.top_in, pg.right_in, pg.bottom_in, pg.left_in),
        format!("body {{ font-family: '{}'; font-size: {}pt; line-height: {}; color: #000; margin: 0; }}", p.font, p.size_pt, line(p.line)),
        // the paragraph default (Normal): the profile's line and space after
        format!("p {{ margin: 0 0 {}pt 0; padding: 0; line-height: {}; }}", p.after_pt, line(p.line)),
    ];
    for s in p.styles {
        let Some(selector) = s.css.filter(|c| !c.is_empty()) else { continue };
        let mut d: Vec<String> = Vec::new();
        if let Some(f) = s.font.filter(|f| !f.is_empty()) {
            d.push(format!("font-family: '{f}'"));
        }
        if let Some(z) = s.size_pt {
            d.push(format!("font-size: {z}pt"));
        }
        if let Some(b) = s.bold {
            d.push(format!("font-weight: {}", if b { "bold" } else { "normal" }));
        }
        if let Some(i) = s.italic {
            d.push(format!("font-style: {}", if i { "italic" } else { "normal" }));
        }
        if let Some(c) = s.color.filter(|c| !c.is_empty()) {
            d.push(format!("color: #{c}"));
        }
        if s.vert_align == Some("superscript") {
            d.push("vertical-align: super; font-size: 58%; line-height: 0".to_string());
        }
        if s.kind == "paragraph" {
            if let Some(a) = s.align.filter(|a| !a.is_empty()) {
                d.push(format!("text-align: {}", if a == "both" { "justify" } else { a }));
            }
            d.push("margin-top: 0".to_string());
            d.push(format!("padding-top: {}pt", s.before_pt.unwrap_or(0.0)));
            d.push(format!("margin-bottom: {}pt", s.after_pt.unwrap_or(p.after_pt)));
            d.push(format!("margin-left: {}in", s.left_in.unwrap_or(0.0)));
            if let Some(f) = s.first_line_in.filter(|f| *f != 0.0) {
                d.push(format!("text-indent: {f}in"));
            }
            if let Some(l) = s.line {
                d.push(format!("line-height: {}", line(l)));
            }
            if s.keep_next {
                d.push("break-after: avoid".to_string());
            }
            if s.keep_lines {
                d.push("break-inside: avoid".to_string());
            }
        }
        r.push(format!("{selector} {{ {}; }}", d.join("; ")));
        if s.contextual_spacing {
            r.push(format!("{selector}:not(:last-child) {{ margin-bottom: 0; }}"));
        }
    }
    r.join("\n")
}

/// Rules that only exist on the PDF side: they translate a Word behaviour the table cannot say (a drop cap frame, the empty "Line space" paragraph, a
/// numbered or bulleted paragraph, a link, the cover page) and carry the same values as the docx.
pub fn look_css() -> String {
    let line_space = LOOK.style("LineSpace").and_then(|s| s.line).map(|l| l.1).unwrap_or(15.0);
    [
        "ul, ol { margin: 0; padding: 0; counter-reset: item; }".to_string(),
        "li { list-style: none; position: relative; counter-increment: item; }".to_string(),
        "ol > li::before { content: counter(item) '.'; position: absolute; left: -0.25in; }".to_string(),
        "ul > li::before { content: '\\2022'; position: absolute; left: -0.25in; }".to_string(),
        format!("p.line-space {{ height: {line_space}pt; }}"),
        format!("p.ulb-chapter-num {{ float: left; margin-right: 0.05in; height: {}pt; }}", 2.0 * 15.0),
        "a { color: #000; text-decoration: underline; }".to_string(),
        // a cross-reference link (a reference to another note, a Translation Words link in a note) carries no underline and no colour: the print stays clean
        "a.doc-xref, a.doc-xref:visited { color: inherit; text-decoration: none; }".to_string(),
        "div.front { break-after: page; }".to_string(),
        "p.license { font-size: 10pt; margin: 0; padding: 0; }".to_string(),
        "p.license-pad { margin: 0; height: 12pt; }".to_string(),
    ]
    .join("\n")
}

/// The class of a title that starts a page (`doc_model::model::PAGE_BREAK_CLASS`; this crate depends on no stage, so the value is written once more and a test pins them equal).
pub const PAGE_BREAK_CLASS: &str = "page-break-before";

/// The rule of a title that starts a page. Written only for a document whose body has the class (`html::pdf_document_full`), so the stylesheet of every other document is what it was.
pub fn page_break_css() -> String {
    format!("h1.{PAGE_BREAK_CLASS} {{ break-before: page; }}")
}

/// The class of the wrapper a right-to-left part of the PDF is put in (`<div class="rtl" dir="rtl">`): every rule of [`rtl_css`] is under it, so a document with no such part is
/// untouched by it, and a left-to-right part inside a right-to-left document ([`LTR_PART_CLASS`]) keeps the look the table gives it.
pub const RTL_PART_CLASS: &str = "rtl";
/// The class of the wrapper of a left-to-right part in a document whose own direction is right to left (`<div class="ltr" dir="ltr">`).
pub const LTR_PART_CLASS: &str = "ltr";

/// The rules of a right-to-left document or part, to be written **after** [`style_css`] and [`look_css`] (only when the document has one: a left-to-right document is not given
/// this sheet, so its stylesheet is byte for byte what it was). The look's physical rules say `margin-left`, `text-align: left`, a marker at `left: -0.25in` and a drop-cap
/// chapter number floated left; under `div.rtl` each is mirrored (the margin and marker to the right, the alignment to the right, the number to the right). They are written
/// as physical properties on purpose: Prince 16 reads `margin-inline-start`, but WeasyPrint (the fallback engine) does not read the logical properties, and a rule one engine
/// ignores would make the two engines' PDFs differ. `text-indent` and the default `text-align: start` are direction-relative already and need nothing.
pub fn rtl_css(p: &Look) -> String {
    let under = |selector: &str| selector.split(',').map(|s| format!("div.{RTL_PART_CLASS} {}", s.trim())).collect::<Vec<_>>().join(", ");
    let mut r: Vec<String> = Vec::new();
    for s in p.styles {
        let Some(selector) = s.css.filter(|c| !c.is_empty()) else { continue };
        if s.kind != "paragraph" {
            continue;
        }
        let mut d: Vec<String> = Vec::new();
        if let Some(l) = s.left_in.filter(|l| *l != 0.0) {
            d.push("margin-left: 0".to_string());
            d.push(format!("margin-right: {l}in"));
        }
        match s.align {
            Some("left") => d.push("text-align: right".to_string()),
            Some("right") => d.push("text-align: left".to_string()),
            _ => {}
        }
        if !d.is_empty() {
            r.push(format!("{} {{ {}; }}", under(selector), d.join("; ")));
        }
    }
    r.push(format!("div.{RTL_PART_CLASS} ol > li::before, div.{RTL_PART_CLASS} ul > li::before {{ left: auto; right: -0.25in; }}"));
    r.push(format!("div.{RTL_PART_CLASS} p.ulb-chapter-num {{ float: right; margin-right: 0; margin-left: 0.05in; }}"));
    // the license block is fixed English text: it stays left to right in a right-to-left document
    r.push("html[dir=rtl] p.license, html[dir=rtl] p.license-pad { direction: ltr; text-align: left; }".to_string());
    // the verse notice is words of the label set, so it is Arabic-script text in a document whose label language is right to left; that script has no italic, and the engine would
    // slant it by shearing the letters (seen in the Prince PDF of the Arabic sample), so it is upright there. In a left-to-right document it stays italic
    r.push(format!("html[dir=rtl] p.{} {{ font-style: normal; }}", crate::html::VERSE_NOTICE_CLASS));
    // the same for a note's quotation or alternate translation (`<i>` inside `p.doc-note`)
    r.push(format!("div.{RTL_PART_CLASS} p.doc-note i {{ font-style: normal; }}"));
    r.join("\n")
}

/// A CSS string literal (double quotes) for text.
pub fn css_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " "))
}

/// The mark of the page-number counter in a footer text (the message `doc_page_footer` is formatted with the marks as its two placeholders).
pub const FOOTER_PAGE: char = '\u{1}';
/// The mark of the page-count counter in a footer text.
pub const FOOTER_PAGES: char = '\u{2}';

/// A piece of the footer: words, the page number or the page count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FooterPart {
    Text(String),
    Page,
    Pages,
}

/// The footer text split at its two counters (`"Page " <page> " of " <pages>` for the English message).
pub fn footer_parts(marked: &str) -> Vec<FooterPart> {
    let mut out: Vec<FooterPart> = Vec::new();
    let mut run = String::new();
    for c in marked.chars() {
        if c == FOOTER_PAGE || c == FOOTER_PAGES {
            if !run.is_empty() {
                out.push(FooterPart::Text(std::mem::take(&mut run)));
            }
            out.push(if c == FOOTER_PAGE { FooterPart::Page } else { FooterPart::Pages });
        } else {
            run.push(c);
        }
    }
    if !run.is_empty() {
        out.push(FooterPart::Text(run));
    }
    out
}

/// The footer message of a label set with its two placeholders given as the marks ([`FOOTER_PAGE`], [`FOOTER_PAGES`]): the one text the PDF's stylesheet
/// ([`page_css_with`]) and the docx's footer (`doc-docx`) are both made from, so the two match in every language.
pub fn marked_footer(labels: &doc_l10n::LabelSet) -> String {
    labels.fmt("doc_page_footer", &[("page", "\u{1}".into()), ("pages", "\u{2}".into())])
}

/// The English footer text with the marks: what a document with English labels has.
pub fn english_footer() -> String {
    marked_footer(&doc_l10n::LabelSet::english(doc_l10n::Group::Doc))
}

/// The footer's CSS `content` value, made from the message `doc_page_footer` ("Page {page} of {pages}") marked by [`marked_footer`]: the placeholders become the
/// CSS counters, the words between them CSS strings (`"Page " counter(page) " of " counter(pages)` for the English message).
fn page_footer_content(marked: &str) -> String {
    footer_parts(marked)
        .into_iter()
        .map(|p| match p {
            FooterPart::Text(t) => css_string(&t),
            FooterPart::Page => "counter(page)".to_string(),
            FooterPart::Pages => "counter(pages)".to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Standard base64 with padding (the logo goes into the stylesheet as a data URL).
pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// The margin boxes of the docx's header and footer. Header (`Header` style: Normal text, 12 pt): book, resource, chapter at the left, centre and right of
/// the line 0.5 in from the page edge (`w:header`). The resource is the one in force where the page *starts* (`string(resource, start)`, the same rule as
/// the docx's per-resource header parts), the chapter is the first chapter number on the page, else the last before it (Word's STYLEREF). The first body page has no earlier page to take the
/// resource from (Prince: the value the page was entered with; WeasyPrint: the first heading of the page, the book name), so the headings that open the body set nothing (`h1.title-lead`) and an empty
/// span at the end of the front matter sets it (`span.resource-preset`, `html::lead_titles`): the last title of the run, as the docx's `plan_sections` labels it. Footer: the logo
/// at the left and "Page n of N" centred, 0.5 in from the bottom edge (`w:footer`).
pub fn page_css(book: &str) -> String {
    page_css_with(book, &english_footer())
}

/// [`page_css`] with the footer text given ([`marked_footer`] of the document's label set).
pub fn page_css_with(book: &str, footer: &str) -> String {
    page_css_dir(book, footer, false)
}

/// [`page_css_with`] for a document of either direction. In a right-to-left document (`rtl`) the margin boxes are mirrored so the **start edge** (the right) carries what the
/// left carries in a left-to-right document: the book name at the top right, the chapter at the top left and the Wycliffe logo at the bottom right (its box is the right one and
/// the picture is flush to that box's right side, as it is flush to the left side of the left box). `@top-left` and the other corner boxes are physical in CSS paged media, Prince
/// and WeasyPrint do not mirror them under `direction: rtl`, so the swap is written out; the centre boxes (resource, "Page n of N") stay. With `rtl` false the text is the one
/// [`page_css_with`] always wrote, byte for byte.
pub fn page_css_dir(book: &str, footer: &str, rtl: bool) -> String {
    page_css_full(book, footer, None, rtl)
}

/// The width of the two bottom side boxes when the page carries the "Generated on" line: both the same, so "Page n of N" stays on the page's centre line, as the footer paragraph's
/// centre tab stop keeps it in Word. 2.45 in holds the line at 10 pt in English (2.26 in in Noto Sans) and leaves the centre box 1.37 in, enough for "Page 198 of 198" (1.25 in); a longer line (Malagasy: 2.77 in) wraps inside its box.
pub const GENERATED_BOX_IN: f64 = 2.45;
/// The size of the "Generated on" line (10 pt, as in the STET and Passages footers; the page number stays at the look's 12 pt).
pub const GENERATED_PT: u32 = 10;

/// [`page_css_dir`] with the "Generated on" line (`generated`, the text as it is printed): in the box at the end edge of the footer, **the right in a left-to-right document and
/// the left in a right-to-left one** (the logo has the start edge), 10 pt, aligned to the end edge: the Word footer's right tab stop (mirrored in a right-to-left paragraph).
/// With `None` it is [`page_css_dir`], byte for byte. The front matter's page has no footer text at all, as before.
pub fn page_css_full(book: &str, footer: &str, generated: Option<&str>, rtl: bool) -> String {
    let pg = &LOOK.page;
    let logo = base64(IMAGE2_PNG);
    // the logo is anchored in the footer paragraph (wp:anchor, 1100667 x 266223 EMU = 1.2 x 0.29 in, 0.03 in below the paragraph's top), behind the text
    let logo_top = (pg.bottom_in - pg.footer_in) * 72.0 - 16.4 + 2.25;
    let boxed = |va: &str, side: &str, pad: f64| format!("vertical-align: {va}; padding-{side}: {pad}in; font-family: '{}'; font-size: {}pt; color: #000;", LOOK.font, LOOK.size_pt);
    let head = boxed("top", "top", pg.header_in);
    let foot = boxed("bottom", "bottom", pg.footer_in);
    let end = if rtl { "left" } else { "right" };
    let (side_w, end_box) = match generated {
        Some(text) => (
            format!("{GENERATED_BOX_IN}"),
            format!("  @bottom-{end} {{ content: {}; width: {GENERATED_BOX_IN}in; text-align: {end}; {} }}", css_string(text), foot.replace(&format!("font-size: {}pt;", LOOK.size_pt), &format!("font-size: {GENERATED_PT}pt;"))),
        ),
        None => ("1.3".to_string(), format!("  @bottom-{end} {{ content: \"\"; width: 1.3in; }}")),
    };
    [
        format!("body {{ string-set: book {}; }}", css_string(book)),
        "h1.resource-title { string-set: resource content(); }".to_string(),
        // the headings that open the body set nothing; the first page's resource is set on the last front page by the preset (html.rs `lead_titles`)
        "h1.title-lead { string-set: booktitle content(); }".to_string(),
        "span.resource-preset { display: block; height: 0; overflow: hidden; visibility: hidden; string-set: resource content(); }".to_string(),
        "p.ulb-chapter-num { string-set: chapter content(); }".to_string(),
        "@page {".to_string(),
        format!("  @top-{} {{ content: string(book); {head} }}", if rtl { "right" } else { "left" }),
        format!("  @top-center {{ content: string(resource, start); {head} }}"),
        format!("  @top-{} {{ content: string(chapter, first); {head} }}", if rtl { "left" } else { "right" }),
        // the logo box: the picture sits at the box's start side (0 from the left; 100% = flush to the right side in a right-to-left document)
        format!("  @bottom-{} {{ content: \"\"; width: {side_w}in; background: url(\"data:image/png;base64,{logo}\") no-repeat {} {logo_top:.1}pt / 1.2in auto; }}", if rtl { "right" } else { "left" }, if rtl { "100%" } else { "0" }),
        format!("  @bottom-center {{ content: {}; {foot} }}", page_footer_content(footer)),
        end_box,
        "}".to_string(),
        // the front matter has no running header or footer text of its own (the docx's first section: an empty header, the logo footer)
        "@page front { @top-left { content: none; } @top-center { content: none; } @top-right { content: none; }  @bottom-center { content: none; } }".to_string(),
        "div.front { page: front; }".to_string(),
    ]
    .join("\n")
}

#[cfg(test)]
mod l10n_tests {
    use super::*;

    fn english() -> String {
        marked_footer(&doc_l10n::LabelSet::english(doc_l10n::Group::Doc))
    }

    /// The footer is made from the catalog message "Page {page} of {pages}": the words become CSS strings, the placeholders the two counters.
    #[test]
    fn the_footer_is_the_counters_between_the_catalog_words() {
        assert_eq!(page_footer_content(&english()), "\"Page \" counter(page) \" of \" counter(pages)");
    }

    #[test]
    fn a_footer_is_split_at_its_counters_in_any_order() {
        assert_eq!(footer_parts(&english()), vec![FooterPart::Text("Page ".into()), FooterPart::Page, FooterPart::Text(" of ".into()), FooterPart::Pages]);
        assert_eq!(footer_parts("\u{2}/\u{1}"), vec![FooterPart::Pages, FooterPart::Text("/".into()), FooterPart::Page]);
        assert_eq!(page_footer_content("\u{1} / \u{2}"), "counter(page) \" / \" counter(pages)");
        assert_eq!(footer_parts(""), Vec::<FooterPart>::new());
    }
}
