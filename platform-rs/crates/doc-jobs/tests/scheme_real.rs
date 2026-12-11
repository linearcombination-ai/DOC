//! The numbering findings of the real STET and Passages inputs, built the way the handlers build them (`doc_jobs::scheme_findings`) from the pinned repositories
//! (`DOC_VERSE_PINS`, CI's `verse-corpus` job; skipped without them).
//!
//! The 7 real STET pairs are those of `fixtures/stet-passages/stet_oracle.json.gz` (`f3_*`, the real bundled word files): en+abu, en+es-419, es-419+en, fr+en, pt-br+en, sw+en,
//! tpi+en. Each language's Bible is the repository of the type the job chooses (`usfm_candidates`: `ulb`; French `f10`; Abu `reg`, one Writer repository per book, all 27 books
//! of the New Testament as the words ask for them). The Passages input is `f7_nt_survey` (en + es-419, `ulb`).
//!
//! What is asserted is the finding set (the codes, the severities, the counts), written down from the real run; the lines are printed (`--nocapture`) for the report.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use doc_acquire::DiskRepo;
use doc_jobs::scheme_findings::{bible_repos, findings, standing};
use doc_lookup::catalog::Language;
use doc_lookup::locator::RepoRef;
use doc_lookup::reader::RepoReader;
use serde_json::Value;

const NT: [&str; 27] = ["mat", "mrk", "luk", "jhn", "act", "rom", "1co", "2co", "gal", "eph", "php", "col", "1th", "2th", "1ti", "2ti", "tit", "phm", "heb", "jas", "1pe", "2pe", "1jn", "2jn", "3jn", "jud", "rev"];

fn pins() -> Option<PathBuf> {
    match std::env::var("DOC_VERSE_PINS") {
        Ok(p) if std::path::Path::new(&p).is_dir() => Some(PathBuf::from(p)),
        _ => {
            eprintln!("DOC_VERSE_PINS is not set: the real-repository test needs the pinned checkouts (CI: the `verse-corpus` job); skipped");
            None
        }
    }
}

fn repo(pins: &std::path::Path, dir: &str, lang: &str, resource_type: &str) -> (RepoRef, Arc<dyn RepoReader>) {
    let language = Language { english_name: lang.to_string(), ietf_code: lang.to_string(), national_name: lang.to_string(), direction: "ltr".to_string() };
    let r = RepoRef { url: format!("https://example.invalid/{dir}"), segment: dir.to_string(), resource_type: resource_type.to_string(), components: dir.split('_').map(str::to_string).collect(), language };
    (r, Arc::new(DiskRepo::new(pins.join(dir))))
}

/// The Bible of a language as a job reads it: `(directory, books the job asked of it)` for each repository.
fn bible(pins: &std::path::Path, lang: &str, resource_type: &str, dirs: &[(&str, Vec<&str>)]) -> doc_jobs::scheme_findings::BibleRepos {
    let mut wanted = Vec::new();
    let mut readers: HashMap<String, Arc<dyn RepoReader>> = HashMap::new();
    for (dir, books) in dirs {
        let (r, reader) = repo(pins, dir, lang, resource_type);
        readers.insert(r.segment.clone(), reader);
        for b in books {
            wanted.push((lang.to_string(), (*b).to_string(), r.clone()));
        }
    }
    bible_repos(lang, resource_type, &wanted, &readers)
}

fn whole(pins: &std::path::Path, lang: &str, resource_type: &str, dir: &str) -> doc_jobs::scheme_findings::BibleRepos {
    bible(pins, lang, resource_type, &[(dir, NT.to_vec())])
}

fn abu(pins: &std::path::Path) -> doc_jobs::scheme_findings::BibleRepos {
    let dirs: Vec<String> = NT.iter().map(|b| format!("abu_{b}_text_reg")).collect();
    let spec: Vec<(&str, Vec<&str>)> = dirs.iter().zip(NT).map(|(d, b)| (d.as_str(), vec![b])).collect();
    bible(pins, "abu", "reg", &spec)
}

