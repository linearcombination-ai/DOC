#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The Rust writer against what the Python generator makes (tests/golden/, written by ci/docx_golden.py, checked in CI): every part of the package
//! equal byte for byte, in the same order, and the same warnings. Fixtures: two real core outputs (Matthew: Translation Notes and the Bible, in two
//! assembly orders), an edge-case document (entities, links and bookmarks, lists, sections, unknown tags and classes, comments, script), and the empty ones.

use doc_docx::{build_docx, Job};
use serde_json::Value;
use std::io::{Cursor, Read};

fn read(rel: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/{rel}", env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn parts_of(zip: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive = zip::ZipArchive::new(Cursor::new(zip)).expect("a zip archive");
    (0..archive.len())
        .map(|i| {
            let mut f = archive.by_index(i).expect("entry");
            let mut data = Vec::new();
            f.read_to_end(&mut data).expect("read");
            (f.name().map(|n| n.to_string()).expect("name"), data)
        })
        .collect()
}

fn first_difference(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()))
}

/// Removes `<w:tag .../>` elements (self-closing) from `xml`, counting them.
fn strip_empty_elements(xml: &str, tag: &str, count: &mut usize) -> String {
    let open = format!("<w:{tag}");
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(at) = rest.find(&open) {
        let after = &rest[at + open.len()..];
        // `<w:rtl/>` or `<w:rtl ...`: make sure the tag name ends here (not `<w:rtlX`)
        if !(after.starts_with('/') || after.starts_with(' ')) {
            out += &rest[..at + open.len()];
            rest = after;
            continue;
        }
        out += &rest[..at];
        let end = after.find("/>").expect("a self-closing element") + 2;
        *count += 1;
        rest = &after[end..];
    }
    out + rest
}

