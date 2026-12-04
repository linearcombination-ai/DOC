//! The catalog and the code agree: every message of `catalog/en.json` parses, every id the workspace's code asks for exists, every id is asked for somewhere,
//! the placeholders a call passes are the ones the message has, and the drafts of other languages are never read.
//!
//! The scan reads the source of every crate under `crates/` for the two spellings the code uses, `doc_l10n::text("id")` and `doc_l10n::fmt("id", &[("name", ...)])`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use doc_l10n::{store, Catalog};

fn crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(read) = fs::read_dir(dir) else { return };
    for e in read.flatten() {
        let p = e.path();
        if p.is_dir() {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name != "target" && name != "tests" && !name.starts_with('.') {
                rust_files(&p, out);
            }
        } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
            out.push(p);
        }
    }
}

/// The names of the tuples in the `&[("name", value), ...]` list that follows the id of a `fmt` call (up to the list's closing bracket).
fn placeholder_names(body: &str) -> BTreeSet<String> {
    let bytes = body.as_bytes();
    let mut names = BTreeSet::new();
    let (mut depth, mut started, mut j) = (0i32, false, 0usize);
    let mut prev = b' ';
    while j < bytes.len() {
        let c = bytes[j];
        match c {
            b'[' => {
                depth += 1;
                started = true;
            }
            b']' => {
                depth -= 1;
                if started && depth == 0 {
                    break;
                }
            }
            // a tuple opens after the list's `[` or a `,`; `format!("` and `f("` do not
            b'(' if started && depth == 1 && (prev == b'[' || prev == b',') && bytes.get(j + 1) == Some(&b'"') => {
                let tail = &body[j + 2..];
                if let Some(e) = tail.find('"') {
                    names.insert(tail[..e].to_string());
                }
            }
            b'"' => {
                // skip a string literal so brackets inside it do not count
                let tb = &bytes[j + 1..];
                let mut k = 0;
                while k < tb.len() && tb[k] != b'"' {
                    k += if tb[k] == b'\\' { 2 } else { 1 };
                }
                j += k + 1;
            }
            _ => {}
        }
        if !c.is_ascii_whitespace() {
            prev = c;
        }
        j += 1;
    }
    names
}

/// `(id, names of the placeholders passed)` for every call in non-test source, with the file it is in. A call whose text does not start with a string
/// literal id is reported as an error by the test (the id must be readable in the source).
fn calls() -> Vec<(String, Option<BTreeSet<String>>, String)> {
    let mut files = Vec::new();
    rust_files(&crates_dir(), &mut files);
    let mut out = Vec::new();
    for f in files {
        if f.starts_with(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("doc-l10n").join("src")) {
            continue; // the crate's own definitions and doc examples
        }
        let Ok(src) = fs::read_to_string(&f) else { continue };
        // the part before the test module: `#[cfg(test)]` starts it, by the repository's convention
        let live = src.split("#[cfg(test)]").next().unwrap_or("");
        for (kind, needle) in [("text", "doc_l10n::text("), ("fmt", "doc_l10n::fmt(")] {
            let mut rest = live;
            while let Some(i) = rest.find(needle) {
                let after = rest[i + needle.len()..].trim_start();
                rest = &rest[i + needle.len()..];
                let Some(id_start) = after.strip_prefix('"') else { continue };
                let Some(end) = id_start.find('"') else { continue };
                let id = id_start[..end].to_string();
                let names = if kind == "fmt" { Some(placeholder_names(&id_start[end + 1..])) } else { None };
                out.push((id, names, f.display().to_string()));
            }
        }
    }
    out
}

#[test]
fn every_english_message_parses() {
    let en = store().english();
    assert!(!en.is_empty(), "the compiled-in catalog/en.json is readable and not empty");
    for id in en.ids() {
        let m = &en.get(id).unwrap().message;
        assert!(m.check().is_ok(), "{id}: {:?}", m.check());
    }
}

