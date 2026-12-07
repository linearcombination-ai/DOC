#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The Rust writer over the 11 documents the core experiment's Python made (`stet_oracle.json.gz`: 7 pairs of the real source files, 4 crafted sources). Each
//! document is built **by the Rust core** from Python's own parsed entries, its book lists, its resource types and the verse maps it left (as `doc-stet`'s golden tests
//! do, which prove the text equal to Python's), under the **default flag set** (as built plus the bridge text under every member verse and the bullet styles), then written by the
//! STET writer (DOC's look since stage 7). The documents go to `DOC_STET_DOCX_OUT`; in CI `ci/stet_docx_compare.py` compares them with what DOC's `generate_docx` makes from the same
//! entries (`ci/stet_docx_oracle.py`). Here the documents are only checked well-formed and for the table count; without the variable they go to a temporary directory.
//!
//! The bridge default changes none of the 9,820 passages of these documents (`doc-stet`'s `the_default_set_differs_from_python_only_where_a_bridge_member_verse_had_no_text`)
//! and the bullet default acts on the reading of a source file (these entries are Python's own), so no document differs from Python's content for them; with
//! `DOC_STET_AS_PYTHON` set both are switched off (`-bridge_aware_lookup,-bullet_styles`) for the strict as-Python run.

mod oracle_docs;

use std::path::PathBuf;

use doc_stet::Compat;
use doc_stet_handler::docx::stet_docx;
use oracle_docs::Oracle;

#[test]
fn eleven_documents_from_pythons_entries_are_written_well_formed() {
    let out: PathBuf = match std::env::var("DOC_STET_DOCX_OUT") {
        Ok(d) => PathBuf::from(d),
        Err(_) => std::env::temp_dir().join(format!("stet-docx-{}", std::process::id())),
    };
    std::fs::create_dir_all(&out).unwrap();
    let rtl_out: Option<PathBuf> = std::env::var("DOC_STET_DOCX_RTL_OUT").ok().map(PathBuf::from);
    if let Some(d) = &rtl_out {
        std::fs::create_dir_all(d).unwrap();
    }
    let compat = if std::env::var("DOC_STET_AS_PYTHON").is_ok() { Compat::default().with_overrides("-bridge_aware_lookup,-bullet_styles").unwrap() } else { Compat::default() };
    let oracle = Oracle::load();
    let (mut made, mut tables, mut rows) = (0, 0, 0);
    for name in oracle.names() {
        let job = oracle.job(&name, &compat);
        let docx = stet_docx(&job).unwrap();
        for (n, bytes) in doc_docx::package::read_parts(&docx).unwrap() {
            roxmltree::Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap_or_else(|e| panic!("{name}/{n}: {e}"));
        }
        let xml = String::from_utf8(doc_docx::package::read_parts(&docx).unwrap().into_iter().find(|(n, _)| n == "word/document.xml").unwrap().1).unwrap();
        let tbls = xml.matches("<w:tbl>").count();
        assert_eq!(tbls, job.entries.len(), "{name}: a table per word");
        tables += tbls;
        rows += job.entries.iter().map(|e| 1 + 2 * e.entry.passage_entries.len()).sum::<usize>();
        std::fs::write(out.join(format!("{name}.docx")), &docx).unwrap();
        // the same job as a right-to-left one (an Urdu label set, both columns right to left): `ci/stet_docx_compare.py --rtl-markup` compares these variants with Python's
        // documents too, and they differ from them by the right-to-left markup and by nothing else
        if let Some(rtl_out) = &rtl_out {
            let mut rtl_job = job.clone();
            rtl_job.rtl = doc_stet_handler::docx::rtl_layout("ur", &[("ur", false), ("ar", false)]);
            std::fs::write(rtl_out.join(format!("{name}.docx")), stet_docx(&rtl_job).unwrap()).unwrap();
        }
        made += 1;
    }
    println!("{made} documents, {tables} tables, {rows} rows, written to {}", out.display());
    assert_eq!(made, 11);
}
