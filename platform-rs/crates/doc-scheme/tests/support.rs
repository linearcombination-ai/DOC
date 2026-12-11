//! Shared by the real-repository tests: read a pinned checkout the way the jobs do (a `.usfm` file per book, or a Writer repository stitched by kitchen's `bttwriter`) into
//! the facts of a Bible.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use doc_scheme::BibleFacts;

/// The directory of pinned checkouts (`DOC_VERSE_PINS`, as the other real-corpus tests), or `None` (the test says so and passes: it needs the network to produce them).
pub fn pins() -> Option<PathBuf> {
    match std::env::var("DOC_VERSE_PINS") {
        Ok(p) if Path::new(&p).is_dir() => Some(PathBuf::from(p)),
        _ => {
            eprintln!("DOC_VERSE_PINS is not set (or not a directory): the real-repository test needs the pinned checkouts (CI: the `verse-corpus` job); skipped");
            None
        }
    }
}

/// The USFM text of every book of one repository checkout, `(lower case code, text)`: one `.usfm` file per book, or the stitched Writer book of a repository that has chapter
/// directories (its code is read from the repository's name, `abu_mat_text_reg`).
pub fn books_of(dir: &Path) -> Vec<(String, String)> {
    let mut usfm: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("usfm"))).collect();
    usfm.sort();
    let mut out = Vec::new();
    if !usfm.is_empty() {
        for p in usfm {
            let text = std::fs::read_to_string(&p).unwrap();
            let model = doc_usfm::usfm::parse_book(&text);
            out.push((model.book.to_ascii_lowercase(), text));
        }
        return out;
    }
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for d in std::fs::read_dir(dir).unwrap().flatten() {
        let name = d.file_name().to_string_lossy().to_string();
        if !d.path().is_dir() || name.starts_with('.') {
            continue;
        }
        for f in std::fs::read_dir(d.path()).unwrap().flatten() {
            let fname = f.file_name().to_string_lossy().to_string();
            if f.path().is_file() && (fname.ends_with(".txt") || fname.ends_with(".usfm")) {
                files.push((format!("{name}/{fname}"), std::fs::read(f.path()).unwrap()));
            }
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let repo = dir.file_name().unwrap().to_string_lossy().to_string();
    let code = repo.split('_').nth(1).unwrap_or("").to_ascii_lowercase();
    if files.is_empty() || code.len() != 3 {
        return out;
    }
    out.push((code.clone(), doc_usfm::stitch::stitch_writer_book(&files, &code, "")));
    out
}

/// The facts of one Bible made of one or more repository checkouts (a Writer Bible is one repository per book).
pub fn facts_of(dirs: &[PathBuf]) -> BibleFacts {
    let mut facts = BibleFacts::new();
    for d in dirs {
        for (_, text) in books_of(d) {
            facts.add_book(&doc_usfm::usfm::parse_book(&text));
        }
    }
    facts
}

pub fn abu_dirs(pins: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(pins).unwrap().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("abu_"))).collect();
    v.sort();
    v
}