fn run(name: &str, bibles: Vec<doc_jobs::scheme_findings::BibleRepos>) -> Vec<Value> {
    let started = std::time::Instant::now();
    let standings: Vec<_> = bibles.iter().map(|b| standing(b).unwrap()).collect();
    eprintln!("{name}: read and sniffed {} Bible(s) in {:.2} s ({})", standings.len(), started.elapsed().as_secs_f64(), if cfg!(debug_assertions) { "debug build" } else { "release build" });
    for (s, f) in &standings {
        eprintln!("{name}: {}/{}: scheme {:?}, basis {:?}, {} books, {} verses, sniff {:?} on {} votes, dissent {:?}", s.lang, s.resource_type, s.scheme.map(|x| x.name()), s.basis, f.book_count(), f.verse_count(), s.sniff.confidence.name(), s.sniff.voted, s.sniff.dissent.iter().map(|d| d.rule.as_str()).collect::<Vec<_>>());
    }
    let out = findings(&standings);
    for f in &out {
        eprintln!("{name}: FINDING {} {} {}", f["code"], f["severity"], f["message"]);
    }
    out
}

fn codes(fs: &[Value]) -> Vec<(String, String)> {
    fs.iter().map(|f| (f["code"].as_str().unwrap().to_string(), f["severity"].as_str().unwrap().to_string())).collect()
}

fn c(code: &str, severity: &str) -> (String, String) {
    (code.to_string(), severity.to_string())
}

#[test]
fn the_seven_real_stet_pairs_and_the_passages_input() {
    let Some(pins) = pins() else { return };
    let en = || whole(&pins, "en", "ulb", "en_ulb");
    // every Bible of the real inputs is read as the scout sniffed it; the pair's findings follow
    let f = run("f3_en__abu", vec![en(), abu(&pins)]);
    assert_eq!(codes(&f), vec![c("scheme_undetermined", "info"), c("schemes_differ", "info")], "en (ulb, decided) + abu (leaning eng on 5 votes, not in the table)");
    let f = run("f3_en__es-419", vec![en(), whole(&pins, "es-419", "ulb", "es-419_ulb")]);
    assert_eq!(codes(&f), vec![c("schemes_differ", "info")]);
    assert_eq!(f[0]["count"], 3, "the pair differs in three units of the whole Bible: Acts 19:41 and 2 Corinthians 13:12-13 and 14");
    let f = run("f3_es-419__en", vec![whole(&pins, "es-419", "ulb", "es-419_ulb"), en()]);
    assert_eq!(codes(&f), vec![c("schemes_differ", "info")]);
    let f = run("f3_fr__en", vec![whole(&pins, "fr", "f10", "fr_f10"), en()]);
    assert_eq!(codes(&f), vec![c("scheme_dissent", "info"), c("schemes_differ", "info")]);
    assert_eq!(f[0]["passages"], serde_json::json!(["3Jn.14:15", "Rev.12:17-13.1a"]));
    let f = run("f3_pt-br__en", vec![whole(&pins, "pt-br", "ulb", "pt-br_ulb"), en()]);
    assert_eq!(codes(&f), vec![c("schemes_differ", "info")]);
    let f = run("f3_sw__en", vec![whole(&pins, "sw", "ulb", "sw_ulb"), en()]);
    assert_eq!(codes(&f), vec![c("schemes_differ", "info")]);
    let f = run("f3_tpi__en", vec![whole(&pins, "tpi", "ulb", "tpi_ulb"), en()]);
    assert_eq!(codes(&f), vec![c("schemes_differ", "info")]);
    // Passages' input
    let f = run("f7_nt_survey", vec![en(), whole(&pins, "es-419", "ulb", "es-419_ulb")]);
    assert_eq!(codes(&f), vec![c("schemes_differ", "info")]);
}

#[test]
fn a_bible_whose_scheme_is_nowhere_known_is_a_warning_and_reads_chapter_lengths_from_eng() {
    let Some(pins) = pins() else { return };
    // one Abu book alone: the sniff decides nothing, the table has no Abu entry
    let one = bible(&pins, "abu", "reg", &[("abu_mat_text_reg", vec!["mat"])]);
    let f = run("abu_mat", vec![one]);
    assert_eq!(codes(&f), vec![c("scheme_undetermined", "warning")]);
    assert_eq!(f[0]["scheme"], Value::Null);
}
