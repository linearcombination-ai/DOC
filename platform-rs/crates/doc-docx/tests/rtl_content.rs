#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Step B2 of the right-to-left groundwork: the Word writer's content direction. A part whose text is right to left (`Job::rtl`, set from the heart language's direction by the
//! interleaver) has `w:bidi` on every paragraph, its verse numbers fenced with right-to-left marks, and nothing else of the body changes (the styles' indents, list numbering and
//! alignment are start-relative, so `w:bidi` alone mirrors them). Left-to-right parts are the bytes they were. Sample strings and a made-up flag only; not opened in Word: the schema's
//! order of the properties is checked here, how Word draws them is the hand test.

use doc_docx::{build_docx, Job};

const MARK: char = '\u{200F}';

fn build(parts: &[&str], rtl: &[bool], label: Option<&str>) -> Vec<(String, String)> {
    let (zip, _) = build_docx(&Job { book: "Jude", title1: "One", title2: "Two", year: 2026, parts, books: &[], page_footer: None, label_lang: label, rtl }).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
    (0..z.len())
        .map(|i| {
            let mut f = z.by_index(i).unwrap();
            let mut b = Vec::new();
            std::io::Read::read_to_end(&mut f, &mut b).unwrap();
            (f.name().map(|n| n.to_string()).expect("name"), String::from_utf8_lossy(&b).to_string())
        })
        .collect()
}

fn part<'a>(files: &'a [(String, String)], name: &str) -> &'a str {
    &files.iter().find(|f| f.0 == name).unwrap_or_else(|| panic!("no {name}")).1
}

/// One right-to-left part of every kind of paragraph the writer knows: a resource title, a line space, the chapter number (a drop-cap frame), prose with verse numbers (one
/// verse ends in a Latin run and the next begins with one), poetry, an indented note, a heading, a numbered list, a bullet list and the verse notice.
const RTL_TEXT: &str = concat!(
    r#"<h1 class="resource-title">العهد الجديد</h1><p class="line-space"></p>"#,
    r#"<p class="ulb-chapter-num">1</p>"#,
    r#"<p class="ulb-text"><sup class="vn">1</sup>في البدء كان الكلمة، انظر USFM. <sup class="vn">2</sup>Alkitab كل شيء به كان <sup class="vn">3</sup>وفيه 2026</p>"#,
    r#"<p class="ulb-poetry-1"><sup class="vn">4</sup>شعر</p><p class="ulb-poetry-2">شعر آخر</p>"#,
    r#"<h4 class="tn-note">ملاحظة</h4><p class="indented">نص مُزاح</p>"#,
    r#"<ol><li class="num-2">أول</li><li class="num-2">ثان</li></ol><ul><li class="bullet-3">نقطة</li></ul>"#,
    r#"<p class="verse-notice">لم يعثر على نص الآيات.</p>"#,
);

const LTR_TEXT: &str = r#"<h1 class="resource-title">Notes</h1><p class="ulb-text"><sup class="vn">1</sup>In the beginning</p><ul><li class="bullet-3">One</li></ul>"#;

/// The paragraphs of the body (between the front matter and the end), as their XML.
fn paragraphs(doc: &str) -> Vec<&str> {
    let body_start = doc.find("<w:pStyle w:val=\"Heading1\"/>").expect("content");
    let from = doc[..body_start].rfind("<w:p>").unwrap();
    doc[from..].split("<w:p>").skip(1).map(|p| &p[..p.find("</w:p>").unwrap()]).collect()
}

#[test]
fn a_document_with_no_right_to_left_part_is_byte_for_byte_what_it_was() {
    let base = build(&[LTR_TEXT, RTL_TEXT], &[], None);
    assert_eq!(build(&[LTR_TEXT, RTL_TEXT], &[false, false], None), base);
    assert_eq!(build(&[LTR_TEXT, RTL_TEXT], &[false], None), base);
    let doc = part(&base, "word/document.xml");
    assert!(!doc.contains("<w:bidi/>") && !doc.contains(MARK), "no flag, no direction written");
}

