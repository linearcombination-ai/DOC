#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! A tag whose quote never closes used to swallow hundreds of entries in silence: the reader (a port of Python's tolerant `html.parser`) takes a quote for the start of a value that
//! runs to the next quote, so `<h2 id="es-419-groan>Gemido</h2>` ate everything up to the next quote of the document (625 of es-419's 1,059 Translation Words entries). The
//! swallow is Python's behaviour and stays; the writer now says so (a warning, the element's name and a short excerpt), and says nothing about a well-formed document.

use doc_docx::html::{tokenize, tokenize_checked, Tok};
use doc_docx::{build_docx, Job};
use std::io::Read;

fn build(parts: &[&str]) -> (String, Vec<String>) {
    let job = Job { book: "Jude", title1: "One", title2: "Two", year: 2026, parts, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: &[] };
    let (zip, built) = build_docx(&job).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
    let mut xml = String::new();
    z.by_name("word/document.xml").unwrap().read_to_string(&mut xml).unwrap();
    (xml, built.warnings)
}

/// The shape of the real bug: the entries `groan (3)` and `pagan (4)` had their ids cut at the space, so their quotes never closed; the first tag then runs to the `>` after the
/// next unquoted text (here the second malformed tag's), taking the entry between for attributes. The entries after are well formed.
const MALFORMED: &str = "<h2 id=\"es-419-groan>Gemido</h2>\n<p>Gemir es ...</p>\n<h2 id=\"es-419-name\">Nombre</h2>\n<p>Nombre es ...</p>\n<h2 id=\"es-419-pagan>Pagano</h2>\n<p>Pagano es ...</p>\n<h2 id=\"es-419-time\">Tiempo</h2>\n<p>Tiempo es ...</p>\n";
const WELL_FORMED: &str = "<h2 id=\"es-419-groan--3-\">Gemido</h2>\n<p>Gemir es ...</p>\n<h2 id=\"es-419-name\">Nombre</h2>\n<p>Nombre es ...</p>\n<h2 id=\"es-419-pagan--4-\">Pagano</h2>\n<p>Pagano es ...</p>\n<h2 id=\"es-419-time\">Tiempo</h2>\n<p>Tiempo es ...</p>\n";
/// One malformed tag and no other quote to close it: the tag is never closed and the rest of the part is text.
const NEVER_CLOSED: &str = "<h2 id=\"es-419-groan>Gemido</h2>\n<p>Gemir es ...</p>\n<h2 id=\"es-419-name\">Nombre</h2>\n<p>Nombre es ...</p>\n";

fn headings(xml: &str) -> usize {
    xml.matches("w:pStyle w:val=\"Heading2\"").count()
}

#[test]
fn an_unclosed_quote_that_swallows_entries_is_a_warning_with_the_element_and_a_short_excerpt() {
    let (xml, warnings) = build(&[MALFORMED]);
    let suspect: Vec<&String> = warnings.iter().filter(|w| w.starts_with("<h2>")).collect();
    assert_eq!(suspect.len(), 1, "{warnings:?}");
    let w = suspect[0];
    assert!(w.contains("has an attribute value with") && w.contains("a quote was probably never closed"), "{w}");
    assert!(w.contains("<h2 id=\"es-419-groan>Gemido</h2>"), "the excerpt shows where it starts: {w}");
    assert!(w.len() < 400, "an excerpt, not what the quote swallowed ({} bytes): {w}", w.len());
    assert!(!w.contains("Tiempo") && !w.contains('\n'), "{w}");
    // the writer's reading is Python's and stays: the one tag took the text up to the next quote, the entries after it are read
    assert_eq!(headings(&xml), 2, "the swallow itself is unchanged: the entry between the two malformed tags is gone (the well-formed text has 4)");
}

#[test]
fn the_same_entries_well_formed_make_no_warning_and_every_heading() {
    let (xml, warnings) = build(&[WELL_FORMED]);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(headings(&xml), 4);
}

#[test]
fn the_warning_changes_no_token() {
    // the tokens of the malformed shape are the ones the tolerant reader always made: one heading start whose attributes took the text up to the next quote
    let (tokens, suspect) = tokenize_checked(MALFORMED);
    assert_eq!(tokens, tokenize(MALFORMED));
    assert_eq!(suspect.len(), 1);
    let Tok::Start { tag, attrs, .. } = &tokens[0] else { panic!("{tokens:?}") };
    assert_eq!(tag, "h2");
    assert_eq!(attrs[0].0, "id");
    assert!(attrs[0].1.starts_with("es-419-groan>Gemido"), "{attrs:?}");
}

#[test]
fn a_tag_that_is_never_closed_is_a_warning_and_the_rest_is_text() {
    let (xml, warnings) = build(&[NEVER_CLOSED]);
    let suspect: Vec<&String> = warnings.iter().filter(|w| w.starts_with("<h2>")).collect();
    assert_eq!(suspect.len(), 1, "{warnings:?}");
    assert!(suspect[0].contains("never closed before the end of the part") && suspect[0].contains("<h2 id=\"es-419-groan>Gemido</h2>") && suspect[0].len() < 300, "{}", suspect[0]);
    assert_eq!(headings(&xml), 0, "the swallow itself is unchanged");
}

#[test]
fn a_new_line_in_a_value_a_value_far_too_long_and_a_tag_never_closed_are_each_a_warning() {
    let (_, suspect) = tokenize_checked("<p class=\"a\nb\">x</p>");
    assert_eq!(suspect.len(), 1, "{suspect:?}");
    assert!(suspect[0].starts_with("<p> has an attribute value with a new line"), "{suspect:?}");
    let long = format!("<a href=\"{}\">x</a>", "u".repeat(2000));
    let (_, suspect) = tokenize_checked(&long);
    assert_eq!(suspect.len(), 1, "{suspect:?}");
    assert!(suspect[0].contains("more characters") && suspect[0].len() < 300, "{}", suspect[0].len());
    let (tokens, suspect) = tokenize_checked("<p>x</p><a href=\"u");
    assert_eq!(suspect.len(), 1, "{suspect:?}");
    assert!(suspect[0].starts_with("<a> is never closed before the end of the part"), "{suspect:?}");
    assert_eq!(tokens.last(), Some(&Tok::Data("<a href=\"u".to_string())));
}

#[test]
fn ordinary_tags_say_nothing() {
    let html = "<p class=\"x y\" id='a-b'>one &amp; two <a href=\"https://e.org/a?b=1&amp;c=2\" title='a, b'>link</a> <img alt=\"\" src=x/> <br/> 3 < 4 and a <!-- c --> b</p>\n<h2 id=\"es-419-name\">Nombre</h2>";
    let (_, suspect) = tokenize_checked(html);
    assert!(suspect.is_empty(), "{suspect:?}");
}

#[test]
fn many_malformed_tags_are_a_few_lines_and_a_count() {
    let many: String = (0..20).map(|i| format!("<h2 id=\"w{i}>T{i}</h2>\n<h2 id=\"w{i}x\">U{i}</h2>\n")).collect();
    let (_, warnings) = build(&[&many]);
    let lines: Vec<&String> = warnings.iter().filter(|w| w.starts_with("<h2>") || w.contains("more tags like these")).collect();
    assert!(lines.len() <= 4, "{lines:?}");
}
