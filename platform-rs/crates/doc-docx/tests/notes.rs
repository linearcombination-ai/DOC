#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! A Bible chapter's footnotes and cross references in Word: the caller in the verse and at the head of the note (character style `NoteCaller`, a plain link to the other),
//! the note paragraph (`NoteText`, its reference in bold and a quotation in italic), the bookmark at the note, and in a right-to-left part the fence of the callers and the
//! reference by U+200F, `w:bidi` for every paragraph (the part's direction, not the first letter's) and the script of each run of a note that mixes scripts.
//! Sample strings only; not opened in Word: how Word draws them is the hand test.

use doc_docx::{build_docx, Job};

const MARK: char = '\u{200F}';

fn build(parts: &[&str], rtl: &[bool], label: Option<&str>) -> (String, Vec<String>) {
    let (zip, built) = build_docx(&Job { book: "John", title1: "One", title2: "Two", year: 2026, parts, books: &[], page_footer: None, generated_on: None, label_lang: label, rtl }).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
    let mut f = z.by_name("word/document.xml").unwrap();
    let mut b = Vec::new();
    std::io::Read::read_to_end(&mut f, &mut b).unwrap();
    (String::from_utf8_lossy(&b).to_string(), built.warnings)
}

fn chapter(text: &str) -> String {
    let caller = r##"<sup class="doc-note-caller" id="footnote-caller-x-ulb-jhn-1-1"><a class="doc-xref" href="#footnote-target-x-ulb-jhn-1-1">1</a></sup>"##;
    let target = r##"<sup class="doc-note-caller" id="footnote-target-x-ulb-jhn-1-1"><a class="doc-xref" href="#footnote-caller-x-ulb-jhn-1-1">1</a></sup>"##;
    format!(
        "<p class=\"ulb-chapter-num\">1</p>\n<p class=\"ulb-text\"><sup class=\"vn\">1</sup>Word{caller} word</p>\n<p class=\"doc-note\">{target} <b class=\"doc-note-ref\">1:1</b> {text}</p>\n"
    )
}

fn paragraph_of<'a>(doc: &'a str, needle: &str) -> &'a str {
    let at = doc.find(needle).unwrap_or_else(|| panic!("no {needle}"));
    let from = doc[..at].rfind("<w:p>").unwrap();
    &doc[from..from + doc[from..].find("</w:p>").unwrap()]
}