#[test]
fn every_paragraph_of_a_right_to_left_part_is_bidi_in_the_schemas_order_and_a_left_to_right_part_is_not() {
    let files = build(&[LTR_TEXT, RTL_TEXT], &[false, true], None);
    let doc = part(&files, "word/document.xml");
    let all = paragraphs(doc);
    // the left-to-right part: its three paragraphs (title, text, list item), none bidi
    let (ltr, rtl) = all.split_at(3);
    assert!(ltr.iter().all(|p| !p.contains("<w:bidi/>")), "{ltr:?}");
    // the right-to-left part: the resource title, the line space, the chapter number, the prose, two poems, a heading, an indented note, three list items and the notice
    assert_eq!(rtl.len(), 12, "{rtl:?}");
    for p in rtl {
        assert_eq!(p.matches("<w:bidi/>").count(), 1, "one bidi: {p}");
        // after the properties that precede it in the schema (pStyle, keepNext, framePr, numPr), and nothing that must follow it (spacing, ind, jc) is written before it
        let ppr = &p[..p.find("</w:pPr>").unwrap()];
        assert!(ppr.ends_with("<w:bidi/>") || ppr.ends_with("<w:bidi/></w:pPr>") || ppr.contains("<w:bidi/><w:sectPr>"), "{ppr}");
        for later in ["<w:spacing", "<w:ind ", "<w:jc ", "<w:tabs"] {
            assert!(!ppr.contains(later), "{later} in {ppr}");
        }
    }
    let chapter = rtl.iter().find(|p| p.contains("UlbChapterNumber")).unwrap();
    assert!(chapter.contains(r#"<w:pPr><w:pStyle w:val="UlbChapterNumber"/><w:keepNext/><w:framePr w:dropCap="drop" w:lines="2" w:hSpace="72" w:wrap="around" w:vAnchor="text" w:hAnchor="text"/><w:bidi/></w:pPr>"#), "{chapter}");
    let item = rtl.iter().find(|p| p.contains("ListNumber2")).unwrap();
    assert!(item.contains(r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val=""#) && item.contains(r#"/></w:numPr><w:bidi/></w:pPr>"#), "{item}");
    // the notice and the title of a part that is right to left are bidi whatever the label language
    assert!(rtl.iter().filter(|p| p.contains("<w:pStyle w:val=\"Heading1\"/>")).all(|p| p.contains("<w:bidi/>")));
    assert_eq!(files.len(), build(&[LTR_TEXT, RTL_TEXT], &[], None).len(), "no part is added or lost");
}

#[test]
fn a_verse_number_in_a_right_to_left_part_is_fenced_by_right_to_left_marks_and_nowhere_else() {
    let files = build(&[LTR_TEXT, RTL_TEXT], &[false, true], None);
    let doc = part(&files, "word/document.xml");
    // the four verse numbers of the right-to-left part, each between two marks, in a run of its own (the VerseNumber character style)
    for n in ["1", "2", "3", "4"] {
        let want = format!("{MARK}{n}{MARK}</w:t>");
        assert!(doc.contains(&want), "{n}");
    }
    assert_eq!(doc.matches(MARK).count(), 8, "two per verse number, no other mark");
    let run = doc.find(&format!("{MARK}2{MARK}")).unwrap();
    let start = doc[..run].rfind("<w:r>").unwrap();
    assert!(doc[start..run].contains(r#"<w:rStyle w:val="VerseNumber"/>"#), "the fenced number is the verse number's run: {}", &doc[start..run]);
    // the left-to-right part's verse number (and the notice, titles, text) have no mark
    let ltr_at = doc.find("In the beginning").unwrap();
    let ltr_run = doc[..ltr_at].rfind("<w:r>").unwrap();
    let before = doc[..ltr_at].rfind("<w:p>").unwrap();
    assert!(!doc[before..ltr_run].contains(MARK));
    // the text of the verses is untouched
    // (a Latin run and an Arabic run are runs of their own: the Latin one is in the default face, see `script::segments`)
    assert!(doc.contains(">USFM. </w:t>") && doc.contains(">Alkitab </w:t>") && doc.contains("انظر ") && doc.contains("كل شيء به كان "));
}

#[test]
fn a_verse_number_run_in_a_right_to_left_part_is_itself_right_to_left_and_a_left_to_right_one_is_unchanged() {
    // Word 2013 laid the number out by its run's own direction: with only the marks the 2 sat left of a Latin word that begins the verse. The run carries `w:rtl` (after the style, as the
    // schema orders them) and keeps its marks; the same condition as the paragraph's `w:bidi`
    let files = build(&[LTR_TEXT, RTL_TEXT], &[false, true], None);
    let doc = part(&files, "word/document.xml");
    let want = format!(r#"<w:r><w:rPr><w:rStyle w:val="VerseNumber"/><w:rtl/></w:rPr><w:t xml:space="preserve">{MARK}2{MARK}</w:t></w:r>"#);
    assert!(doc.contains(&want), "{doc}");
    assert_eq!(doc.matches(r#"<w:rStyle w:val="VerseNumber"/><w:rtl/>"#).count(), 4, "each of the part's four numbers, no other run");
    // the paragraph that holds verse 2 is bidi, and the Latin run after the number has no run properties
    let at = doc.find(&want).unwrap();
    assert!(doc[..at].rfind("<w:p>").map(|p| doc[p..at].contains("<w:bidi/>")).unwrap());
    assert!(doc[at..].contains(r#"<w:r><w:t xml:space="preserve">Alkitab </w:t></w:r>"#));
    // the left-to-right part's number: the style only, no mark, no w:rtl
    assert!(doc.contains(r#"<w:r><w:rPr><w:rStyle w:val="VerseNumber"/></w:rPr><w:t xml:space="preserve">1</w:t></w:r>"#));
    let ltr = build(&[LTR_TEXT], &[false], None);
    assert!(!part(&ltr, "word/document.xml").contains("<w:rtl/>"));
    // a right-to-left part's other runs are as before: the Arabic text carries its own w:rtl, the label set's English does not change this
    let en = build(&[RTL_TEXT], &[true], None);
    assert_eq!(part(&en, "word/document.xml").matches(r#"<w:rStyle w:val="VerseNumber"/><w:rtl/>"#).count(), 4);
}

#[test]
fn the_label_paragraphs_and_the_parts_agree_when_both_are_right_to_left() {
    // a Persian label set with a right-to-left part: the title page keeps its B1 markup, the part is bidi throughout, and nothing is written twice
    let files = build(&[RTL_TEXT], &[true], Some("fa"));
    let doc = part(&files, "word/document.xml");
    for p in paragraphs(doc) {
        assert!(p.matches("<w:bidi/>").count() <= 1, "{p}");
    }
    assert!(doc.contains(r#"<w:pPr><w:pStyle w:val="Heading1"/><w:bidi/></w:pPr>"#));
    // an English-labelled document with a right-to-left part is bidi in the part and in no label paragraph
    let en = build(&[RTL_TEXT], &[true], None);
    assert!(!part(&en, "word/document.xml").contains(r#"<w:pPr><w:pStyle w:val="Title"/><w:bidi/>"#));
}

#[test]
fn what_makes_start_relative_marks_right_is_in_the_style_table_alignment_indent_and_numbering_are_start_edges() {
    let files = build(&[RTL_TEXT], &[true], None);
    let styles = part(&files, "word/styles.xml");
    // the only paragraph alignments the table writes are centre (Title, resource title); none says left or right, which a bidi paragraph would read as start and end
    assert!(!styles.contains(r#"<w:jc w:val="left"/>"#) && !styles.contains(r#"<w:jc w:val="right"/>"#), "a physical alignment would need a mirror");
    assert!(styles.contains(r#"<w:jc w:val="center"/>"#));
    // the content styles' tab stops: only the header and the footer's physical ones (and a clear), none in a content paragraph
    let content_tabs = styles.matches("<w:tabs>").count();
    assert!(content_tabs <= 3, "{content_tabs}: the header, the footer and the bullet's clear");
    // list numbering levels left-aligned with a left indent: start edge and start indent in a bidi paragraph
    let numbering = part(&files, "word/numbering.xml");
    assert!(numbering.contains(r#"<w:lvlJc w:val="left"/>"#) && numbering.contains(r#"<w:ind w:left="720" w:hanging="360"/>"#));
    assert!(!numbering.contains(r#"<w:lvlJc w:val="right"/>"#));
}

/// The section's properties are written as before: one column, no `w:bidi`. The Word writer never writes columns (the interleaver's `contained_in_two_column_section` flag is
/// read by neither the Word nor the PDF writer: grep shows only the model and the interleaver), so there is no column order to mirror; a section `w:bidi` would sit after `w:cols`
/// (before `w:rtlGutter`) and changes nothing for a single column with no gutter, so it is not written, and a writer that adds columns must add it with them.
#[test]
fn the_sections_of_a_right_to_left_document_have_one_column_and_no_section_direction() {
    let files = build(&[LTR_TEXT, RTL_TEXT], &[false, true], None);
    let doc = part(&files, "word/document.xml");
    assert!(doc.matches("<w:sectPr>").count() >= 2);
    assert!(!doc.contains("<w:cols w:num"), "no multi-column section is written");
    assert_eq!(doc.matches(r#"<w:cols w:space="720"/>"#).count(), doc.matches("<w:sectPr>").count());
    let mut rest = doc;
    while let Some(at) = rest.find("<w:sectPr>") {
        let end = rest[at..].find("</w:sectPr>").unwrap();
        assert!(!rest[at..at + end].contains("<w:bidi/>"), "{}", &rest[at..at + end]);
        rest = &rest[at + end..];
    }
}