/// Adjacent runs of plain text with the same (empty) properties as one run: the writer splits a run where a script begins or ends, so that the Latin letters beside
/// Gujarati keep the default font; the Python generator makes one run of it.
fn merge_plain_runs(xml: &str) -> String {
    xml.replace(r#"</w:t></w:r><w:r><w:t xml:space="preserve">"#, "")
}

/// What the script-font mechanism adds to a package (round 10: text of a script the Latin face lacks names a face Word has for it): the `w:rFonts`, `w:rtl`, `w:cs` and
/// `w:lang` inside the run properties of the body and the headers, the runs split at script boundaries, and the font table part with its content type and
/// relationship. The Python generator, the source of the goldens, has none of it. Returns the package as the Python generator would write it and the number of things
/// removed (0 for a document with no such text, which must then be byte-identical without any removal).
fn without_script_fonts(parts: Vec<(String, Vec<u8>)>) -> (Vec<(String, Vec<u8>)>, usize) {
    let mut count = 0;
    count += parts.iter().filter(|(n, _)| n == "word/fontTable.xml").count();
    let out = parts
        .into_iter()
        .filter(|(n, _)| n != "word/fontTable.xml")
        .map(|(n, data)| {
            let run_part = n == "word/document.xml" || (n.starts_with("word/header") && n.ends_with(".xml"));
            if !run_part && n != "[Content_Types].xml" && n != "word/_rels/document.xml.rels" {
                return (n, data);
            }
            let mut s = String::from_utf8(data).expect("utf-8 part");
            if run_part {
                // only inside `w:rPr`: the styles' own `w:rFonts` and `w:lang` are not touched (and styles.xml is not a run part)
                let mut out = String::with_capacity(s.len());
                let mut rest = s.as_str();
                while let Some(at) = rest.find("<w:rPr>") {
                    let end = rest[at..].find("</w:rPr>").expect("a closed rPr") + at;
                    out += &rest[..at];
                    let mut inner = rest[at + "<w:rPr>".len()..end].to_string();
                    for tag in ["rFonts", "rtl", "cs", "lang"] {
                        inner = strip_empty_elements(&inner, tag, &mut count);
                    }
                    if !inner.is_empty() {
                        out += &format!("<w:rPr>{inner}</w:rPr>");
                    }
                    rest = &rest[end + "</w:rPr>".len()..];
                }
                s = out + rest;
            }
            for font_part in [r#"<Override PartName="/word/fontTable.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml"/>"#, r#"<Relationship Id="rIdFT" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/fontTable" Target="fontTable.xml"/>"#] {
                let before = s.len();
                s = s.replace(font_part, "");
                count += usize::from(s.len() != before);
            }
            (n, s.into_bytes())
        })
        .collect();
    (out, count)
}

fn check(name: &str) {
    let job: Value = serde_json::from_slice(&read(&format!("fixtures/{name}.json"))).expect("fixture json");
    let with_content: Vec<&Value> = job["parts"].as_array().expect("parts").iter().filter(|p| p["content"].is_string()).collect();
    let parts: Vec<&str> = with_content.iter().filter_map(|p| p["content"].as_str()).collect();
    let books: Vec<&str> = with_content.iter().map(|p| p["book_name"].as_str().unwrap_or("")).collect();
    let text = |k: &str| job[k].as_str().unwrap_or("").to_string();
    let (book, t1, t2) = (text("book"), text("title1"), text("title2"));
    let year = i32::try_from(job["year"].as_i64().expect("fixture year")).expect("year");
    // a fixture may carry the footer's "Generated on ..." line as printed (the Python generator is given the same text)
    let generated = job["generated_on"].as_str();
    let (zip, built) = build_docx(&Job { book: &book, title1: &t1, title2: &t2, year, parts: &parts, books: &books, page_footer: None, generated_on: generated, label_lang: None, rtl: &[] }).expect("build");
    let want = parts_of(&read(&format!("golden/{name}.docx")));
    let (got, script_markup) = without_script_fonts(parts_of(&zip));
    // both sides with adjacent plain runs joined (the writer splits a run at a script boundary: Latin letters beside Gujarati keep the default font)
    let join = |parts: Vec<(String, Vec<u8>)>| -> Vec<(String, Vec<u8>)> {
        parts.into_iter().map(|(n, d)| if n == "word/document.xml" || n.starts_with("word/header") { (n, merge_plain_runs(&String::from_utf8(d).expect("utf-8")).into_bytes()) } else { (n, d) }).collect()
    };
    let (want, got) = (join(want), join(got));
    // only a document with text of such a script differs from Python's in this way: the fixtures with none are byte-identical without the removal
    assert_eq!(script_markup > 0, name == "edge", "{name}: {script_markup} script-font elements (only the edge fixture has Japanese text)");
    assert_eq!(want.iter().map(|p| &p.0).collect::<Vec<_>>(), got.iter().map(|p| &p.0).collect::<Vec<_>>(), "{name}: the parts differ in name or order");
    for ((n, w), (_, g)) in want.iter().zip(&got) {
        assert!(w == g, "{name}: {n} differs (python {} bytes, core {} bytes, first difference at byte {}):\n python …{}…\n core   …{}…", w.len(), g.len(), first_difference(w, g), {
            let at = first_difference(w, g).saturating_sub(80);
            String::from_utf8_lossy(&w[at..(at + 200).min(w.len())]).into_owned()
        }, {
            let at = first_difference(w, g).saturating_sub(80);
            String::from_utf8_lossy(&g[at..(at + 200).min(g.len())]).into_owned()
        });
    }
    let mut warnings = built.warnings.clone();
    warnings.sort();
    warnings.dedup();
    let want_warnings: Vec<String> = serde_json::from_slice(&read(&format!("golden/{name}.warnings.json"))).expect("warnings json");
    assert_eq!(warnings, want_warnings, "{name}: warnings");
}

#[test]
fn matthew_proposed_look() {
    check("matthew-proposed")
}

#[test]
fn matthew_other_assembly_order() {
    check("matthew-blo")
}

/// The verse layouts' parts: a verse is `<span class="verse"><span class="verse">text</span></span>` with no block around it. Text outside any block is a Normal paragraph (as html4docx
/// writes it), stripped, one per part; the Python generator makes the same bytes.
#[test]
fn text_outside_a_block_is_a_paragraph_as_in_the_verse_layouts() {
    check("verse-layout")
}

/// A verse layout with a verse's own notes: the verse is a bare span (a paragraph of the Normal style) that holds the caller, its notes are a part of their own after it.
#[test]
fn a_verse_layout_with_notes_is_the_pythons_document() {
    check("verse-layout-notes")
}

/// A book with footnotes and a cross reference (two chapters of Luke in the look shape, `ulb_chapter_html_with`'s): the callers, the note paragraphs, the links between them
/// and the bookmarks are byte for byte what the Python twin writes.
#[test]
fn a_book_with_notes_is_the_pythons_document() {
    check("notes")
}

#[test]
fn edge_cases() {
    check("edge")
}

#[test]
fn a_book_name_title_shares_the_section_of_the_resource_title_after_it() {
    check("multibook")
}

#[test]
fn each_languages_section_names_its_own_book_in_the_header() {
    check("languages");
    // and what the golden is for: Cebuano's resources under "Lucas", English's under "Luke", a nameless part keeps the one before it
    let job: Value = serde_json::from_slice(&read("fixtures/languages.json")).expect("fixture json");
    let with_content: Vec<&Value> = job["parts"].as_array().expect("parts").iter().filter(|p| p["content"].is_string()).collect();
    let parts: Vec<&str> = with_content.iter().filter_map(|p| p["content"].as_str()).collect();
    let books: Vec<&str> = with_content.iter().map(|p| p["book_name"].as_str().unwrap_or("")).collect();
    let (zip, built) = build_docx(&Job { book: "Lucas", title1: "One", title2: "Two", year: 2026, parts: &parts, books: &books, page_footer: None, generated_on: None, label_lang: None, rtl: &[] }).unwrap();
    assert_eq!(built.header_parts, 4, "ULB and TN, in each of the two books");
    let all = parts_of(&zip);
    let left_text = |name: &str| {
        let xml = String::from_utf8(all.iter().find(|p| p.0 == name).unwrap().1.clone()).unwrap();
        let start = xml.find("<w:t xml:space=\"preserve\">").unwrap() + "<w:t xml:space=\"preserve\">".len();
        xml[start..xml[start..].find('<').unwrap() + start].to_string()
    };
    assert_eq!(["word/header3.xml", "word/header4.xml", "word/header5.xml", "word/header6.xml"].map(left_text), ["Lucas", "Lucas", "Luke", "Luke"]);
}

#[test]
fn links_without_a_written_bookmark_are_text_and_repeated_ids_have_one_bookmark() {
    check("links-edge")
}

#[test]
fn many_dead_links_give_a_few_warnings() {
    check("many-dead-links")
}

/// The footer with the "Generated on ..." line (a tab, "Page n of N", a tab, the line at 10 pt): byte for byte what the Python twin writes for the same line, in a document of
/// several books and in a verse layout.
#[test]
fn the_footer_with_a_generated_on_line_is_pythons() {
    check("generated-footer");
    check("generated-footer-verse")
}

#[test]
fn nothing_to_write() {
    check("empty");
    check("no-titles")
}

#[test]
fn character_references_are_pythons() {
    let cases: Vec<(String, String)> = serde_json::from_slice(&read("golden/unescape.json")).expect("unescape.json");
    for (input, want) in cases {
        assert_eq!(doc_docx::unescape::unescape(&input), want, "unescape({input:?})");
    }
}

/// A job whose HTML has none of the things the fixtures have in bulk: the pieces of the package that depend on the job (front matter, header parts, rels).
#[test]
fn the_package_has_one_header_part_per_resource_title_and_a_cover() {
    let parts = [r#"<h1 class="resource-title">ULB</h1><p class="ulb-text">a</p>"#, r#"<h1 class="resource-title">TN</h1><p>b</p>"#, r#"<h1 class="resource-title">ULB</h1><p>c</p>"#];
    let (zip, built) = build_docx(&Job { book: "Jude", title1: "One", title2: "", year: 2026, parts: &parts, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: &[] }).unwrap();
    assert_eq!(built.header_parts, 2, "two distinct titles");
    assert_eq!(built.sections, 3);
    let names: Vec<String> = parts_of(&zip).into_iter().map(|p| p.0).collect();
    assert!(names.contains(&"word/header3.xml".to_string()) && names.contains(&"word/header4.xml".to_string()) && !names.contains(&"word/header5.xml".to_string()), "{names:?}");
    assert_eq!(names.last().map(String::as_str), Some("word/media/image2.png"));
}

#[test]
fn bookmark_names_are_the_pythons() {
    // python: "b_" + re.sub(r"[^A-Za-z0-9]", "_", anchor)[:24] + "_" + sha1(anchor).hexdigest()[:8]
    assert_eq!(doc_docx::body::bookmark_name("tw-word"), "b_tw_word_3725b372");
    assert!(doc_docx::body::bookmark_name(&"x".repeat(60)).starts_with(&format!("b_{}_", "x".repeat(24))));
}

/// The license line carries the year it is given (the generation date's year, from the caller), nothing in the writer fixes it; the author is DOC.
#[test]
fn the_copyright_year_is_the_one_given_and_the_author_is_doc() {
    for year in [2026, 2027, 2099] {
        let (zip, _) = build_docx(&Job { book: "Jude", title1: "One", title2: "Two", year, parts: &["<p>x</p>"], books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: &[] }).unwrap();
        let parts = parts_of(&zip);
        let get = |name: &str| String::from_utf8(parts.iter().find(|p| p.0 == name).unwrap().1.clone()).unwrap();
        assert!(get("word/document.xml").contains(&format!("©{year} Wycliffe Associates")));
        assert_eq!(get("word/document.xml").matches("Wycliffe Associates").count(), 1);
        let core = get("docProps/core.xml");
        assert!(core.contains("<dc:creator>DOC</dc:creator>") && core.contains("<cp:lastModifiedBy>DOC</cp:lastModifiedBy>"), "{core}");
    }
}

/// The script-font mechanism in DOC's own document (round 10, the captain's point d): a run of Gujarati, Arabic or Japanese text names a face Word has for it, in the body,
/// in a title and in a running header; the Latin text around it, and a document with none, are as before.
#[test]
fn text_of_a_script_the_latin_face_lacks_names_a_face_for_it() {
    let parts = [r#"<h1 class="resource-title">ULB</h1><p class="ulb-text">Luke ગુજરાતી text, العربية, 日本語. Plain text.</p>"#];
    let (zip, _) = build_docx(&Job { book: "લૂક", title1: "ગુજરાતી", title2: "English", year: 2026, parts: &parts, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: &[] }).unwrap();
    let all = parts_of(&zip);
    let xml = |name: &str| String::from_utf8(all.iter().find(|p| p.0 == name).unwrap_or_else(|| panic!("{name}")).1.clone()).unwrap();
    let body = xml("word/document.xml");
    let gu = r#"<w:rFonts w:ascii="Nirmala UI" w:hAnsi="Nirmala UI" w:eastAsia="Nirmala UI" w:cs="Nirmala UI" w:hint="cs"/><w:cs/><w:lang w:bidi="gu-IN"/>"#;
    assert!(body.contains(&format!(r#"<w:r><w:rPr>{gu}</w:rPr><w:t xml:space="preserve">ગુજરાતી</w:t></w:r>"#)), "the Gujarati title: {body}");
    assert!(body.contains(&format!(r#"<w:r><w:t xml:space="preserve">Luke </w:t></w:r><w:r><w:rPr>{gu}</w:rPr><w:t xml:space="preserve">ગુજરાતી </w:t></w:r><w:r><w:t xml:space="preserve">text, </w:t></w:r>"#)), "Latin neighbours keep the default font: {body}");
    assert!(body.contains(r#"<w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:eastAsia="Arial" w:cs="Arial" w:hint="cs"/><w:rtl/><w:cs/><w:lang w:bidi="ar-SA"/>"#), "Arabic is right to left, complex script");
    assert!(body.contains(r#"<w:rFonts w:ascii="Microsoft YaHei" w:hAnsi="Microsoft YaHei" w:eastAsia="Microsoft YaHei" w:cs="Microsoft YaHei" w:hint="eastAsia"/><w:lang w:eastAsia="zh-CN"/>"#), "Japanese Han");
    let header = xml("word/header3.xml");
    assert!(header.contains(&format!(r#"<w:r><w:rPr>{gu}</w:rPr><w:t xml:space="preserve">લૂક</w:t></w:r>"#)), "the running header's book name: {header}");
    let table = xml("word/fontTable.xml");
    for face in ["Nirmala UI", "Arial", "Microsoft YaHei"] {
        assert!(table.contains(&format!(r#"w:name="{face}""#)), "{face} in the font table: {table}");
    }
    assert!(xml("[Content_Types].xml").contains("/word/fontTable.xml") && xml("word/_rels/document.xml.rels").contains(r#"Id="rIdFT""#));
    // a Latin document has no font table and no script markup
    let (zip, _) = build_docx(&Job { book: "Luke", title1: "One", title2: "", year: 2026, parts: &[r#"<p class="ulb-text">Привет, Ελληνικά, café</p>"#], books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: &[] }).unwrap();
    let names: Vec<String> = parts_of(&zip).into_iter().map(|p| p.0).collect();
    assert!(!names.contains(&"word/fontTable.xml".to_string()));
}

/// The footer follows the document's labels, and the PDF's stylesheet from the same text matches it: English (no footer given, or the English footer given) is the bytes
/// the writer always wrote ("Page ", the page field, " of ", the page-count field); another language's footer has its words and its order, and a script-aware run for words
/// the Latin face lacks. The PDF's `@bottom-center` content is made from the same marked text.
#[test]
fn the_footer_has_the_words_and_order_of_the_documents_labels_and_the_pdf_matches() {
    let footer_of = |page_footer: Option<&str>| {
        let (zip, _) = build_docx(&Job { book: "Jude", title1: "One", title2: "", year: 2026, parts: &["<p>x</p>"], books: &[], page_footer, generated_on: None, label_lang: None, rtl: &[] }).unwrap();
        let parts = parts_of(&zip);
        String::from_utf8(parts.iter().find(|p| p.0 == "word/footer2.xml").unwrap().1.clone()).unwrap()
    };
    let english = footer_of(None);
    assert_eq!(english, footer_of(Some(&doc_look::css::english_footer())), "the English footer given is the footer not given");
    assert!(english.contains(r#"<w:t xml:space="preserve">Page </w:t>"#) && english.contains(r#"<w:t xml:space="preserve"> of </w:t>"#), "{english}");
    // another language: its words around the two fields, in its order
    let other = footer_of(Some("\u{2} / \u{1} Qaa"));
    assert!(!other.contains("Page ") && other.contains(r#"<w:t xml:space="preserve"> / </w:t>"#) && other.contains(r#"<w:t xml:space="preserve"> Qaa</w:t>"#), "{other}");
    assert!(other.find("NUMPAGES").unwrap() < other.find(r"PAGE  \* Arabic").unwrap(), "the page count comes first in this footer: {other}");
    // a script the Latin face lacks gets its own face for the words of the footer
    let gujarati = footer_of(Some("\u{0a97}\u{0ac1}\u{0a9c}\u{0ab0}\u{0abe}\u{0aa4}\u{0ac0} \u{1} / \u{2}"));
    assert!(gujarati.contains("w:cs=") || gujarati.contains("<w:rFonts"), "{gujarati}");
    // the PDF's footer is made from the same text
    let css = doc_look::css::page_css_with("Jude", "\u{2} / \u{1} Qaa");
    assert!(css.contains("counter(pages) \" / \" counter(page) \" Qaa\""), "{css}");
    assert_eq!(doc_look::css::page_css("Jude"), doc_look::css::page_css_with("Jude", &doc_look::css::english_footer()));
    assert!(doc_look::css::page_css("Jude").contains("\"Page \" counter(page) \" of \" counter(pages)"));
}

/// The running header's chapter slot is a `STYLEREF "ULB Chapter Number"` field only when the document has a paragraph in that style: without one (no Bible text) Word prints
/// "Error! No text of specified style in document." on every page. The goldens of the fixtures without a Bible (checked byte for byte above against the Python twin) carry no
/// field; this one states it, and that a document with a chapter keeps it in every running header (those goldens are unchanged).
#[test]
fn the_chapter_field_is_written_only_when_the_document_has_a_chapter_paragraph() {
    let headers = |parts: &[&str]| -> Vec<String> {
        let (zip, _) = build_docx(&Job { book: "Mateo", title1: "t1", title2: "t2", year: 2026, parts, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: &[] }).expect("build");
        let found: Vec<String> = parts_of(&zip).into_iter().filter(|(n, _)| n.starts_with("word/header") && n.ends_with(".xml")).map(|(_, d)| String::from_utf8(d).expect("utf-8")).collect();
        found.into_iter().filter(|h| h.contains("<w:tab/>")).collect()
    };
    let field = r#"STYLEREF  "ULB Chapter Number""#;
    let words = headers(&[r#"<h1 class="resource-title">Palabras de traducción</h1><p>Texto.</p>"#]);
    assert!(words.len() >= 2, "the default header and the resource's: {}", words.len());
    assert!(words.iter().all(|h| !h.contains("STYLEREF") && h.contains("Mateo")), "a document with no Bible has no chapter field, and keeps the book name");
    let bible = headers(&[r#"<h1 class="resource-title">Biblia</h1><p class="ulb-chapter-num">1</p><p>Texto.</p>"#]);
    assert!(bible.len() >= 2 && bible.iter().all(|h| h.contains(field)), "a document with a chapter paragraph has the field in every running header");
}
