//! Stage 0's measurement: the verse model against the verse maps DOC's own Python left, on the real corpus of the core experiment
//! (194 typed books of 34 pinned repositories: 2,221 distinct chapters, which the experiment counted as 4,160 chapter maps over
//! its 7 language pairs).
//!
//! The oracle is `fixtures/stet-passages/verse_oracle.json.gz` (what `clean_chapter_html` and `split_into_verses` left, copied by
//! `ci/gen_verse_oracle.py`). The subject is the USFM of the same pinned repositories, read like the job reads it (a single `.usfm`
//! file, or a Writer repository stitched by kitchen's `bttwriter`; `\cl` removed; the known repairs), parsed by the onion model
//! and cut into lines by `doc_verse`. Nothing is compared as HTML: both sides are reduced to what the two apps consume, the
//! paragraphs (STET strips and runs them together, Passages' planner counts their characters).
//!
//! `DOC_VERSE_PINS` names the directory holding one checkout per pinned repository (`<pins dir>/<key from pins.json>/`); without
//! it the test says so and passes (it needs the network to produce them). `DOC_VERSE_REPORT` names a file the report is written to.
//! `DOC_VERSE_STRICT=1` fails the test on any difference (the measurement is a report first; strict is for a known-exact state).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // a test: a broken fixture should stop it with the reason

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Read;
use std::path::{Path, PathBuf};

use doc_verse::oracle::verse_paragraphs;
use doc_verse::{BookVerses, Compat, Join};

struct OracleBook {
    repo: String,
    lang: String,
    book: String,
    chapters: BTreeMap<u32, Vec<(String, String)>>,
}

fn load_oracle() -> Vec<OracleBook> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/stet-passages/verse_oracle.json.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(path).unwrap()).read_to_string(&mut text).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut out = Vec::new();
    for b in v["books"].as_array().unwrap() {
        let mut chapters = BTreeMap::new();
        for (num, verses) in b["chapters"].as_object().unwrap() {
            let rows = verses.as_array().unwrap().iter().map(|r| (r[0].as_str().unwrap().to_string(), r[1].as_str().unwrap().to_string())).collect();
            chapters.insert(num.parse::<u32>().unwrap(), rows);
        }
        out.push(OracleBook { repo: b["repo"].as_str().unwrap().into(), lang: b["lang"].as_str().unwrap().into(), book: b["book"].as_str().unwrap().into(), chapters });
    }
    out
}

fn read_usfm_source(dir: &Path, repo: &str, lang: &str, book: &str) -> Option<String> {
    let upper = book.to_uppercase();
    let mut single: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("usfm")) && p.file_name().is_some_and(|n| n.to_string_lossy().to_uppercase().contains(&upper))).collect();
    single.sort();
    let source = if let Some(p) = single.first() {
        std::fs::read_to_string(p).ok()?
    } else {
        // a Writer repository: every .usfm/.txt one directory down (front/title.txt included), stitched
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        for d in std::fs::read_dir(dir).ok()?.flatten() {
            let name = d.file_name().to_string_lossy().to_string();
            if !d.path().is_dir() || name.starts_with('.') {
                continue;
            }
            for f in std::fs::read_dir(d.path()).ok()?.flatten() {
                let fname = f.file_name().to_string_lossy().to_string();
                if f.path().is_file() && (fname.ends_with(".txt") || fname.ends_with(".usfm")) {
                    files.push((format!("{name}/{fname}"), std::fs::read(f.path()).ok()?));
                }
            }
        }
        files.sort_by(|a, b| a.0.cmp(&b.0));
        if files.is_empty() {
            return None;
        }
        doc_canon::stitch::stitch_writer_book(&files, book, "")
    };
    let source = doc_lookup::pytext::remove_xml_incompatible_chars(&source);
    let source = doc_canon::chapter_labels::remove_chapter_labels(&source);
    let source = doc_verse::source::for_compat(&source, &Compat::as_built()).into_owned();
    let resource_type = repo.rsplit('_').next().unwrap_or("");
    // TEST-ONLY ORACLE: the repaired text Python's own run parsed (the oracle files were made from it). DOC's product code does not repair USFM.
    Some(if doc_canon::usfm_fixes::needs_fixing(lang, resource_type, book, true) { doc_canon::usfm_fixes::fix_book(&source) } else { source })
}

