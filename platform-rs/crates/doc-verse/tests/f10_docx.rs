//! fr f10 on the real repository (`WA-Catalog/fr_f10`, pinned): the text of DOC's docx chapter (`ulb_chapter_html`, read from onion's USJ
//! and respaced by `doc_usfm::usfm::respace_runs`) against the verse maps DOC's Python left on the same books
//! (`fixtures/stet-passages/verse_oracle.json.gz`, the `fr_f10` entries: 27 New Testament books).
//!
//! Compared as words and punctuation: on both sides the spaces before `: ! ? ; , . )`, after `( , -` and round an apostrophe or hyphen are
//! removed, because DOC's Python leaves `Christ :`, `qu 'il`, `( si ... )` (the sidecar's spaces round a word entry) and the Rust document is built tight
//! (`ReaderCompat::fixed()`, a decision recorded in the report), and a verse is trimmed. Nothing else is normalised: a glued word,
//! a leftover `|strong=`, a lost word, all show.
//!
//! `DOC_VERSE_PINS` names the directory of pinned checkouts (CI: `ci/fetch_pins.sh`); without it the test says so and passes.
//! `DOC_F10_REPORT` names a file for the report. Exact is required for every verse unless it is listed in `KNOWN`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Read;
use std::path::Path;

use doc_canon::look::{ulb_chapter_html, UlbOptions};
use doc_canon::usfm::parse_book;

fn tight(s: &str) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::new();
    let cs: Vec<char> = s.chars().collect();
    for (i, c) in cs.iter().enumerate() {
        if *c == ' ' && cs.get(i + 1).is_some_and(|n| matches!(n, ':' | '!' | '?' | ';' | ',' | '.' | '\'' | ')' | '-')) {
            continue;
        }
        if *c == ' ' && i > 0 && matches!(cs[i - 1], '\'' | '(' | '-' | ',') {
            continue;
        }
        if *c == ' ' && i > 1 && cs[i - 1] == '.' && cs[i - 2] == '.' {
            continue; // after an ellipsis (`Alléluia!... et`)
        }
        out.push(*c);
    }
    out
}

/// The oracle's verse HTML as text: the tags out, whitespace collapsed.
fn oracle_text(html: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    tight(&out.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&#x27;", "'").replace("&quot;", "\""))
}

/// The chapter's HTML without its footnotes and cross references: a caller (`<sup class="doc-note-caller" ...>N</sup>`) and the note block after the text (`<p class="doc-note">`
/// paragraphs). The oracle is the verse text, which has none of them; their own tests are `doc-canon/tests/notes.rs` and `doc-usfm/tests/notes.rs`.
fn without_notes(html: &str) -> String {
    let body = html.find("<p class=\"doc-note\">").map_or(html, |at| &html[..at]);
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(at) = rest.find("<sup class=\"doc-note-caller\"") {
        out.push_str(&rest[..at]);
        rest = rest[at..].find("</sup>").map_or("", |end| &rest[at + end + "</sup>".len()..]);
    }
    out.push_str(rest);
    out
}

/// The docx chapter's verses: label to text, cut at every verse number.
fn chapter_verses(html: &str) -> BTreeMap<String, String> {
    let html = without_notes(html);
    let html = html.as_str();
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    let mut rest = html;
    let mut label: Option<String> = None;
    loop {
        let next = rest.find("<sup class=\"vn\">");
        let chunk = &rest[..next.unwrap_or(rest.len())];
        if let Some(l) = &label {
            let mut t = String::new();
            let mut tag = false;
            for c in chunk.chars() {
                match c {
                    '<' => tag = true,
                    '>' => {
                        tag = false;
                        t.push(' ');
                    }
                    _ if !tag => t.push(c),
                    _ => {}
                }
            }
            let t = t.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">");
            out.entry(l.clone()).or_default().push_str(&format!(" {t}"));
        }
        let Some(n) = next else { break };
        let after = &rest[n + "<sup class=\"vn\">".len()..];
        let end = after.find("</sup>").unwrap();
        label = Some(after[..end].to_string());
        rest = &after[end + "</sup>".len()..];
    }
    out.into_iter().map(|(k, v)| (k, tight(&v))).collect()
}

#[test]
fn f10_docx_text_equals_pythons_on_the_real_repository() {
    let Ok(pins) = std::env::var("DOC_VERSE_PINS") else {
        eprintln!("DOC_VERSE_PINS not set: the fr_f10 comparison needs the pinned repository (CI only)");
        return;
    };
    let dir = Path::new(&pins).join("fr_f10");
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/stet-passages/verse_oracle.json.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(path).unwrap()).read_to_string(&mut text).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let (mut books, mut verses, mut exact, mut diffs) = (0, 0, 0, Vec::new());
    for b in v["books"].as_array().unwrap().iter().filter(|b| b["repo"] == "fr_f10") {
        let book = b["book"].as_str().unwrap();
        let file = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "usfm") && p.file_name().unwrap().to_string_lossy().to_lowercase().contains(&format!("-{book}.")));
        let Some(file) = file else { panic!("no USFM for {book} in {}", dir.display()) };
        let model = parse_book(&std::fs::read_to_string(file).unwrap());
        books += 1;
        for ch in &model.chapters {
            let html = ulb_chapter_html(ch, &UlbOptions::default());
            let got = chapter_verses(&html);
            let Some(oracle) = b["chapters"].get(ch.number.to_string()) else { continue };
            for row in oracle.as_array().unwrap() {
                let (label, want) = (row[0].as_str().unwrap(), oracle_text(row[1].as_str().unwrap()));
                verses += 1;
                let have = got.get(label).cloned().unwrap_or_default();
                if have == want {
                    exact += 1;
                } else {
                    diffs.push(format!("{book} {}:{label}\n   python {want}\n   rust   {have}", ch.number));
                }
            }
        }
    }
    let mut report = format!("fr_f10 books {books}, verses in the oracle {verses}, docx text exact {exact}, different {}\n", diffs.len());
    for d in diffs.iter().take(25) {
        let _ = writeln!(report, "{d}");
    }
    eprintln!("{report}");
    if let Ok(p) = std::env::var("DOC_F10_REPORT") {
        std::fs::write(p, &report).unwrap();
    }
    assert!(books >= 20, "the fr_f10 books were not all found: {books}");
    assert!(diffs.is_empty(), "{report}");
}
