#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The Rust writer over the 15 documents the core experiment's Python made (`passages_oracle.json.gz`: 14 crafted requests and the 63-row NT survey in two
//! languages; the other 3 of the 18 are requests DOC raised on). Each document is made from **Python's own passages** (the HTML DOC's `get_passages` built,
//! read as `html4docx` reads it) and **Python's own keep-together decisions** (`cantSplit`, `pageBreakBefore`, per row, as the oracle recorded them), so what
//! is under test is the writer alone: the package, the table, the properties, the runs, the header and the footer.
//!
//! The documents are written to `DOC_PASSAGES_DOCX_OUT` (CI: `ci/passages_docx_compare.py` compares them with what DOC's `generate_docx` makes from the same
//! passages, and with the core experiment's structure dumps); without it they go to a temporary directory and only the checks below run. The builder and the
//! planner are compared with Python in `doc-passages`' tests (stage 2); the two together are what a request is.

mod support;

use std::path::PathBuf;

use doc_passages::planner::column_widths;
use doc_passages::{JobCell, JobRow, NowParts, PassagesDocJob, RowPlan};
use doc_passages_handler::docx::passages_docx;
use serde_json::Value;
use support::*;

fn now(clock: &str) -> NowParts {
    let (d, t) = clock.split_once('T').unwrap();
    let dp: Vec<u32> = d.split('-').map(|x| x.parse().unwrap()).collect();
    let tp: Vec<u32> = t.split(':').map(|x| x.parse().unwrap()).collect();
    NowParts { year: dp[0] as i32, month: dp[1], day: dp[2], hour: tp[0], minute: tp[1], second: tp[2] }
}

fn cell(p: &Value) -> JobCell {
    let available = p["is_available"].as_bool().unwrap();
    JobCell { reference_text: p["localized_reference"].as_str().unwrap().to_string(), is_available: available, paragraphs: if available { html_paragraphs(p["passage_text"].as_str().unwrap()) } else { Vec::new() }, no_text_note: None }
}

/// DOC's `generate_docx` on the oracle's record, as a job: pairs by position (`zip`), the header with a second name only when `lang1_name` is truthy, one
/// column when `lang1_code` or `lang1_name` is null.
fn job_of(rec: &Value) -> PassagesDocJob {
    let req = &rec["request"];
    let has_lang1 = !req["lang1_code"].is_null() && !req["lang1_name"].is_null();
    let l0 = rec["lang0_passages"].as_array().unwrap();
    let l1 = rec["lang1_passages"].as_array().unwrap();
    let rows_oracle = rec["rows"].as_array().unwrap();
    let n = if has_lang1 { l0.len().min(l1.len()) } else { l0.len() };
    assert_eq!(rows_oracle.len(), n, "{}: rows", rec["name"]);
    let rows: Vec<JobRow> = (0..n)
        .map(|i| {
            let mut cells = vec![Some(cell(&l0[i]))];
            if has_lang1 {
                cells.push(Some(cell(&l1[i])));
            }
            let r = &rows_oracle[i];
            JobRow { cells, plan: RowPlan { cant_split: r["cant_split"].as_bool().unwrap(), page_break_before: r["cells"][0][0]["page_break_before"].as_bool().unwrap_or(false), estimated_height: 0 } }
        })
        .collect();
    let name0 = req["lang0_name"].as_str().unwrap();
    let header_text = match req["lang1_name"].as_str().filter(|s| !s.is_empty()) {
        Some(n1) => format!("Passages: {name0}/{n1}"),
        None => format!("Passages: {name0}"),
    };
    let now = now(rec["clock"].as_str().unwrap());
    PassagesDocJob {
        version: 1,
        title_text: None,
        header_text,
        footer_text: format!("Generated on {:04}-{:02}-{:02} {:02}:{:02}:{:02}", now.year, now.month, now.day, now.hour, now.minute, now.second),
        now,
        has_lang1,
        column_widths: column_widths(has_lang1),
        rows,
        empty_verse_languages: Vec::new(),
        verse_notices: Vec::new(),
        compat: Vec::new(),
        rtl: Default::default(),
    }
}

#[test]
fn fifteen_documents_from_pythons_passages_and_decisions_are_written_well_formed() {
    let out: PathBuf = match std::env::var("DOC_PASSAGES_DOCX_OUT") {
        Ok(d) => PathBuf::from(d),
        Err(_) => std::env::temp_dir().join(format!("passages-docx-{}", std::process::id())),
    };
    std::fs::create_dir_all(&out).unwrap();
    let rtl_out: Option<PathBuf> = std::env::var("DOC_PASSAGES_DOCX_RTL_OUT").ok().map(PathBuf::from);
    if let Some(d) = &rtl_out {
        std::fs::create_dir_all(d).unwrap();
    }
    let oracle = fixture("passages_oracle.json.gz");
    let mut made = 0;
    let mut rows = 0;
    for rec in oracle["requests"].as_array().unwrap() {
        if rec.get("error").is_some() {
            continue;
        }
        let name = rec["name"].as_str().unwrap();
        let job = job_of(rec);
        let docx = passages_docx(&job).unwrap();
        // zip and XML well-formed, every part
        for (n, bytes) in doc_docx::package::read_parts(&docx).unwrap() {
            roxmltree::Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap_or_else(|e| panic!("{name}/{n}: {e}"));
        }
        // the table has the rows of the oracle and the columns of the job
        let xml = part(&docx, "word/document.xml");
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let tbl = doc.descendants().find(|n| is(*n, "tbl")).unwrap();
        assert_eq!(kids(tbl, "tr").len(), job.rows.len(), "{name}");
        assert_eq!(kids(kids(tbl, "tblGrid")[0], "gridCol").len(), if job.has_lang1 { 2 } else { 1 }, "{name}");
        rows += job.rows.len();
        std::fs::write(out.join(format!("{name}.docx")), &docx).unwrap();
        // the same job with every column right to left (the right-to-left variants `ci/passages_docx_compare.py --rtl-markup` compares with Python's documents: they
        // differ from them by the right-to-left markup and by nothing else)
        if let Some(rtl_out) = &rtl_out {
            let mut rtl_job = job.clone();
            let columns: Vec<(&str, bool)> = if job.has_lang1 { vec![("ar", true), ("ur", true)] } else { vec![("ar", true)] };
            rtl_job.rtl = doc_passages_handler::docx::rtl_layout("en", &columns);
            std::fs::write(rtl_out.join(format!("{name}.docx")), passages_docx(&rtl_job).unwrap()).unwrap();
        }
        made += 1;
    }
    println!("{made} documents, {rows} rows, written to {}", out.display());
    assert_eq!(made, 15);
}
