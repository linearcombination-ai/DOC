#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Text outside any block. The verse layouts (`lvo`, `bvo`) give each verse as a part of its own, `<span class="verse"><span class="verse">text</span></span>`, with no `p` around it.
//! The writer used to drop such text (no paragraph was open), so a verse-layout Word file had the headings and no Bible text. DOC's Python (html4docx) opens a Normal paragraph when
//! text arrives and none is open; the writer does the same, one paragraph per part, with the white space around the text stripped.

use doc_docx::{build_docx, Job};

fn body(parts: &[&str], rtl: &[bool]) -> String {
    let (zip, _) = build_docx(&Job { book: "Jude", title1: "One", title2: "Two", year: 2026, parts, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl }).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(&mut z.by_name("word/document.xml").unwrap(), &mut xml).unwrap();
    xml
}

/// The paragraphs of the body that are not the cover and the licence: `(style, text)` of each, in order.
fn paragraphs(xml: &str) -> Vec<(String, String)> {
    let at = xml.find("Jude 1:1").map_or(0, |i| xml[..i].rfind("<w:p>").unwrap());
    xml[at..]
        .split("<w:p>")
        .skip(1)
        .map(|p| {
            let style = p.split("w:pStyle w:val=\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("").to_string();
            let mut text = String::new();
            let mut rest = p;
            while let Some(i) = rest.find("<w:t xml:space=\"preserve\">").or_else(|| rest.find("<w:t>")) {
                let r = &rest[i..];
                let (s, e) = (r.find('>').unwrap() + 1, r.find("</w:t>").unwrap());
                text.push_str(&r[s..e]);
                rest = &r[e..];
            }
            (style, text)
        })
        .collect()
}

const VERSE: &str = "<span class=\"verse\"><span class=\"verse\">\nJude, a servant of Jesus Christ &amp; brother of James:\n</span></span>";

fn verse_layout() -> Vec<&'static str> {
    vec!["<h1 class=\"resource-title\">Jude 1:1</h1>", "<p class=\"line-space\"></p>", "<h1 class=\"resource-title\">Unlocked Literal Bible</h1>", VERSE, "<p class=\"line-space\"></p>"]
}

#[test]
fn a_verse_that_is_a_span_with_no_block_is_a_normal_paragraph_with_its_text() {
    let xml = body(&verse_layout(), &[]);
    let p = paragraphs(&xml);
    let styles: Vec<&str> = p.iter().map(|(s, _)| s.as_str()).collect();
    // the heading, its line space, the resource title, the verse, a line space (the paragraph the verse span makes is a Normal one, the style html4docx gives it)
    assert_eq!(styles, ["Heading1", "LineSpace", "Heading1", "Normal", "LineSpace"], "{p:?}");
    // the text is as the XML has it (`paragraphs` does not decode): white space around it is stripped and the entity is decoded and escaped once
    assert_eq!(p[3].1, "Jude, a servant of Jesus Christ &amp; brother of James:");
}

#[test]
fn each_part_of_bare_text_is_a_paragraph_of_its_own_and_a_part_of_white_space_is_none() {
    let parts = ["<span class=\"verse\">One.</span>", "<span class=\"verse\">\n  \n</span>", "<span class=\"verse\"><span class=\"verse\">Two.</span></span>", "<span>Three</span><span> and four.</span>"];
    let xml = body(&parts, &[]);
    let texts: Vec<String> = paragraphs(&xml).into_iter().filter(|(s, _)| s == "Normal").map(|(_, t)| t).filter(|t| t.starts_with(char::is_alphabetic)).collect();
    assert!(texts.ends_with(&["One.".to_string(), "Two.".to_string(), "Three and four.".to_string()]), "{texts:?}");
}

#[test]
fn text_that_ends_the_part_with_no_tag_after_it_is_kept() {
    let xml = body(&["<span class=\"verse\">No tag after this text"], &[]);
    assert!(xml.contains("No tag after this text</w:t>"), "{xml}");
}

#[test]
fn bare_text_between_blocks_is_not_part_of_either_block() {
    let xml = body(&["<p class=\"ulb-text\">Before</p>Between<p class=\"ulb-text\">After</p>"], &[]);
    let p: Vec<(String, String)> = paragraphs(&xml).into_iter().filter(|(_, t)| ["Before", "Between", "After"].contains(&t.as_str())).collect();
    assert_eq!(p, [("UlbText".into(), "Before".into()), ("Normal".into(), "Between".into()), ("UlbText".into(), "After".into())]);
}

#[test]
fn a_verse_of_a_right_to_left_part_is_a_bidi_paragraph_and_a_left_to_right_one_is_not() {
    let rtl = body(&[VERSE], &[true]);
    let ltr = body(&[VERSE], &[false]);
    let own = |xml: &str| xml.split("<w:p>").find(|p| p.contains("Jude, a servant")).unwrap().to_string();
    assert!(own(&rtl).contains("<w:pStyle w:val=\"Normal\"/><w:bidi/>"), "{}", own(&rtl));
    assert!(!own(&ltr).contains("w:bidi"), "{}", own(&ltr));
}

#[test]
fn a_document_with_no_bare_text_is_unchanged_by_it() {
    // every part is a block: nothing is added, and white space between blocks stays no paragraph
    let parts = ["<h1 class=\"resource-title\">Jude 1:1</h1>\n", "\n<p class=\"ulb-text\">Text</p>\n  \n"];
    let styles: Vec<String> = paragraphs(&body(&parts, &[])).into_iter().map(|(s, _)| s).collect();
    assert_eq!(styles, ["Heading1", "UlbText"]);
}