#[derive(Default)]
struct Tally {
    verses: u64,
    /// paragraph lists equal (trimmed)
    exact: u64,
    /// same text with the paragraph boundaries elsewhere
    same_text_other_split: u64,
    /// different text
    different: u64,
    /// flat text (paragraphs run together) equal
    flat_exact: u64,
    examples: BTreeMap<&'static str, Vec<String>>,
}

fn squash(ps: &[String]) -> String {
    ps.concat().chars().filter(|c| !c.is_whitespace()).collect()
}

#[test]
fn the_model_against_the_verse_maps_does_python_left() {
    let Ok(pins) = std::env::var("DOC_VERSE_PINS") else {
        eprintln!("DOC_VERSE_PINS is not set: the corpus test needs the pinned repositories (CI: the `verse-corpus` job); skipped");
        return;
    };
    let pins = PathBuf::from(pins);
    let oracle = load_oracle();
    let compat = Compat::as_built();
    let joins = [("every_line", Join::EveryLine), ("merge_prose", Join::MergeProse)];
    let mut tallies: Vec<Tally> = joins.iter().map(|_| Tally::default()).collect();
    let (mut books, mut books_missing, mut chapters_total, mut chapters_missing, mut chapters_label_diff) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut label_examples: Vec<String> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    let mut scan_disagreements: Vec<String> = Vec::new();
    let mut dump = String::new();
    let (mut oracle_verses, mut verses_missing) = (0u64, 0u64);
    let mut missing_verses: Vec<String> = Vec::new();
    for ob in &oracle {
        books += 1;
        let dir = pins.join(&ob.repo);
        let Some(source) = read_usfm_source(&dir, &ob.repo, &ob.lang, &ob.book) else {
            books_missing += 1;
            missing.push(format!("{} {}", ob.repo, ob.book));
            continue;
        };
        let model = doc_usfm::usfm::parse_book(&source);
        let bv = BookVerses::from_usfm(&model);
        // the offer list's plain scan (doc-lookup, which may not depend on this crate) must give the model's answer on every real book
        if doc_lookup::verse_text::has_verse_text(&source) != bv.has_text() {
            scan_disagreements.push(format!("{} {} (model: {})", ob.repo, ob.book, bv.has_text()));
        }
        for (num, rows) in &ob.chapters {
            chapters_total += 1;
            let Some(ch) = bv.chapter(*num) else {
                chapters_missing += 1;
                continue;
            };
            // Python's dict: first position of a label, last value
            let mut order: Vec<&str> = Vec::new();
            for v in &ch.verses {
                if !order.contains(&v.label.as_str()) {
                    order.push(&v.label);
                }
            }
            let oracle_labels: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
            if order != oracle_labels {
                chapters_label_diff += 1;
                if label_examples.len() < 40 {
                    label_examples.push(format!("{} {} {}: oracle {:?} model {:?}", ob.lang, ob.book, num, oracle_labels, order));
                }
            }
            for (label, html) in rows {
                oracle_verses += 1;
                let Some(v) = ch.lookup(label, &compat) else {
                    if missing_verses.len() < 20 {
                        missing_verses.push(format!("{} {} {}:{} (oracle has {:?})", ob.lang, ob.book, num, label, verse_paragraphs(html)));
                    }
                    verses_missing += 1;
                    continue;
                };
                let want = verse_paragraphs(html);
                for ((jn, join), t) in joins.iter().zip(tallies.iter_mut()) {
                    t.verses += 1;
                    let got = v.paragraphs_with(&compat, *join);
                    let detail = || format!("{} {} {}:{}\n      oracle {:?}\n      model  {:?}\n      html   {:?}", ob.lang, ob.book, num, label, want, got, html);
                    if *jn == "every_line" && got != want {
                        let kinds: Vec<String> = v.lines.iter().map(|l| l.marker.clone()).collect();
                        let _ = writeln!(dump, "{}", serde_json::json!({"lang": ob.lang, "book": ob.book, "chapter": num, "verse": label, "oracle": want, "model": got, "markers": kinds, "html": html}));
                    }
                    if got == want {
                        t.exact += 1;
                    } else if squash(&got) == squash(&want) {
                        t.same_text_other_split += 1;
                        t.examples.entry("same_text_other_split").or_default().push(detail());
                    } else {
                        t.different += 1;
                        t.examples.entry("different").or_default().push(detail());
                    }
                    if want.concat() == got.concat() {
                        t.flat_exact += 1;
                    }
                }
            }
        }
    }
    let mut rep = String::new();
    let _ = writeln!(rep, "typed books {books} (source not found: {books_missing}), chapters in the oracle {chapters_total} (not in the model: {chapters_missing}, verse-label lists that differ: {chapters_label_diff})");
    let _ = writeln!(rep, "verses in the oracle {oracle_verses}, with no verse of that label in the model {verses_missing}");
    for m in &missing_verses {
        let _ = writeln!(rep, "  verse missing in the model: {m}");
    }
    for m in &missing {
        let _ = writeln!(rep, "  missing source: {m}");
    }
    for e in &label_examples {
        let _ = writeln!(rep, "  label list: {e}");
    }
    for ((jn, _), t) in joins.iter().zip(&tallies) {
        let _ = writeln!(rep, "join {jn}: verses {}, paragraph lists exact {} ({:.3}%), same text split elsewhere {}, different text {}, flat text exact {} ({:.3}%)", t.verses, t.exact, 100.0 * t.exact as f64 / t.verses.max(1) as f64, t.same_text_other_split, t.different, t.flat_exact, 100.0 * t.flat_exact as f64 / t.verses.max(1) as f64);
    }
    for ((jn, _), t) in joins.iter().zip(&tallies) {
        for (kind, ex) in &t.examples {
            for e in ex.iter().take(15) {
                let _ = writeln!(rep, "\n[{jn} / {kind}] {e}");
            }
        }
    }
    println!("{rep}");
    if let Ok(path) = std::env::var("DOC_VERSE_DUMP") {
        std::fs::write(path, &dump).unwrap();
    }
    if let Ok(path) = std::env::var("DOC_VERSE_REPORT") {
        std::fs::write(path, &rep).unwrap();
    }
    // the ratchet: what the measurement showed on 2026-12-01 (see docs/STET-PASSAGES-SEAMS.md, section 4); a change that makes it worse fails here
    let as_built = &tallies[0];
    assert!(scan_disagreements.is_empty(), "the offer list's verse-text scan disagrees with BookVerses::has_text on {} books: {scan_disagreements:?}", scan_disagreements.len());
    assert_eq!(books_missing + chapters_missing, 0, "every typed book and chapter of the oracle must be found in the model");
    assert!(as_built.exact >= 63_291, "paragraph lists exact: {} (was 63291 of 63293)", as_built.exact);
    assert!(as_built.different <= 2 && as_built.same_text_other_split == 0, "text differences: {} different, {} split elsewhere", as_built.different, as_built.same_text_other_split);
    assert!(chapters_label_diff <= 19 && verses_missing <= 1, "label lists differ in {chapters_label_diff} chapters (was 19), {verses_missing} oracle verses missing (was 1)");
    if std::env::var("DOC_VERSE_STRICT").is_ok_and(|v| v == "1") {
        let best = tallies.iter().map(|t| t.exact).max().unwrap_or(0);
        assert_eq!(best, tallies[0].verses, "not exact; see the report");
        assert_eq!(books_missing + chapters_missing + chapters_label_diff, 0);
    }
}
