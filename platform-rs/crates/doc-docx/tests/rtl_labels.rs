#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Step B0 and B1 of the right-to-left groundwork: the writer is given the label language and each part's direction. Left-to-right output is byte for byte what it was; a
//! right-to-left label language (Arabic, Persian, Urdu) names its own `w:lang`, makes its label paragraphs `w:bidi` and the footer ordered from the right. Sample strings only
//! (no catalog draft of any Arabic-script language existed then). Not opened in Word: the markup is checked against the schema's element order here, the look in Word is a hand test.

use doc_docx::script::{label_language, starts_rtl};
use doc_docx::{build_docx, Job};

const FA_TITLE: &str = "فارسی: یادداشت‌های ترجمه";
const FA_FOOTER: &str = "صفحه \u{1} از \u{2}";

fn build(label: Option<&str>, rtl: &[bool], parts: &[&str], title: &str, footer: Option<&str>) -> Vec<(String, String)> {
    let (zip, _) = build_docx(&Job { book: "Jude", title1: title, title2: "", year: 2026, parts, books: &[], page_footer: footer, generated_on: None, label_lang: label, rtl }).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
    let mut out = Vec::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        let mut b = Vec::new();
        std::io::Read::read_to_end(&mut f, &mut b).unwrap();
        out.push((f.name().map(|n| n.to_string()).expect("name"), String::from_utf8_lossy(&b).to_string()));
    }
    out
}

fn part<'a>(files: &'a [(String, String)], name: &str) -> &'a str {
    &files.iter().find(|f| f.0 == name).unwrap_or_else(|| panic!("no {name}")).1
}

