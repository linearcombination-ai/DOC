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

fn check(name: &str) {
    let job: Value = serde_json::from_slice(&read(&format!("fixtures/{name}.json"))).expect("fixture json");
    let with_content: Vec<&Value> = job["parts"].as_array().expect("parts").iter().filter(|p| p["content"].is_string()).collect();
    let parts: Vec<&str> = with_content.iter().filter_map(|p| p["content"].as_str()).collect();
    let books: Vec<&str> = with_content.iter().map(|p| p["book_name"].as_str().unwrap_or("")).collect();
    let text = |k: &str| job[k].as_str().unwrap_or("").to_string();
    let (book, t1, t2) = (text("book"), text("title1"), text("title2"));
    let year = i32::try_from(job["year"].as_i64().expect("fixture year")).expect("year");
    let (zip, built) = build_docx(&Job { book: &book, title1: &t1, title2: &t2, year, parts: &parts, books: &books }).expect("build");
    let want = parts_of(&read(&format!("golden/{name}.docx")));
    let got = parts_of(&zip);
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
    let (zip, built) = build_docx(&Job { book: "Lucas", title1: "One", title2: "Two", year: 2026, parts: &parts, books: &books }).unwrap();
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
    let (zip, built) = build_docx(&Job { book: "Jude", title1: "One", title2: "", year: 2026, parts: &parts, books: &[] }).unwrap();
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
        let (zip, _) = build_docx(&Job { book: "Jude", title1: "One", title2: "Two", year, parts: &["<p>x</p>"], books: &[] }).unwrap();
        let parts = parts_of(&zip);
        let get = |name: &str| String::from_utf8(parts.iter().find(|p| p.0 == name).unwrap().1.clone()).unwrap();
        assert!(get("word/document.xml").contains(&format!("©{year} Wycliffe Associates")));
        assert_eq!(get("word/document.xml").matches("Wycliffe Associates").count(), 1);
        let core = get("docProps/core.xml");
        assert!(core.contains("<dc:creator>DOC</dc:creator>") && core.contains("<cp:lastModifiedBy>DOC</cp:lastModifiedBy>"), "{core}");
    }
}
