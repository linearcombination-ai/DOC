#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The exit test of the reader: the same `SourceTable` and `RgParagraphs` JSON as python-docx for the 18 bundled files.
//!
//! `DOC_WORDREAD_ORACLE` is a directory written by `ci/wordread_oracle.py` (python-docx 1.2.0). Without it the comparison is skipped (a developer without Python);
//! CI sets `DOC_WORDREAD_ORACLE_REQUIRED=1`, and then a missing oracle is a failure.

use std::path::{Path, PathBuf};

use doc_wordread::{read_rg, read_stet, Column4, Severity};

fn data(dir: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../backend").join(dir)
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "docx")).collect();
    v.sort();
    v
}

fn oracle_dir() -> Option<PathBuf> {
    match std::env::var("DOC_WORDREAD_ORACLE") {
        Ok(d) if !d.is_empty() => Some(PathBuf::from(d)),
        _ => {
            assert!(std::env::var("DOC_WORDREAD_ORACLE_REQUIRED").is_err(), "DOC_WORDREAD_ORACLE_REQUIRED is set but DOC_WORDREAD_ORACLE is not");
            eprintln!("DOC_WORDREAD_ORACLE is not set: the python-docx comparison is skipped");
            None
        }
    }
}

fn expected(dir: &Path, file: &Path) -> serde_json::Value {
    let name = format!("{}.json", file.file_name().unwrap().to_string_lossy());
    serde_json::from_str(&std::fs::read_to_string(dir.join(name)).unwrap()).unwrap()
}

#[test]
fn the_13_stet_files_read_as_python_docx_reads_them() {
    let stet = files(&data("stet/data"));
    assert_eq!(stet.len(), 13, "the 13 bundled STET word lists");
    let Some(oracle) = oracle_dir() else { return };
    for f in &stet {
        let read = read_stet(&std::fs::read(f).unwrap()).unwrap();
        let got = serde_json::to_value(&read.value).unwrap();
        assert!(got == expected(&oracle, f), "{}: the SourceTable differs from python-docx's", f.display());
    }
}

#[test]
fn the_5_reviewers_guide_files_read_as_python_docx_reads_them() {
    let rg = files(&data("passages/data/en_rg"));
    assert_eq!(rg.len(), 5, "the 5 bundled Reviewer's Guide files");
    let Some(oracle) = oracle_dir() else { return };
    for f in &rg {
        let read = read_rg(&std::fs::read(f).unwrap()).unwrap();
        let got = serde_json::to_value(&read.value).unwrap();
        assert!(got == expected(&oracle, f), "{}: the RgParagraphs differ from python-docx's", f.display());
    }
}

/// What the 18 files say about themselves, as findings: nothing that is a warning about structure we do not know (the bundled files are the known shapes).
#[test]
fn the_bundled_files_raise_only_the_known_findings() {
    for f in files(&data("stet/data")) {
        let read = read_stet(&std::fs::read(&f).unwrap()).unwrap();
        // the one warning the STET files raise: a stray "`" in a paragraph after the table (8 of the 13 files); harmless, and reported
        let warnings: Vec<_> = read.findings.iter().filter(|x| x.severity == Severity::Warning && x.code != "body_text_outside_table").collect();
        assert!(warnings.is_empty(), "{}: unexpected warnings {warnings:?}", f.display());
        assert_eq!(read.value.tables.len(), 1, "{}: one table", f.display());
        for r in &read.value.tables[0].rows {
            assert!(r.cells.len() == 3 || r.cells.len() == 4, "{}: 3 or 4 cells", f.display());
        }
    }
    for f in files(&data("passages/data/en_rg")) {
        let read = read_rg(&std::fs::read(&f).unwrap()).unwrap();
        let warnings: Vec<_> = read.findings.iter().filter(|x| x.severity == Severity::Warning).collect();
        assert!(warnings.is_empty(), "{}: unexpected warnings {warnings:?}", f.display());
    }
}

/// `stet_tpi.docx` is the fixture of the fourth cell: both shapes in one document, and a marked-up row has a third cell that is ignored.
#[test]
fn tpi_has_both_fourth_cell_shapes_and_marked_rows_ignore_the_third_cell() {
    let read = read_stet(&std::fs::read(data("stet/data/stet_tpi.docx")).unwrap()).unwrap();
    let rows = &read.value.tables[0].rows;
    let (mut bold, mut marked, mut ignored3) = (0, 0, 0);
    for r in rows {
        match r.column4() {
            Column4::BoldList { phrases } => {
                bold += 1;
                assert!(!r.column3_ignored());
                assert!(!phrases.is_empty());
            }
            Column4::Marked { blocks } => {
                marked += 1;
                assert!(!blocks.is_empty(), "a marked-up row has blocks");
                assert!(r.column3_ignored());
                if !r.cells[2].trim().is_empty() {
                    ignored3 += 1;
                }
            }
            Column4::Absent => {}
        }
    }
    assert_eq!((bold, marked, ignored3), (53, 49, 49), "tpi: 53 rows with a bold list, 49 marked-up (all with a third cell the Python parser ignores)");
    assert!(read.findings.iter().any(|f| f.code == "column4_shapes" && f.message.contains("53 with a bold-word list") && f.message.contains("49 with marked-up")));
}