/// [`BODY`] with a Bible chapter number: the running header has its chapter field only when the document has a chapter paragraph
const BODY_WITH_CHAPTER: &[&str] = &[r#"<h1 class="resource-title">یادداشت‌ها</h1><p class="ulb-chapter-num">1</p><p class="ulb-text">سلام hello 12</p><p class="verse-notice">این زبان متن آیه ندارد.</p><h1 class="resource-title">Notes</h1>"#];
const BODY: &[&str] = &[r#"<h1 class="resource-title">یادداشت‌ها</h1><p class="ulb-text">سلام hello 12</p><p class="verse-notice">این زبان متن آیه ندارد.</p><h1 class="resource-title">Notes</h1>"#];

#[test]
fn left_to_right_output_is_byte_for_byte_the_same_whatever_label_language_or_direction_flag() {
    for title in ["Luke (English): Notes", FA_TITLE] {
        let base = build(None, &[], BODY, title, None);
        for label in ["en", "fr", "zh", "hi", "ur-Deva", "fa-Latn", "xx", ""] {
            assert_eq!(build(Some(label), &[], BODY, title, None), base, "{label:?} {title}");
        }
        // a part flagged left to right (or no flag at all) is the same bytes; the flag of a right-to-left part is written (tests/rtl_content.rs)
        assert_eq!(build(None, &[false], BODY, title, None), base);
        assert_eq!(build(None, &[false, false, false], BODY, title, None), base);
    }
}

#[test]
fn the_part_flags_are_counted() {
    let (_, built) = build_docx(&Job { book: "J", title1: "", title2: "", year: 2026, parts: &["<p>a</p>", "<p>b</p>", "<p>c</p>"], books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: &[true, false, true, true] }).unwrap();
    assert_eq!(built.rtl_parts, 2, "the flags beyond the parts are ignored");
}

#[test]
fn the_label_languages_are_arabic_persian_and_urdu_and_only_in_arabic_script() {
    for (code, tag) in [("arb", "ar"), ("ar", "ar"), ("ar-EG", "ar"), ("AR_sa", "ar"), ("fa", "fa-IR"), ("fa-IR", "fa-IR"), ("ur", "ur-PK"), ("ur-PK", "ur-PK"), ("ur-Arab", "ur-PK")] {
        assert_eq!(label_language(code).map(|l| l.arabic.lang), Some(tag), "{code}");
    }
    for no in ["en", "fr", "zh", "he", "ur-Deva", "fa-Latn", "pes", "ckb", "", "arbx"] {
        assert!(label_language(no).is_none(), "{no}");
    }
    // Urdu keeps the default face in Word (decision G3): Arial, as Arabic and Persian
    for c in ["arb", "fa", "ur"] {
        assert_eq!(label_language(c).unwrap().arabic.font, "Arial", "{c}");
    }
}

#[test]
fn a_paragraph_starts_right_to_left_by_its_first_letter() {
    assert!(starts_rtl(FA_TITLE));
    assert!(starts_rtl("12. سلام"));
    assert!(starts_rtl("\u{1} صفحه"));
    assert!(!starts_rtl("Luke: فارسی"));
    assert!(!starts_rtl("12 — 3"));
    assert!(!starts_rtl(""));
    assert!(!starts_rtl("日本語"));
}

#[test]
fn each_language_names_its_own_w_lang_in_runs_and_in_the_style_defaults() {
    for (label, tag) in [("arb", "ar"), ("fa", "fa-IR"), ("ur", "ur-PK")] {
        let f = build(Some(label), &[], BODY, FA_TITLE, Some(FA_FOOTER));
        let doc = part(&f, "word/document.xml");
        assert!(doc.contains(&format!(r#"<w:lang w:bidi="{tag}"/>"#)), "{label}");
        assert!(!doc.contains(r#"w:bidi="ar-SA""#), "{label}: no run keeps the generic tag");
        assert!(part(&f, "word/styles.xml").contains(&format!(r#"w:bidi="{tag}"/></w:rPr></w:rPrDefault>"#)), "{label}");
        assert!(part(&f, "word/footer2.xml").contains(&format!(r#"w:bidi="{tag}""#)), "{label}");
        // the face is in the font table with its macOS alternative
        assert!(part(&f, "word/fontTable.xml").contains(r#"<w:font w:name="Arial"><w:altName w:val="Geeza Pro"/></w:font>"#));
    }
    // no label language: the generic tag, as before
    let f = build(None, &[], BODY, FA_TITLE, Some(FA_FOOTER));
    assert!(part(&f, "word/document.xml").contains(r#"<w:lang w:bidi="ar-SA"/>"#));
}

#[test]
fn label_paragraphs_that_start_right_to_left_are_bidi_in_the_schemas_order_and_content_is_not() {
    let f = build(Some("fa"), &[], BODY, FA_TITLE, Some(FA_FOOTER));
    let doc = part(&f, "word/document.xml");
    // the title page paragraph and the resource title, the notice: bidi straight after the style
    assert!(doc.contains(r#"<w:pPr><w:pStyle w:val="Title"/><w:bidi/></w:pPr>"#), "{doc}");
    assert!(doc.contains(r#"<w:pPr><w:pStyle w:val="Heading1"/><w:bidi/></w:pPr>"#));
    assert!(doc.contains(r#"<w:pPr><w:pStyle w:val="Normal"/><w:bidi/>"#), "the notice (a section ends there, so more follows)");
    // the English resource title of the same document and the verse text are not bidi (content direction is not written in this step), nor the license block
    assert_eq!(doc.matches("<w:bidi/>").count(), 3, "{doc}");
    assert!(doc.contains(r#"<w:pPr><w:pStyle w:val="UlbText"/></w:pPr>"#));
    // the footer: bidi before the alignment, the counters in the order of the words
    let footer = part(&f, "word/footer2.xml");
    assert!(footer.contains(r#"<w:pPr><w:pStyle w:val="Footer"/><w:bidi/><w:jc w:val="center"/></w:pPr>"#), "{footer}");
    assert!(footer.find(r"PAGE  \* Arabic").unwrap() < footer.find("NUMPAGES").unwrap());
    // the running header paragraph stays left to right (its tab stops are physical; the fields are in the other order: tested below)
    assert!(!part(&f, "word/header2.xml").contains("<w:bidi/>"));
    // an English title in a Persian-labelled document is not bidi
    let en = build(Some("fa"), &[], &["<p>x</p>"], "Luke (English): Notes", None);
    assert!(!part(&en, "word/document.xml").contains("<w:bidi/>"));
    // a Persian title in a document with no label language: not bidi (that is the content's decision)
    assert!(!part(&build(None, &[], BODY, FA_TITLE, None), "word/document.xml").contains("<w:bidi/>"));
}

#[test]
fn the_run_properties_keep_the_schemas_order_and_the_notice_has_the_complex_script_twins() {
    // a document with no label language writes the notice italic, with the complex-script twins for Arabic-script text: the order of the schema
    let f = build(None, &[], BODY, FA_TITLE, None);
    let doc = part(&f, "word/document.xml");
    let order = ["<w:rFonts", "<w:i/>", "<w:iCs/>", "<w:color", "<w:sz ", "<w:szCs", "<w:rtl/>", "<w:cs/>", "<w:lang"];
    let notice = doc.split("<w:p>").find(|p| p.contains("w:i/")).expect("the notice paragraph");
    let positions: Vec<usize> = order.iter().map(|o| notice.find(o).unwrap_or_else(|| panic!("{o} in {notice}"))).collect();
    assert!(positions.windows(2).all(|w| w[0] < w[1]), "{positions:?} {notice}");
}

/// Upright verse notice (decision of the captain after seeing the italic Arabic of the PDF): in a document whose label language is right to left the notice's runs have no `w:i` and
/// no `w:iCs` (Arabic script has no italic; Word would shear the letters), but keep the grey, the 9 pt size and the complex-script size twin, in the schema's order; with no label
/// language, or one that is left to right, the notice is italic as always.
#[test]
fn the_verse_notice_is_upright_in_a_right_to_left_document_and_italic_in_any_other() {
    for label in ["ar", "arb", "fa", "ur"] {
        let f = build(Some(label), &[], BODY, FA_TITLE, None);
        let doc = part(&f, "word/document.xml");
        let notice = doc.split("<w:p>").find(|p| p.contains("767676")).expect("the notice paragraph");
        assert!(!notice.contains("<w:i/>") && !notice.contains("<w:iCs/>") && !notice.contains("<w:i "), "{label}: {notice}");
        let order = ["<w:rFonts", "<w:color w:val=\"767676\"/>", "<w:sz w:val=\"18\"/>", "<w:szCs w:val=\"18\"/>", "<w:rtl/>", "<w:cs/>", "<w:lang"];
        let positions: Vec<usize> = order.iter().map(|o| notice.find(o).unwrap_or_else(|| panic!("{o} in {notice}"))).collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]), "{label}: {positions:?} {notice}");
        // the other paragraphs of the document never had italic, and still have none
        assert_eq!(doc.matches("<w:i/>").count(), 0, "{label}");
    }
    for label in [None, Some("en"), Some("ur-Deva"), Some("fa-Latn")] {
        let doc = part(&build(label, &[], BODY, FA_TITLE, None), "word/document.xml").to_string();
        let notice = doc.split("<w:p>").find(|p| p.contains("767676")).expect("the notice paragraph");
        assert!(notice.contains("<w:i/>") && notice.contains("<w:iCs/>"), "{label:?}: {notice}");
    }
}

/// Persian writes the half-space (the zero width non-joiner U+200C) inside a word, and a label message carries it from the catalog into a Word run. The test follows it: the
/// segmenter treats it as neutral (it is not a letter and has no script), so it stays inside the run of the Arabic-script letters round it, and the word is not cut in two
/// runs (a cut would stop the joining of the letters before it: the half-space does its work by being between the letters in one shaped run). The footer, the title line and
/// the notice of a Persian document all keep it, in `w:t` text, escaped by nothing (it is a legal XML character). Whether Word draws it right is the hand test, but the
/// OOXML carries it exactly as the message has it.
#[test]
fn the_half_space_of_persian_stays_inside_one_run_of_the_word_it_is_in() {
    let files = build(Some("fa"), &[], BODY, "کتاب\u{200C}ها: یادداشت\u{200C}های ترجمه", Some("صفحه \u{1} از \u{2} فایل\u{200C}ها"));
    let doc = part(&files, "word/document.xml");
    for word in ["کتاب\u{200C}ها", "یادداشت\u{200C}های"] {
        let at = doc.find(word).unwrap_or_else(|| panic!("{word} is in the title line as it is"));
        let run_start = doc[..at].rfind("<w:r>").or_else(|| doc[..at].rfind("<w:r ")).expect("a run");
        let run_end = at + doc[at..].find("</w:r>").unwrap();
        assert!(doc[run_start..run_end].matches("<w:t").count() == 1, "{word} is in one run of one text element: {}", &doc[run_start..run_end]);
    }
    // the title line's Arabic-script letters on either side of the half-space are one segment (`segments`), so one run and one font
    let segs = doc_docx::script::segments("کتاب\u{200C}ها: یادداشت");
    assert_eq!(segs.len(), 1, "{segs:?}");
    let footer = files.iter().filter(|f| f.0.starts_with("word/footer")).map(|f| f.1.as_str()).collect::<String>();
    assert!(footer.contains("فایل\u{200C}ها"), "the footer message keeps its half-space: {footer}");
    // nothing escapes or drops it anywhere in the package
    for (name, xml) in &files {
        assert!(!xml.contains("&#x200C;") && !xml.contains("&#8204;"), "{name} escapes the half-space");
    }
}

/// Header and page-box sides (decision of the captain: a right-to-left document mirrors them, as the PDF does): the running header's three fields are the book, the resource and
/// the chapter from the left in a left-to-right document and the chapter, the resource and the book in a right-to-left one (the same physical tab stops, the paragraph is not
/// `w:bidi`), and the footer's logo is anchored at the right end of the column, as far outside the margin as the left-to-right one is at the left. Left-to-right documents are
/// byte for byte what they were (the first test of this file, and the goldens).
#[test]
fn a_right_to_left_document_has_the_book_at_the_right_of_the_header_and_the_logo_at_the_right_of_the_footer() {
    use doc_look::docx::tw;
    use doc_look::table::LOOK;
    let ltr = build(None, &[], BODY_WITH_CHAPTER, FA_TITLE, Some(FA_FOOTER));
    let rtl = build(Some("fa"), &[], BODY_WITH_CHAPTER, FA_TITLE, Some(FA_FOOTER));
    // header3.xml is the running header of the first resource title: book, tab, resource, tab, chapter field (left to right); chapter field, tab, resource, tab, book (right to left)
    let (h_ltr, h_rtl) = (part(&ltr, "word/header3.xml"), part(&rtl, "word/header3.xml"));
    let pos = |h: &str, needle: &str| h.find(needle).unwrap_or_else(|| panic!("{needle} in {h}"));
    assert!(pos(h_ltr, "Jude") < pos(h_ltr, "یادداشت") && pos(h_ltr, "یادداشت") < pos(h_ltr, "STYLEREF"), "{h_ltr}");
    assert!(pos(h_rtl, "STYLEREF") < pos(h_rtl, "یادداشت") && pos(h_rtl, "یادداشت") < pos(h_rtl, "Jude"), "{h_rtl}");
    assert_eq!(h_ltr.matches("<w:tab/>").count(), 2);
    assert_eq!(h_rtl.matches("<w:tab/>").count(), 2, "the same two tab characters: the stops of the Header style are physical and unchanged");
    assert!(!h_rtl.contains("<w:bidi/>"), "the header paragraph stays left to right, so its tab stops mean what they say");
    // the default header (header2) with no resource name: the same swap
    let (d_ltr, d_rtl) = (part(&ltr, "word/header2.xml"), part(&rtl, "word/header2.xml"));
    assert!(pos(d_ltr, "Jude") < pos(d_ltr, "STYLEREF") && pos(d_rtl, "STYLEREF") < pos(d_rtl, "Jude"));
    // the logo: left-to-right at -29633 EMU from the column's left edge; right-to-left at the column's width less the picture's, plus those 29633
    let pg = &LOOK.page;
    let offset = |xml: &str| -> i64 {
        let needle = "<wp:positionH relativeFrom=\"column\"><wp:posOffset>";
        let a = xml.find(needle).expect("an anchor") + needle.len();
        xml[a..a + xml[a..].find('<').unwrap()].parse().unwrap()
    };
    assert_eq!(offset(part(&ltr, "word/footer2.xml")), -29633);
    assert_eq!(offset(part(&ltr, "word/footer1.xml")), -29633);
    let body_column = (tw(pg.width_in) - tw(pg.left_in) - tw(pg.right_in)) * 635;
    let cover_column = (11907 - tw(pg.left_in) - tw(pg.right_in)) * 635;
    assert_eq!(offset(part(&rtl, "word/footer2.xml")), body_column - 1100667 + 29633);
    assert_eq!(offset(part(&rtl, "word/footer1.xml")), cover_column - 1100667 + 29633);
    // the right edge of the picture is where the left edge of the left-to-right one was, mirrored: 29633 EMU outside the right margin, in both footers
    assert_eq!(offset(part(&rtl, "word/footer2.xml")) + 1100667 - body_column, 29633);
    // nothing else of the two packages differs except the label-language markup the earlier tests describe; the parts without a header or a logo are equal
    for name in ["word/numbering.xml", "word/settings.xml"] {
        assert_eq!(part(&ltr, name), part(&rtl, name), "{name}");
    }
}

/// The title page line of an Arabic-script language that starts in Latin (`Urdu (اردو): …`): the writer fences the Arabic name with U+200E (`doc_look::html::fence_title_line`: Word's
/// bidi has no paired brackets, so the `)` between two right-to-left letters would be mirrored and drawn on the far side of the tail). The paragraph stays left to right (no
/// `w:bidi`) and the name is a right-to-left run of its own, the closing bracket, the mark, the colon and the space a plain run, the tail a right-to-left run. With a label language
/// or without one: the line decides. A line with no Arabic-script tail, or one that starts in Arabic script, is written as before.
#[test]
fn a_latin_first_title_line_with_an_arabic_name_before_arabic_text_is_four_runs_in_a_left_to_right_paragraph() {
    let line = "Urdu (\u{0627}\u{0631}\u{062f}\u{0648}): \u{06cc}\u{06c1}";
    for label in [Some("ur"), Some("fa"), None] {
        let f = build(label, &[], BODY, line, None);
        let doc = part(&f, "word/document.xml");
        assert!(doc.contains("<w:p><w:pPr><w:pStyle w:val=\"Title\"/></w:pPr><w:r><w:t xml:space=\"preserve\">Urdu \u{200E}(</w:t></w:r><w:r><w:rPr>"), "{label:?} {doc}");
        assert!(doc.contains("<w:t xml:space=\"preserve\">)\u{200E}: </w:t></w:r><w:r><w:rPr>"), "{label:?} {doc}");
        let title = &doc[doc.find("<w:p>").unwrap()..doc.find("</w:p>").unwrap()];
        assert_eq!((title.matches("<w:r>").count(), title.matches("<w:rtl/>").count(), title.matches("<w:bidi/>").count()), (4, 2, 0), "{label:?} {title}");
    }
    // no Arabic-script text after the name (a Latin frame: the `)` then takes the left-to-right direction by itself), or a line that starts in Arabic script: the bytes of a line
    // with no mark, and no `U+200E` anywhere
    for same in ["Urdu (\u{0627}\u{0631}): Translation Notes for Jude", "\u{0627}\u{0631} (Urdu): \u{06cc}\u{06c1}", "English (English): Notes for \u{06cc}\u{06c1}"] {
        let f = build(Some("ur"), &[], BODY, same, None);
        assert!(!part(&f, "word/document.xml").contains('\u{200E}'), "{same}");
    }
}
