#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! DOC does not repair USFM (captain, 2026-12-08): the document is made from the text the source has, and what is wrong with it is a finding in the document's findings
//! file, with its place. The test runs the job's parse stage on resources of languages the old list of "known defective" resources named (`gwg`), and on a language it
//! did not name (`en`): the same text, the same result, no `usfm_repaired`.

use std::collections::HashMap;
use std::sync::Arc;

use doc_jobs::pipeline::{label_sets, parse, prepare, Parsed, RepoInfo};
use doc_l10n::Labeler;
use doc_lookup::reader::{MemRepo, RepoReader};
use serde_json::{json, Value};

/// A book with the shapes of the census: a verse number typed `\2`, a verse marker with no space (`\v3`), a verse twice, and `\cl` lines.
const DEFECTIVE: &str = "\\id JUD\n\\h Jude\n\\c 1\n\\cl Chapter 1\n\\p\n\\v 1 First verse.\n\\2 Second verse.\n\\v3 Third verse.\n\\v 4 Fourth verse.\n\\v 4 Fourth again.\n";

fn run(lang: &str, usfm: &str, extra: &[(&str, &str)]) -> Parsed {
    let mut resources = vec![json!({"lang_code": lang, "resource_type": "reg", "book_code": "jud"})];
    let mut infos = vec![RepoInfo { index: 0, url: format!("https://content.example.invalid/nbtt/{lang}_jud_text_reg"), segment: format!("{lang}_jud_text_reg"), resource_type: "reg".into(), lang_name: "Test".into(), localized_lang_name: "Test".into(), direction: "ltr".into() }];
    let mut readers: HashMap<String, Arc<dyn RepoReader>> = HashMap::new();
    readers.insert(format!("{lang}_jud_text_reg"), Arc::new(MemRepo::new().with("51-JUD.usfm", usfm)));
    for (i, (l, text)) in extra.iter().enumerate() {
        resources.push(json!({"lang_code": l, "resource_type": "reg", "book_code": "jud"}));
        infos.push(RepoInfo { index: i + 1, url: format!("https://content.example.invalid/nbtt/{l}_jud_text_reg"), segment: format!("{l}_jud_text_reg"), resource_type: "reg".into(), lang_name: "Test".into(), localized_lang_name: "Test".into(), direction: "ltr".into() });
        readers.insert(format!("{l}_jud_text_reg"), Arc::new(MemRepo::new().with("51-JUD.usfm", text)));
    }
    let raw = json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "resource_requests": resources});
    let p = prepare(&raw).unwrap();
    let labels = label_sets(&Labeler::shipped(), &p.valid);
    // the findings setting is on (the demo's default): the findings about the source text are collected
    let words = Labeler::shipped().source_note_words("en");
    parse(&p, &infos, &readers, false, false, &labels, Some(&words)).expect("the parse stage runs")
}

fn verses(parsed: &Parsed, book: usize) -> Vec<(String, String)> {
    let chapters = parsed.books["usfm"][book]["chapters"].as_array().unwrap();
    chapters[0][1]["verses"].as_array().unwrap().iter().map(|v| (v[0].as_str().unwrap().to_string(), v[1].as_str().unwrap().to_string())).collect()
}

fn source_findings<'a>(parsed: &'a Parsed, lang: &str) -> Vec<&'a Value> {
    parsed.findings.iter().filter(|f| f["origin"] == "source" && f["lang"] == lang).collect()
}

#[test]
fn a_defective_book_of_a_language_the_old_list_named_is_not_repaired_and_is_reported_with_its_place() {
    // `gwg` was on the list of the 98 languages whose books were repaired
    let parsed = run("gwg", DEFECTIVE, &[]);
    let v = verses(&parsed, 0);
    // the text as the source has it: `\2` and `\v3` are not verses (they ran into verse 1 and nothing was made up), the repeated verse 4 is kept twice
    assert_eq!(v.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), vec!["1", "4", "4"], "{v:?}");
    assert!(v[0].1.contains("Second verse.") && v[0].1.contains("Third verse."), "{v:?}");
    assert!(!parsed.findings.iter().any(|f| f["code"] == "usfm_repaired"), "{:?}", parsed.findings);

    let f = source_findings(&parsed, "gwg");
    let codes: Vec<&str> = f.iter().map(|x| x["code"].as_str().unwrap()).collect();
    assert_eq!(codes, vec!["unknown-marker", "verse-duplicate"], "{f:#?}");
    let um = f[0];
    assert_eq!((um["chapter"].as_u64(), um["verse"].as_u64(), um["count"].as_u64(), um["book"].as_str(), um["resource"].as_str()), (Some(1), Some(1), Some(2), Some("jud"), Some("reg")));
    assert_eq!(um["repo"], "https://content.example.invalid/nbtt/gwg_jud_text_reg");
    assert_eq!(um["severity"], "warning");
    assert_eq!(um["origin"], "source");
    assert_eq!(um["message"], "unknown-marker \u{b7} JUD 1:1 \u{b7} \\2 is not a known marker \u{b7} 2 in this book");
    assert_eq!(f[1]["chapter"], 1);
    assert_eq!(f[1]["verse"], 4);
}

#[test]
fn the_same_book_of_any_other_language_gives_the_same_verses_and_the_same_findings() {
    let a = run("gwg", DEFECTIVE, &[]);
    let b = run("en", DEFECTIVE, &[]);
    assert_eq!(verses(&a, 0), verses(&b, 0));
    let strip = |p: &Parsed, lang: &str| -> Vec<Value> {
        source_findings(p, lang).into_iter().map(|f| {
            let mut f = f.clone();
            f["lang"] = json!("x");
            f["repo"] = json!("x");
            f
        }).collect()
    };
    assert_eq!(strip(&a, "gwg"), strip(&b, "en"));
}

#[test]
fn the_chapter_labels_come_out_for_every_language_unless_the_request_asks_for_them() {
    // Python's `ensure_no_chapter_labels` runs for every book; the Rust job only ran it for the languages of the old list
    let en = run("en", DEFECTIVE, &[]);
    assert!(!en.books.to_string().contains("Chapter 1"), "{}", en.books);
}

#[test]
fn a_clean_book_gives_no_source_finding_and_two_requests_for_one_book_give_one_record() {
    let clean = "\\id JUD\n\\h Jude\n\\c 1\n\\s5\n\\p\n\\v 1 First verse.\n\\v 2 Second verse.\n\\v 3 Third verse.\n";
    let parsed = run("en", clean, &[]);
    assert!(parsed.findings.iter().all(|f| f["origin"] != "source"), "{:?}", parsed.findings);
    // two languages, the same defective book: one record per language and code
    let parsed = run("gwg", DEFECTIVE, &[("ceb", DEFECTIVE)]);
    assert_eq!(source_findings(&parsed, "gwg").len(), 2);
    assert_eq!(source_findings(&parsed, "ceb").len(), 2);
}