#[test]
fn a_left_to_right_note_is_a_note_text_paragraph_with_callers_links_and_a_bookmark() {
    let part = chapter("Or <i>servants</i> of the word");
    let (doc, warnings) = build(&[&part], &[false], None);
    assert!(warnings.is_empty(), "{warnings:?}");
    let verse = paragraph_of(&doc, "word</w:t>");
    assert!(verse.contains(r#"<w:pStyle w:val="UlbText"/>"#));
    // the caller in the verse is a link to the note, in the NoteCaller style (no blue, no underline), and its paragraph holds the bookmark the note's link points back to
    assert!(verse.contains(r#"<w:hyperlink w:anchor="#) && verse.contains(r#"<w:r><w:rPr><w:rStyle w:val="NoteCaller"/></w:rPr><w:t xml:space="preserve">1</w:t></w:r></w:hyperlink>"#), "{verse}");
    assert!(verse.contains("<w:bookmarkStart "), "{verse}");
    let note = paragraph_of(&doc, "servants");
    assert!(note.contains(r#"<w:pStyle w:val="NoteText"/>"#) && note.contains("<w:bookmarkStart "), "{note}");
    assert!(note.contains(r#"<w:rPr><w:b/></w:rPr><w:t xml:space="preserve">1:1</w:t>"#), "the reference is bold: {note}");
    assert!(note.contains(r#"<w:rPr><w:i/></w:rPr><w:t xml:space="preserve">servants</w:t>"#), "the quotation is italic: {note}");
    assert!(!note.contains("<w:bidi/>") && !doc.contains(MARK) && !doc.contains("<w:rtl/>"), "a left-to-right part has no direction marks");
    // the link anchors and the bookmarks agree: each anchor is a bookmark of the document
    let anchors: Vec<&str> = doc.split("w:anchor=\"").skip(1).map(|s| &s[..s.find('"').unwrap()]).collect();
    assert_eq!(anchors.len(), 2);
    for a in anchors {
        assert!(doc.contains(&format!("w:name=\"{a}\"")), "{a}");
    }
    // the verse number is still a VerseNumber run: the caller did not take its style
    assert!(verse.contains(r#"<w:rStyle w:val="VerseNumber"/>"#));
}

#[test]
fn a_cross_reference_caller_in_a_note_paragraph_without_a_link_is_the_caller_style_too() {
    let part = "<p class=\"ulb-text\"><sup class=\"vn\">1</sup>Text<sup class=\"doc-note-caller\" id=\"x\">*</sup> more</p>\n<p class=\"doc-note\"><sup class=\"doc-note-caller\">*</sup> <b class=\"doc-note-ref\">1:1</b> Acts 1:1</p>\n";
    let (doc, _) = build(&[part], &[false], None);
    assert_eq!(doc.matches(r#"<w:rStyle w:val="NoteCaller"/>"#).count(), 2);
    assert!(doc.contains(">*</w:t>"));
}

/// An Arabic, an Urdu and a Persian note, each with a Greek word and a Latin word in it: the paragraphs are bidi from the part (the note's first letter is not what decides), the
/// callers and the reference are fenced, the quotation is not italic (the script has none), and each script's run names its own face.
#[test]
fn a_note_in_a_right_to_left_part_is_bidi_fenced_and_has_a_run_per_script() {
    let cases = [
        ("ar", "ملاحظة: الكلمة اليونانية <i>λόγος</i> تعني Word"),
        ("ur", "نوٹ: یونانی لفظ <i>λόγος</i> کا مطلب Word ہے"),
        ("fa", "یادداشت: واژهٔ یونانی <i>λόγος</i> یعنی Word"),
        // a note that begins with a Latin word: the part's direction, not the first letter, decides
        ("ar", "Word ثم نص عربي <i>λόγος</i>"),
    ];
    for (lang, text) in cases {
        let part = chapter(text);
        let (doc, warnings) = build(&[&part], &[true], Some(lang));
        assert!(warnings.is_empty(), "{lang}: {warnings:?}");
        let verse = paragraph_of(&doc, "word</w:t>");
        let note = paragraph_of(&doc, "1:1");
        for (name, p) in [("verse", verse), ("note", note)] {
            assert!(p.contains("<w:bidi/>"), "{lang} {name}: {p}");
        }
        // the caller in the verse, the caller at the head of the note and the reference: each is fenced, in a run that is itself right to left
        let fenced = format!(r#"<w:rStyle w:val="NoteCaller"/><w:rtl/></w:rPr><w:t xml:space="preserve">{MARK}1{MARK}</w:t>"#);
        assert_eq!(doc.matches(&fenced).count(), 2, "{lang}: the two callers");
        assert!(doc.contains(&format!("{MARK}1:1{MARK}</w:t>")), "{lang}: the reference");
        assert_eq!(doc.matches(MARK).count(), 2 * 3 + 2, "{lang}: the verse number, two callers and the reference, two marks each, no other");
        // the quotation is upright in a right-to-left part and the reference is bold
        assert!(!note.contains("<w:i/>") && !note.contains("<w:iCs/>"), "{lang}: {note}");
        assert!(note.contains("<w:b/>"), "{lang}: the reference is bold");
        // the Greek and Latin words are runs of their own in the default face, the Arabic-script text around them is a complex-script run that is right to left
        assert!(note.contains(r#"<w:r><w:t xml:space="preserve">λόγος</w:t></w:r>"#), "{lang}: {note}");
        assert!(note.contains("<w:rtl/><w:cs/>") && note.contains(&format!(r#"<w:lang w:bidi="{lang}"#)), "{lang}: the Arabic-script text is a complex-script run: {note}");
    }
}

#[test]
fn a_left_to_right_part_of_a_right_to_left_document_has_no_marks_in_its_notes() {
    let part = chapter("Or <i>servants</i> of the word");
    let (doc, _) = build(&[&part, &part], &[false, true], Some("ar"));
    // the first (left-to-right) copy of the note is not bidi and not fenced; the second one is
    let notes: Vec<&str> = doc.split("<w:p>").filter(|p| p.contains("servants")).collect();
    assert_eq!(notes.len(), 2);
    assert!(!notes[0].contains("<w:bidi/>") && !notes[0].contains(MARK), "{}", notes[0]);
    assert!(notes[1].contains("<w:bidi/>") && notes[1].contains(MARK), "{}", notes[1]);
}
