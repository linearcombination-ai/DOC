//! The Rust writer against what the Python generator makes (tests/golden/, written by tools/docx/docx_golden.py, checked in CI): every part of the package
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
    let parts: Vec<&str> = job["parts"].as_array().expect("parts").iter().filter_map(|p| p["content"].as_str()).collect();
    let text = |k: &str| job[k].as_str().unwrap_or("").to_string();
    let (book, t1, t2) = (text("book"), text("title1"), text("title2"));
    let (zip, built) = build_docx(&Job { book: &book, title1: &t1, title2: &t2, parts: &parts }).expect("build");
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

#[test]
fn the_op_frames_its_output_and_types_its_failures() {
    let out = doc_docx::ops::docx_bytes(r#"{"book":"Jude","title1":"a","title2":"b","parts":[{"content":"<h1 class=\"resource-title\">T</h1><p>x</p>"}]}"#);
    assert_eq!(out[0], 0, "a success starts with a zero byte");
    let n = u32::from_be_bytes([out[0], out[1], out[2], out[3]]) as usize;
    let meta: Value = serde_json::from_slice(&out[4..4 + n]).expect("meta");
    assert_eq!(meta["ok"], true);
    assert_eq!(meta["header_parts"], 1);
    assert_eq!(&out[4 + n..4 + n + 2], b"PK");
    let bad = doc_docx::ops::docx_bytes("not json");
    assert_eq!(bad[0], b'{');
    assert_eq!(serde_json::from_slice::<Value>(&bad).expect("json")["kind"], "input");
}