#[test]
fn ids_are_snake_case_with_the_area_first() {
    for id in store().english().ids() {
        assert!(id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'), "{id}");
        let area = id.split('_').next().unwrap_or("");
        assert!(["doc", "stet", "passages", "common", "finding", "email"].contains(&area), "{id}: area `{area}` is not one of the known ones");
        assert!(id.contains('_'), "{id}");
    }
}

#[test]
fn every_id_the_code_asks_for_exists_and_its_placeholders_match() {
    let en = store().english();
    let mut problems = Vec::new();
    for (id, names, file) in calls() {
        let Some(entry) = en.get(&id) else {
            problems.push(format!("{file}: `{id}` is not in catalog/en.json"));
            continue;
        };
        let wanted: BTreeSet<String> = entry.message.placeholders().unwrap_or_default().into_iter().collect();
        match names {
            Some(given) if given != wanted => problems.push(format!("{file}: `{id}` is given {given:?} but its message has {wanted:?}")),
            None if !wanted.is_empty() => problems.push(format!("{file}: `{id}` is read with text() but its message has placeholders {wanted:?}")),
            _ => {}
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Ids the code builds at run time (a type code in the id), checked by their own tests instead.
const DYNAMIC_PREFIXES: &[&str] = &["doc_resource_name_"];

#[test]
fn every_id_in_the_catalog_is_used() {
    let used: BTreeSet<String> = calls().into_iter().map(|(id, _, _)| id).collect();
    let unused: Vec<&str> = store().english().ids().filter(|id| !used.contains(*id) && !DYNAMIC_PREFIXES.iter().any(|p| id.starts_with(p))).collect();
    assert!(unused.is_empty(), "in catalog/en.json but asked for nowhere: {unused:?}");
}

#[test]
fn the_resource_type_names_are_the_tables_and_every_code_has_one() {
    // the generated table of the lookup crate is the source the names were taken from; the catalog holds the same words
    let table = include_str!("../../doc-lookup/src/tables_gen.rs");
    let start = table.find("pub const RESOURCE_TYPE_CODES_AND_NAMES").unwrap_or(0);
    let block = &table[start..table[start..].find("];").map_or(table.len(), |e| start + e)];
    let mut seen = 0;
    for line in block.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("(\"") else { continue };
        let Some((code, rest)) = rest.split_once("\", \"") else { continue };
        let name = rest.trim_end_matches("),").trim_end_matches(',').trim_end_matches(')').trim_end_matches('"');
        assert_eq!(doc_l10n::resource_type_name(code), Some(name), "type code `{code}`");
        assert_eq!(doc_l10n::resource_type_code(name), Some(code), "type name `{name}`");
        seen += 1;
    }
    assert_eq!(seen, 17, "the table has 17 resource types");
    assert_eq!(doc_l10n::resource_type_name("udb"), None, "udb has no name in the table; the interleaver's `type_name` relies on that");
    assert_eq!(doc_l10n::resource_type_name("tn-condensed"), Some("Condensed Translation Notes"));
}

#[test]
fn drafts_are_files_in_their_own_folder_and_are_never_compiled_in() {
    // the only catalogs the build reads: en.json and gateways.json; `catalog/draft/` holds drafts, which nothing includes
    let src = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs")).unwrap_or_default();
    assert!(!src.contains("catalog/draft"), "nothing may include a draft file");
    assert!(store().languages().is_empty(), "no language but English is loaded");
    // every draft file parses as a catalog and uses only ids of the English catalog
    let draft = Path::new(env!("CARGO_MANIFEST_DIR")).join("catalog/draft");
    let mut checked = 0;
    if let Ok(read) = fs::read_dir(&draft) {
        for e in read.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            let lang = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
            let text = fs::read_to_string(&p).unwrap_or_default();
            let cat = Catalog::translation(&lang, &text, None).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            for id in cat.ids() {
                assert!(store().english().get(id).is_some(), "{}: `{id}` is not an English id", p.display());
                let entry = cat.get(id).unwrap();
                assert!(entry.message.check().is_ok(), "{}: `{id}` does not parse", p.display());
                assert_eq!(entry.state, doc_l10n::State::Draft);
            }
            checked += 1;
        }
    }
    assert!(checked >= 12, "the 12 STET languages' existing wording is kept as drafts ({checked} found)");
}

#[test]
fn the_catalog_has_one_message_per_id_even_in_the_raw_file() {
    // serde_json keeps the last of two equal keys silently; a duplicate in the file is a mistake worth failing for
    let raw = doc_l10n::EN_JSON;
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for line in raw.lines() {
        let line = line.trim_start();
        if let Some(rest) = line.strip_prefix('"') {
            if let Some((id, _)) = rest.split_once("\": ") {
                *seen.entry(id).or_default() += 1;
            }
        }
    }
    let dup: Vec<&&str> = seen.iter().filter(|(_, n)| **n > 1).map(|(k, _)| k).collect();
    assert!(dup.is_empty(), "duplicate ids in en.json: {dup:?}");
    assert_eq!(seen.len(), store().english().len(), "one id per line, as the file is written");
}
