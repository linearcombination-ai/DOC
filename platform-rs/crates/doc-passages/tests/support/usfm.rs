//! Reading the USFM of a pinned repository the way the job reads it (a single `.usfm` file, or a Writer repository stitched; `\cl` removed; Python's repairs applied by the test-only oracle: DOC itself does not repair),
//! for the tests that build Passages from real USFM (`DOC_VERSE_PINS`, see `ci/fetch_pins.sh`).
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use doc_verse::Compat;

pub fn read_usfm_source(dir: &Path, repo: &str, lang: &str, book: &str) -> Option<String> {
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

