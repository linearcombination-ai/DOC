#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The passage builder, the pairing, the keep-together plan and the job against DOC's Python (`passages_oracle.json.gz`: the 18 requests of the core experiment,
//! 17 crafted and the NT survey in en + es-419) over the verse maps Python left (`verse_oracle.json.gz`). The comparison is **as built** except where the captain
//! decided otherwise (pairing by identity, bridges under every member): those requests are asserted against what the decision says, not against Python.

mod support;

use std::collections::HashMap;

use doc_passages::build::{build, plan_language, BuildError, LangInput};
use doc_passages::job::{build_job, build_job_on, cell_paragraphs, NowParts};
use doc_passages::planner::Page;
use doc_passages::model::{BibleReferenceWithAvailability, PassagesRequest};
use doc_passages::refs::PyError;
use doc_passages::{python_key, passages_key, Compat, Passage};
use doc_verse::{BookVerses, ChapterVerses, Line, LineKind, VerseText};
use serde_json::Value;
use support::fixture;

type BookKey = (String, String);

/// `(label, html)` verse maps to the model: the paragraphs Python's HTML yields as lines.
fn book_from_oracle(code: &str, chapters: &Value) -> BookVerses {
    let mut out = BookVerses { book: code.to_string(), chapters: Vec::new() };
    let Some(map) = chapters.as_object() else { return out };
    for (num, verses) in map {
        let mut vs = Vec::new();
        for v in verses.as_array().into_iter().flatten() {
            let label = v[0].as_str().unwrap_or("").to_string();
            let html = v[1].as_str().unwrap_or("");
            let (first, last) = match label.split_once('-') {
                Some((a, b)) => (a.trim().parse().unwrap_or(0), b.trim().parse().unwrap_or(0)),
                None => {
                    let n = label.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0);
                    (n, n)
                }
            };
            let lines = doc_verse::oracle::verse_paragraphs(html).into_iter().map(|text| Line { kind: LineKind::Prose, marker: String::new(), level: 0, text }).collect();
            vs.push(VerseText { written: label.clone(), label, first, last, glued: false, lines, bare_lines: None, headings: Vec::new() });
        }
        out.chapters.push(ChapterVerses { number: num.parse().unwrap_or(0), verses: vs });
    }
    out
}

fn typed_books() -> HashMap<BookKey, BookVerses> {
    let oracle = fixture("verse_oracle.json.gz");
    oracle["books"].as_array().unwrap().iter().map(|b| ((b["lang"].as_str().unwrap().to_string(), b["book"].as_str().unwrap().to_string()), book_from_oracle(b["book"].as_str().unwrap(), &b["chapters"]))).collect()
}

struct Case {
    name: String,
    rec: Value,
    req: PassagesRequest,
}

