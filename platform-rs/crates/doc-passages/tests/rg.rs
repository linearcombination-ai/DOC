#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The reference parsers against DOC's Python (`fixtures/stet-passages/rg_oracle.json.gz`, copied from the core experiment's oracle run): the 270 references
//! of the five bundled Reviewer's Guides plus 20 edge strings (290 parser cases, Python exceptions included), the lists the guides yield, the endpoint output
//! (zip, group, localise), and the exhaustive verse list (86 blocks, 9,022 lines, 12 edge strings, the two localised lists).

mod support;

use doc_passages::refs::{rg_parse_bible_reference, verse_list_parse_bible_reference, PyError};
use doc_passages::rg::{find_bible_references, localize, rg_references};
use doc_passages::verse_list::{exhaustive_verse_list, parse_bible_blocks, parse_lines};
use doc_passages::{BibleReference, Compat};
use serde_json::Value;
use support::{fixture, pairs, repo_root, strings};

fn rg_paragraphs(survey: &str) -> Vec<String> {
    let file = match survey {
        "nt" => "en_rg_nt_survey.docx",
        "ot_rg1" => "en_ot_survey_rg1_gen_deu.docx",
        "ot_rg2" => "en_ot_survey_rg2_jos_est.docx",
        "ot_rg3" => "en_ot_survey_rg3_job_sng.docx",
        "ot_rg4" => "en_ot_survey_rg4_isa_mal.docx",
        other => panic!("unknown survey {other}"),
    };
    let path = repo_root().join("backend/passages/data/en_rg").join(file);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    doc_wordread::read_rg(&bytes).unwrap_or_else(|e| panic!("{file}: {e}")).value.paragraphs
}

/// Python's `{"ok": {...}}` or `{"error": "ValueError: ..."}` against the Rust result.
fn outcome_matches(got: &Result<BibleReference, PyError>, want: &Value) -> bool {
    match (got, want.get("ok"), want.get("error")) {
        (Ok(g), Some(o), _) => serde_json::to_value(g).ok().as_ref() == Some(o),
        (Err(e), _, Some(m)) => m.as_str().unwrap_or("").starts_with(e.0),
        _ => false,
    }
}

#[test]
fn reviewers_guide_reference_parser_290_of_290() {
    let oracle = fixture("rg_oracle.json.gz");
    let f5 = &oracle["f5"];
    let (mut ok, mut n, mut real) = (0usize, 0usize, 0usize);
    let mut bad: Vec<String> = Vec::new();
    for f in f5["files"].as_array().unwrap() {
        for p in f["parsed"].as_array().unwrap() {
            real += 1;
            n += 1;
            let raw = p["raw"].as_str().unwrap();
            if outcome_matches(&rg_parse_bible_reference(raw), &p["out"]) {
                ok += 1;
            } else {
                bad.push(format!("{raw:?}: {:?} vs {}", rg_parse_bible_reference(raw), p["out"]));
            }
        }
    }
    let edges = f5["edges"].as_array().unwrap();
    for p in edges {
        n += 1;
        let raw = p["raw"].as_str().unwrap();
        if outcome_matches(&rg_parse_bible_reference(raw), &p["out"]) {
            ok += 1;
        } else {
            bad.push(format!("edge {raw:?}: {:?} vs {}", rg_parse_bible_reference(raw), p["out"]));
        }
    }
    println!("reviewer's guide parse_bible_reference: {ok}/{n} ({real} real + {} edge strings, Python exceptions included)", edges.len());
    assert!(bad.is_empty(), "{bad:#?}");
    assert_eq!((n, real), (290, 270));
}

#[test]
fn reviewers_guide_lists_and_endpoint_output_match() {
    let oracle = fixture("rg_oracle.json.gz");
    let f5 = &oracle["f5"];
    for f in f5["files"].as_array().unwrap() {
        let survey = f["survey"].as_str().unwrap();
        let found = find_bible_references(&rg_paragraphs(survey)).unwrap_or_else(|e| panic!("{survey}: {e:?}"));
        assert_eq!(found.1, strings(&f["refs"]), "{survey}: references found");
    }
    let mut n = 0;
    for l in f5["localized"].as_array().unwrap() {
        let (survey, lang) = (l["survey"].as_str().unwrap(), l["lang"].as_str().unwrap());
        let got = rg_references(&rg_paragraphs(survey)).map(|r| localize(r, lang, &pairs(&l["book_list"]))).unwrap_or_else(|e| panic!("{survey}: {e:?}"));
        assert_eq!(serde_json::to_value(&got).unwrap(), l["refs"], "{survey} {lang}");
        n += 1;
    }
    assert_eq!(n, 10);
}

#[test]
fn verse_list_blocks_lines_and_lists_match() {
    let oracle = fixture("rg_oracle.json.gz");
    let text = std::fs::read_to_string(repo_root().join("backend/passages/data/Spiritual_Terms_Evaluation_Exhaustive_Verse_List.txt")).unwrap();
    let f6 = &oracle["f6_pure"];
    let blocks = parse_bible_blocks(&text);
    let want_blocks = f6["blocks"].as_object().unwrap();
    assert_eq!(blocks.len(), want_blocks.len(), "86 blocks");
    for (k, v) in &blocks {
        assert_eq!(Some(v), want_blocks.get(k).map(strings).as_ref(), "block {k}");
    }
    let lines = parse_lines(&blocks).unwrap();
    let want_lines = f6["lines"].as_array().unwrap();
    assert_eq!(lines.len(), want_lines.len(), "9,022 lines");
    for (g, w) in lines.iter().zip(want_lines) {
        assert_eq!(serde_json::to_value(g).unwrap(), w["out"]["ok"], "{}", w["raw"]);
    }
    let edges = f6["edges"].as_array().unwrap();
    for e in edges {
        assert!(outcome_matches(&verse_list_parse_bible_reference(e["raw"].as_str().unwrap()), &e["out"]), "{}", e["raw"]);
    }
    for l in oracle["f6"]["lists"].as_array().unwrap() {
        let lang = l["lang"].as_str().unwrap();
        let got = exhaustive_verse_list(&text, lang, &pairs(&l["book_list"]), &Compat::as_built()).unwrap();
        assert_eq!(serde_json::to_value(&got).unwrap(), l["refs"], "exhaustive verse list {lang} ({} references)", got.len());
    }
    println!("verse list: {} blocks, {} lines, {} edge strings, both localised lists identical", blocks.len(), lines.len(), edges.len());
}

#[test]
fn numeric_sort_orders_verses_by_number_and_changes_only_the_order() {
    let text = std::fs::read_to_string(repo_root().join("backend/passages/data/Spiritual_Terms_Evaluation_Exhaustive_Verse_List.txt")).unwrap();
    let built = exhaustive_verse_list(&text, "en", &[], &Compat::as_built()).unwrap();
    let fixed = exhaustive_verse_list(&text, "en", &[], &Compat::fixed()).unwrap();
    assert_eq!(built.len(), fixed.len());
    let mut a = built.clone();
    let mut b = fixed.clone();
    let key = |r: &BibleReference| format!("{}|{}|{}", r.book_code, r.start_chapter, r.start_chapter_verse_ref);
    a.sort_by_key(key);
    b.sort_by_key(key);
    assert_eq!(a, b, "the same references, in another order");
    assert!(fixed.windows(2).all(|w| w[0].book_code != w[1].book_code || w[0].start_chapter != w[1].start_chapter || w[0].start_chapter_verse_ref.parse::<i64>().unwrap_or(0) <= w[1].start_chapter_verse_ref.parse::<i64>().unwrap_or(0)));
}
