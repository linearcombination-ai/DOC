#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The footer's "Generated on ..." line in the Word file: a tab, "Page n of N", a tab, the line at 10 pt, on the `Footer` style's centre and right stops (STET's and Passages'
//! footer paragraph, with DOC's "Page n of N" in the middle). Left to right, right to left, and the footer without the line (byte for byte as it was). Markup only: the look
//! in Word is a hand test; the stops themselves are `doc-look`'s `Footer` style (tests/golden in doc-look), and the byte comparison with the Python twin is `tests/golden.rs`.

use doc_docx::{build_docx, Job};

fn files(label: Option<&str>, footer: Option<&str>, generated: Option<&str>) -> Vec<(String, String)> {
    let parts: &[&str] = &[r#"<h1 class="resource-title">Notes</h1><p class="ulb-text">text</p>"#];
    let (zip, _) = build_docx(&Job { book: "Jude", title1: "One", title2: "", year: 2026, parts, books: &[], page_footer: footer, generated_on: generated, label_lang: label, rtl: &[] }).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
    (0..z.len())
        .map(|i| {
            let mut f = z.by_index(i).unwrap();
            let mut b = Vec::new();
            std::io::Read::read_to_end(&mut f, &mut b).unwrap();
            (f.name().map(|n| n.to_string()).expect("name"), String::from_utf8_lossy(&b).into_owned())
        })
        .collect()
}

fn part<'a>(files: &'a [(String, String)], name: &str) -> &'a str {
    &files.iter().find(|f| f.0 == name).unwrap_or_else(|| panic!("no {name}")).1
}

/// The text of the `w:t` runs of a footer paragraph, and where the tabs fall among them.
fn shape(footer: &str) -> String {
    let mut out = String::new();
    let mut rest = footer;
    while let Some(at) = rest.find('<') {
        let tail = &rest[at..];
        if tail.starts_with("<w:tab/>") {
            out.push('→');
        } else if tail.starts_with("<w:instrText") {
            let end = tail.find("</w:instrText>").unwrap();
            let instr = tail[..end].rsplit('>').next().unwrap().trim();
            out.push_str(if instr.starts_with("NUMPAGES") { "{N}" } else { "{P}" });
        } else if tail.starts_with("<w:t ") || tail.starts_with("<w:t>") {
            let start = tail.find('>').unwrap() + 1;
            let end = tail.find("</w:t>").unwrap();
            let text = &tail[start..end];
            // the cached field results ("1") are not words
            if text != "1" {
                out.push_str(text);
            }
        }
        rest = &rest[at + 1..];
    }
    out
}

#[test]
fn the_footer_is_a_tab_the_page_text_a_tab_and_the_line_at_ten_points() {
    let f = files(None, None, Some("Generated on 12/08/2026 09:05:07"));
    let footer = part(&f, "word/footer2.xml");
    assert_eq!(shape(footer), "→Page {P} of {N}→Generated on 12/08/2026 09:05:07");
    // the Footer style's stops place the tabs: the paragraph adds none of its own and is not centred (a centred line shifts the stops)
    assert!(footer.contains(r#"<w:pStyle w:val="Footer"/>"#), "{footer}");
    assert!(!footer.contains("<w:tabs>") && !footer.contains("w:jc "), "no tab stop and no alignment of its own: {footer}");
    assert!(!footer.contains("<w:bidi/>"), "a left-to-right document's footer is not bidi");
    // the line is 10 pt (20 half-points), the page text keeps the style's size; the logo is still anchored in the paragraph
    assert!(footer.contains(r#"<w:rPr><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr><w:t xml:space="preserve">Generated on 12/08/2026 09:05:07</w:t>"#), "{footer}");
    assert_eq!(footer.matches(r#"w:val="20""#).count(), 2, "only the line is 10 pt");
    assert!(footer.contains("<wp:anchor"), "the logo stays");
    // the title page's footer (the first section) is the logo alone, as in the proposed format
    let cover = part(&f, "word/footer1.xml");
    assert!(!cover.contains("Generated") && !cover.contains("PAGE"), "{cover}");
}

#[test]
fn the_footer_without_the_line_is_the_one_it_was() {
    let with_none = files(None, None, None);
    let footer = part(&with_none, "word/footer2.xml");
    assert_eq!(shape(footer), "Page {P} of {N}");
    assert!(footer.contains(r#"<w:jc w:val="center"/>"#) && !footer.contains("<w:tab/>") && !footer.contains("Generated"));
}

#[test]
fn a_right_to_left_document_has_a_bidi_footer_so_the_stops_are_read_from_the_right() {
    // the Arabic draft's words: "Page n of N" and "Generated on" (both DOC's own); the timestamp keeps its Western digits
    let footer_words = "الصفحة \u{1} من \u{2}";
    let line = "تاريخ الإنشاء: 2026-12-08 09:05:07";
    let f = files(Some("arb"), Some(footer_words), Some(line));
    let footer = part(&f, "word/footer2.xml");
    assert!(footer.contains(r#"<w:pPr><w:pStyle w:val="Footer"/><w:bidi/></w:pPr>"#), "{footer}");
    // the order in the file is the same as in a left-to-right document: tab, page text, tab, line; Word reads it from the right, so the line ends at the left margin and the logo
    // (anchored at the right) stays at the other end
    let flat = shape(footer);
    assert!(flat.starts_with('→') && flat.matches('→').count() == 2 && flat.ends_with("2026-12-08 09:05:07"), "{flat}");
    let order: Vec<usize> = ["{P}", "{N}", "2026-12-08"].iter().map(|s| flat.find(s).unwrap_or_else(|| panic!("{s} in {flat}"))).collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{flat}");
    // the Arabic words of the line are Arabic-script runs (face and language), at 10 pt; the digits are plain Western digits
    assert!(footer.contains(r#"w:val="20""#) && footer.contains("<w:rtl/>"), "{footer}");
    assert!(footer.contains("2026-12-08 09:05:07") && !footer.contains('٠') && !footer.contains('٢'), "Western digits");
}

#[test]
fn chinese_and_other_left_to_right_label_languages_write_the_line_like_english() {
    for line in ["生成时间：2026-12-08 09:05:07", "Généré le 08/12/2026 09:05:07", "Создано 08.12.2026 09:05:07"] {
        let f = files(Some("zh"), Some("第\u{1}页，共\u{2}页"), Some(line));
        let footer = part(&f, "word/footer2.xml");
        assert!(!footer.contains("<w:bidi/>"), "{line}");
        assert_eq!(shape(footer), format!("→第{{P}}页，共{{N}}页→{line}"), "{line}");
    }
}

#[test]
fn the_line_is_escaped() {
    let f = files(None, None, Some("Generated on <12> & \"x\""));
    let footer = part(&f, "word/footer2.xml");
    assert!(footer.contains("Generated on &lt;12&gt; &amp;"), "{footer}");
    assert!(!footer.contains("<12>"));
}