fn cases() -> Vec<Case> {
    let oracle = fixture("passages_oracle.json.gz");
    oracle["requests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|rec| Case { name: rec["name"].as_str().unwrap().to_string(), req: serde_json::from_value(rec["request"].clone()).unwrap(), rec: rec.clone() })
        .collect()
}

struct Built {
    out: Result<doc_passages::Built, BuildError>,
}

fn run(c: &Case, books: &HashMap<BookKey, BookVerses>, compat: &Compat) -> Built {
    let types = |lang: &str| -> Vec<String> { c.rec["resource_types"][lang].as_array().map(|a| a.iter().map(|t| t.as_str().unwrap().to_string()).collect()).unwrap_or_default() };
    let refs_for = |lang: &str| -> Vec<BibleReferenceWithAvailability> { c.req.bible_references.iter().filter(|b| b.reference.lang_code.as_deref() == Some(lang)).cloned().collect() };
    let lang_books = |lang: &str| -> Vec<BookVerses> { c.rec["usfm"].as_array().unwrap().iter().filter(|b| b["lang_code"] == lang).filter_map(|b| books.get(&(lang.to_string(), b["book_code"].as_str().unwrap().to_string())).cloned()).collect() };
    let p0 = plan_language(&c.req.lang0_code, &refs_for(&c.req.lang0_code), &types(&c.req.lang0_code));
    let b0 = lang_books(&c.req.lang0_code);
    let (t1, b1) = match c.req.lang1_code.as_deref().filter(|l| !l.is_empty()) {
        Some(l) => (plan_language(l, &refs_for(l), &types(l)).usfm_type, lang_books(l)),
        None => (String::new(), Vec::new()),
    };
    let out = build(&c.req, &LangInput { usfm_type: &p0.usfm_type, books: &b0, scheme: None }, &LangInput { usfm_type: &t1, books: &b1, scheme: None }, compat);
    Built { out }
}

/// DOC's passage as the oracle holds it, for comparison of everything but the verse text.
fn same_passage_header(p: &Passage, want: &Value) -> bool {
    serde_json::to_value(&p.reference).unwrap() == want["reference"] && p.localized_reference == want["localized_reference"] && p.is_available == want["is_available"].as_bool().unwrap_or(false)
}

/// What `html4docx` made of a passage's HTML: its paragraphs (whitespace collapsed), through the model the core experiment measured.
fn python_paragraphs(html: &str) -> Vec<String> {
    doc_verse::oracle::verse_paragraphs_raw(html)
}

fn squash(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

fn now(clock: &str) -> NowParts {
    let (d, t) = clock.split_once('T').unwrap();
    let dp: Vec<u32> = d.split('-').map(|x| x.parse().unwrap()).collect();
    let tp: Vec<u32> = t.split(':').map(|x| x.parse().unwrap()).collect();
    NowParts { year: dp[0] as i32, month: dp[1], day: dp[2], hour: tp[0], minute: tp[1], second: tp[2] }
}

/// The requests Python builds and the decisions leave unchanged: 15 of the 18 (the others: 2 where the captain's decisions differ from Python, 1 where
/// Python raises before building).
const DECIDED_DIFFERENT: [&str; 4] = ["f8_unequal", "f8_unsorted_equal", "f8_bridge", "f8_unknown_book"];

#[test]
fn cache_keys_match_python_for_all_18_requests() {
    let mut n = 0;
    for c in cases() {
        assert_eq!(python_key(&c.req), c.rec["key"].as_str().unwrap(), "{}", c.name);
        assert_eq!(passages_key(&c.req, &Compat::as_built()), c.rec["key"].as_str().unwrap(), "{}: as built the key is Python's", c.name);
        assert_ne!(passages_key(&c.req, &Compat::fixed()), c.rec["key"].as_str().unwrap(), "{}: another flag set, another file", c.name);
        n += 1;
    }
    assert_eq!(n, 18);
    // the golden key of DOC's own unit test
    let golden = PassagesRequest {
        lang0_code: "en".into(),
        lang0_name: "English".into(),
        lang1_code: None,
        lang1_name: None,
        bible_references: vec![BibleReferenceWithAvailability {
            reference: doc_passages::BibleReference { lang_code: Some("en".into()), book_code: "mat".into(), book_name: "Mat".into(), start_chapter: 3, start_chapter_verse_ref: "1-3".into(), end_chapter: None, end_chapter_verse_ref: None },
            is_available: true,
        }],
    };
    assert_eq!(passages_key(&golden, &Compat::as_built()), "en_mat_1passages_b3cd5734a8fa", "DOC's golden key (tests/unit/test_passages_document_request_key.py)");
}

#[test]
fn eighteen_requests_as_built() {
    let books = typed_books();
    let (mut identical, mut deliberate, mut raised) = (0, 0, 0);
    let (mut cells, mut cells_exact, mut cells_ws, mut cells_other) = (0usize, 0usize, 0usize, 0usize);
    let (mut rows, mut cs_ok, mut pb_ok, mut len_rows_ok) = (0usize, 0usize, 0usize, 0usize);
    let mut problems: Vec<String> = Vec::new();
    let (mut decided_rows, mut decided_same, mut cells_structure) = (0usize, 0usize, 0usize);
    for c in cases() {
        let built = run(&c, &books, &Compat::as_built());
        if let Some(err) = c.rec.get("error").and_then(Value::as_str) {
            match (err, &built.out) {
                ("ValueError", Err(BuildError::Passage(PyError("ValueError")))) => raised += 1,
                ("AssertionError", Ok(b)) => {
                    // Python's `assert len(lang0) == len(lang1)`: the captain's pairing fix builds the document instead
                    assert!(!b.rows.is_empty(), "{}", c.name);
                    deliberate += 1;
                }
                ("KeyError", Err(BuildError::Passage(PyError("KeyError")))) => raised += 1,
                ("KeyError", Ok(b)) => {
                    // an unknown book code: Python raises in acquisition; here every passage is empty and each says so
                    assert!(b.findings.iter().any(|f| f.code == "book_not_available"), "{}", c.name);
                    deliberate += 1;
                }
                other => problems.push(format!("{}: Python {} but Rust {:?}", c.name, other.0, other.1.as_ref().map(|b| b.rows.len()))),
            }
            continue;
        }
        let Ok(b) = &built.out else {
            problems.push(format!("{}: Rust failed where Python built", c.name));
            continue;
        };
        let l0: Vec<&Passage> = b.rows.iter().filter_map(|r| r.lang0.as_ref()).collect();
        let l1: Vec<&Passage> = b.rows.iter().filter_map(|r| r.lang1.as_ref()).collect();
        let w0 = c.rec["lang0_passages"].as_array().unwrap();
        let w1 = c.rec["lang1_passages"].as_array().unwrap();
        // every passage of both languages is there, in Python's order, with Python's reference line (pairing aside)
        assert_eq!(l0.len(), w0.len(), "{}: lang0 passages", c.name);
        let mut l1_by_ref: Vec<&Passage> = l1.clone();
        let mut sorted_w1: Vec<&Value> = w1.iter().collect();
        if c.name == "f8_unsorted_equal" {
            // Python paired by position; the passages themselves are the same set
            l1_by_ref.sort_by_key(|p| p.localized_reference.clone());
            sorted_w1.sort_by_key(|p| p["localized_reference"].as_str().unwrap().to_string());
        }
        if !b.has_lang1 {
            // a second language without a name: Python builds its passages and writes a one-column table; here a finding says they are not shown
            assert!(l1.is_empty() && (w1.is_empty() || b.findings.iter().any(|f| f.code == "second_language_unused")), "{}", c.name);
            l1_by_ref.clear();
            sorted_w1.clear();
        }
        assert_eq!(l1_by_ref.len(), sorted_w1.len(), "{}: lang1 passages", c.name);
        for (p, w) in l0.iter().zip(w0).chain(l1_by_ref.iter().zip(sorted_w1.iter().copied())) {
            if !same_passage_header(p, w) {
                problems.push(format!("{}: passage header differs: {} vs {}", c.name, p.localized_reference, w["localized_reference"]));
            }
            if DECIDED_DIFFERENT.contains(&c.name.as_str()) {
                continue;
            }
            // the cell's paragraphs against the paragraphs html4docx made from Python's HTML
            let got: Vec<String> = if p.is_available { cell_paragraphs(p).iter().map(|q| q.runs.iter().map(|r| r.text()).collect::<String>()).collect() } else { Vec::new() };
            let want: Vec<String> = if p.is_available { python_paragraphs(w["passage_text"].as_str().unwrap()) } else { Vec::new() };
            cells += 1;
            let trimmed: Vec<String> = want.iter().map(|s| s.trim().to_string()).collect();
            if got == trimmed {
                cells_exact += 1;
            } else if got.iter().map(|s| squash(s)).collect::<Vec<_>>() == want.iter().map(|s| squash(s)).collect::<Vec<_>>() {
                cells_ws += 1;
            } else if got.iter().map(|s| squash(s)).collect::<String>() == want.iter().map(|s| squash(s)).collect::<String>() {
                // the same words in the same order, paragraphs cut elsewhere: the sidecar's trailing empty block after some poetry, which USFM does not carry
                cells_structure += 1;
            } else {
                cells_other += 1;
                problems.push(format!("{}: cell {} paragraphs differ:\n   got  {:?}\n   want {:?}", c.name, p.localized_reference, got.iter().map(|s| s.chars().take(70).collect::<String>()).collect::<Vec<_>>(), want.iter().map(|s| s.chars().take(70).collect::<String>()).collect::<Vec<_>>()));
            }
        }
        // the plan: the oracle's rows are Python's positional rows
        let job = build_job_on(Page::PYTHON, &c.req, b, &now(c.rec["clock"].as_str().unwrap()), &Compat::as_built());
        let want_rows = c.rec["rows"].as_array().unwrap();
        if DECIDED_DIFFERENT.contains(&c.name.as_str()) {
            deliberate += 1;
            // decisions only: Python's rows were built from the positional pairing / without the bridge text, so these may legitimately differ
            for (jr, wr) in job.rows.iter().zip(want_rows) {
                decided_rows += 1;
                let same = jr.plan.cant_split == wr["cant_split"].as_bool().unwrap() && jr.plan.page_break_before == wr["cells"][0][0]["page_break_before"].as_bool().unwrap_or(false);
                decided_same += usize::from(same);
                if !same {
                    println!("{} decided-different row: plan {} {} vs Python {} {}", c.name, jr.plan.cant_split, jr.plan.page_break_before, wr["cant_split"], wr["cells"][0][0]["page_break_before"]);
                }
            }
            continue;
        }
        assert_eq!(job.rows.len(), want_rows.len(), "{}: rows", c.name);
        for (i, (jr, wr)) in job.rows.iter().zip(want_rows).enumerate() {
            rows += 1;
            let want_cs = wr["cant_split"].as_bool().unwrap();
            let want_pb = wr["cells"][0][0]["page_break_before"].as_bool().unwrap_or(false);
            cs_ok += usize::from(jr.plan.cant_split == want_cs);
            pb_ok += usize::from(jr.plan.page_break_before == want_pb);
            if jr.plan.cant_split != want_cs || jr.plan.page_break_before != want_pb {
                problems.push(format!("{} row {i}: plan cant_split {} page_break_before {} (estimate {}) vs Python {want_cs} {want_pb}", c.name, jr.plan.cant_split, jr.plan.page_break_before, jr.plan.estimated_height));
            }
            // the paragraph lengths of each cell: Python's dump has the cell's empty first paragraph, then the reference line, then the passage
            let mut all = true;
            for (col, wc) in wr["cells"].as_array().unwrap().iter().enumerate() {
                let want_lens: Vec<usize> = wc.as_array().unwrap().iter().skip(1).map(|p| p["len"].as_u64().unwrap() as usize).collect();
                let got_lens: Vec<usize> = match jr.cells.get(col).and_then(Option::as_ref) {
                    Some(cell) => std::iter::once(cell.reference_text.chars().count()).chain(cell.paragraphs.iter().map(|p| p.len())).collect(),
                    None => Vec::new(),
                };
                all &= want_lens == got_lens;
            }
            len_rows_ok += usize::from(all);
        }
        identical += 1;
    }
    println!("18 requests: {identical} identical to Python in content and plan; {deliberate} where the captain's decisions differ from Python or Python raised before building; {raised} where Python raised ValueError and Rust agrees");
    println!("cells (paragraph lists vs html4docx's): {cells} compared, {cells_exact} exact, {cells_ws} equal but for white space, {cells_structure} same text cut into paragraphs elsewhere, {cells_other} other");
    println!("rows of the 4 requests decided differently from Python: {decided_rows}, plan decisions equal in {decided_same}");
    println!("keep-together plan: {rows} rows; cantSplit {cs_ok}/{rows}, pageBreakBefore {pb_ok}/{rows}; paragraph lengths exact in {len_rows_ok}/{rows} rows");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    assert_eq!((cs_ok, pb_ok), (rows, rows));
}

/// The same 18 requests built from the pinned USFM (`DOC_VERSE_PINS`) instead of from Python's verse maps: the text of every passage, whatever the paragraph
/// cuts, is Python's text; the keep-together decisions are compared where the text (hence the estimate) is the same.
#[test]
fn eighteen_requests_from_the_pinned_usfm() {
    let Ok(pins) = std::env::var("DOC_VERSE_PINS") else {
        eprintln!("DOC_VERSE_PINS not set: skipped");
        return;
    };
    let oracle = fixture("verse_oracle.json.gz");
    let mut books: HashMap<BookKey, BookVerses> = HashMap::new();
    for b in oracle["books"].as_array().unwrap() {
        let (repo, lang, book) = (b["repo"].as_str().unwrap(), b["lang"].as_str().unwrap(), b["book"].as_str().unwrap());
        let Some(src) = support::usfm::read_usfm_source(&std::path::PathBuf::from(&pins).join(repo), repo, lang, book) else { continue };
        books.insert((lang.to_string(), book.to_string()), BookVerses::from_usfm(&doc_usfm::usfm::parse_book(&src)));
    }
    let (mut passages, mut same_text, mut rows, mut same_plan) = (0usize, 0usize, 0usize, 0usize);
    let mut problems = Vec::new();
    for c in cases() {
        if c.rec.get("error").is_some() || DECIDED_DIFFERENT.contains(&c.name.as_str()) {
            continue;
        }
        let built = run(&c, &books, &Compat::as_built());
        let Ok(b) = &built.out else {
            problems.push(format!("{}: failed", c.name));
            continue;
        };
        let want: Vec<&Value> = c.rec["lang0_passages"].as_array().unwrap().iter().collect();
        for (p, w) in b.rows.iter().filter_map(|r| r.lang0.as_ref()).zip(want) {
            passages += 1;
            let got: String = if p.is_available { cell_paragraphs(p).iter().map(|q| q.runs.iter().map(|r| r.text()).collect::<String>()).collect() } else { String::new() };
            let exp: String = if p.is_available { python_paragraphs(w["passage_text"].as_str().unwrap()).concat() } else { String::new() };
            if squash(&got) == squash(&exp) {
                same_text += 1;
            } else {
                problems.push(format!("{}: {} text differs\n  got  {:?}\n  want {:?}", c.name, p.localized_reference, got.chars().take(90).collect::<String>(), exp.chars().take(90).collect::<String>()));
            }
        }
        let job = build_job_on(Page::PYTHON, &c.req, b, &now(c.rec["clock"].as_str().unwrap()), &Compat::as_built());
        for (jr, wr) in job.rows.iter().zip(c.rec["rows"].as_array().unwrap()) {
            rows += 1;
            same_plan += usize::from(jr.plan.cant_split == wr["cant_split"].as_bool().unwrap() && jr.plan.page_break_before == wr["cells"][0][0]["page_break_before"].as_bool().unwrap_or(false));
        }
    }
    println!("from USFM: {passages} lang0 passages, {same_text} with Python's text (white space aside); keep-together decisions equal in {same_plan}/{rows} rows");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The keep-together plan on the DOC look's real A4 columns (4513 twips each, not Python's 4873) against Python's plan on the same rows. Python's decisions
/// are the oracle for the arithmetic ([`eighteen_requests_as_built`] plans on [`Page::PYTHON`] and agrees on every row); here the page is the one the writer
/// lays, so the estimate grows and a decision may only move one way: a row that Python lets Word split may not be kept whole, never the reverse, and a
/// row may only gain a page break. Every difference is printed.
#[test]
fn doc_look_columns_move_decisions_only_towards_splitting_and_breaking() {
    let books = typed_books();
    let (mut rows, mut taller, mut cs_changed, mut pb_changed, mut est_py, mut est_look, mut cs_width_only) = (0usize, 0usize, 0usize, 0usize, 0i64, 0i64, 0usize);
    let mut problems = Vec::new();
    for c in cases() {
        if c.rec.get("error").is_some() || DECIDED_DIFFERENT.contains(&c.name.as_str()) {
            continue;
        }
        let built = run(&c, &books, &Compat::as_built());
        let Ok(b) = &built.out else { continue };
        let clock = now(c.rec["clock"].as_str().unwrap());
        let py = build_job_on(Page::PYTHON, &c.req, b, &clock, &Compat::as_built());
        let look = build_job(&c.req, b, &clock, &Compat::as_built());
        // the effect of the width alone (Python's page height kept), for the report
        let width_only = build_job_on(Page { text_width: Page::DOC_LOOK.text_width, text_height: Page::PYTHON.text_height }, &c.req, b, &clock, &Compat::as_built());
        for (p, w) in py.rows.iter().zip(&width_only.rows) {
            cs_width_only += usize::from(p.plan.cant_split != w.plan.cant_split);
        }
        assert_eq!(look.column_widths, doc_passages::planner::column_widths(b.has_lang1));
        for (i, (p, l)) in py.rows.iter().zip(&look.rows).enumerate() {
            rows += 1;
            est_py += p.plan.estimated_height;
            est_look += l.plan.estimated_height;
            taller += usize::from(l.plan.estimated_height > p.plan.estimated_height);
            if l.plan.estimated_height < p.plan.estimated_height {
                problems.push(format!("{} row {i}: a narrower column estimated shorter ({} < {})", c.name, l.plan.estimated_height, p.plan.estimated_height));
            }
            if l.plan.cant_split != p.plan.cant_split {
                cs_changed += 1;
                println!("{} row {i}: cantSplit {} -> {} (estimate {} -> {} EMU)", c.name, p.plan.cant_split, l.plan.cant_split, p.plan.estimated_height, l.plan.estimated_height);
                if !p.plan.cant_split {
                    problems.push(format!("{} row {i}: a row Python lets split is now kept whole", c.name));
                }
            }
            if l.plan.page_break_before != p.plan.page_break_before {
                pb_changed += 1;
                println!("{} row {i}: pageBreakBefore {} -> {}", c.name, p.plan.page_break_before, l.plan.page_break_before);
                if p.plan.page_break_before {
                    problems.push(format!("{} row {i}: a page break was removed", c.name));
                }
            }
        }
    }
    println!(
        "{rows} rows; {taller} have a taller estimate on the real columns; summed estimate {est_py} -> {est_look} EMU ({:+.2} %); cantSplit changed in {cs_changed} (in {cs_width_only} by the narrower columns alone, the page's height kept), pageBreakBefore in {pb_changed}",
        (est_look as f64 / est_py as f64 - 1.0) * 100.0
    );
    assert!(rows >= 80, "the 15 requests have 89 rows");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
