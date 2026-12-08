//! The catalog and the code agree: every message of `catalog/en.json` parses, every id the workspace's code asks for exists, every id is asked for somewhere,
//! the placeholders a call passes are the ones the message has, and the drafts of other languages are never read.
//!
//! The scan reads the source of every crate under `crates/` for the spellings the code uses, `doc_l10n::text("id")` and `doc_l10n::fmt("id", &[("name", ...)])`, and the
//! same two methods of a label set (`.text("id")`, `.fmt("id", ...)`).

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
        // the crate's own definitions and doc examples, except `labeler.rs` (it asks for `finding_labels_fell_back` the way every document does) and `generated.rs` (`doc_generated_on`, the footer line)
        if f.starts_with(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("doc-l10n").join("src")) && f.file_name().and_then(|n| n.to_str()).is_none_or(|n| n != "labeler.rs" && n != "generated.rs") {
            continue;
        }
        let Ok(src) = fs::read_to_string(&f) else { continue };
        // the part before the test module: `#[cfg(test)]` starts it, by the repository's convention
        let live = src.split("#[cfg(test)]").next().unwrap_or("");
        // the English reads, and the reads through a label set (`set.fmt("id", ..)`, `labels.text("id")`, the title page's `words("id", ..)`): the same ids, the same placeholders
        for (kind, needle) in [("text", "doc_l10n::text("), ("fmt", "doc_l10n::fmt("), ("text", ".text("), ("fmt", ".fmt("), ("fmt", "words(")] {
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

/// Ids the code builds at run time (a type code in the id; the five sentences of the source notes, which `doc_l10n::SOURCE_NOTE_IDS` lists and `Labeler::source_note_words` reads),
/// checked by their own tests instead.
const DYNAMIC_PREFIXES: &[&str] = &["doc_resource_name_", "common_source_note_"];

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
    // the build reads en.json, gateways.json and the approved STET translations; `catalog/draft/` holds drafts: the bridge notes of the 12 STET languages, which nothing
    // includes, and the machine drafts of the test round (six languages with a states file), which the build carries but reads only under the approval switch `draft`
    // `build.rs` lists the drafts from the directory: a language is carried when its draft file has a states file beside it; one without (the bridge notes) is inert, and is
    // allowed only next to an approved catalog (the build refuses it anywhere else)
    let draft_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("catalog/draft");
    let names: Vec<String> = fs::read_dir(&draft_dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    let mut with_states: Vec<String> = names.iter().filter_map(|n| n.strip_suffix(".states.json")).map(str::to_string).collect();
    with_states.sort();
    let inert: Vec<&str> = names.iter().filter(|n| n.ends_with(".json") && !n.ends_with(".states.json")).map(|n| n.trim_end_matches(".json")).filter(|l| !with_states.iter().any(|w| w == l)).collect();
    assert!(!with_states.is_empty());
    for lang in &inert {
        assert!(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("catalog/{lang}.json")).is_file(), "{lang}: a draft file with no states file must sit beside an approved catalog");
    }
    assert_eq!(doc_l10n::shipped_store(doc_l10n::Approval::Draft).draft_languages(), with_states.iter().map(String::as_str).collect::<Vec<_>>(), "the build carries exactly the drafts that have a states file");
    assert_eq!(store().languages().len(), 12, "English and the 12 approved STET languages are loaded; no draft is among them");
    // every draft file parses as a catalog and uses only ids of the English catalog
    let draft = Path::new(env!("CARGO_MANIFEST_DIR")).join("catalog/draft");
    let mut checked = 0;
    if let Ok(read) = fs::read_dir(&draft) {
        for e in read.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("json") || p.to_string_lossy().ends_with(".states.json") {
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
    assert!(checked >= 12, "the 12 STET languages' bridge-note wording is kept as drafts ({checked} found)");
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

#[test]
fn the_12_stet_languages_strings_are_approved_and_readable() {
    // captain, 2026-12-04: header, footer, date format and column titles approved (DLR's Word files); only the bridge notes stay draft
    let ids = ["stet_header", "stet_footer", "stet_date_format", "stet_column_source_reference", "stet_column_target_reference", "stet_column_status", "stet_column_ok"];
    let langs = ["bg", "ceb", "es-419", "fr", "gu", "id", "pt-br", "ru", "sw", "tl", "tpi", "vi"];
    for lang in langs {
        for id in ids {
            let (answered, step, _) = store().lookup(lang, id).unwrap_or_else(|| panic!("{lang} {id}"));
            assert_eq!((answered.as_str(), step), (lang, doc_l10n::Step::Exact), "{lang} {id} is read from its own approved text");
        }
        // the bridge note is not approved: it falls to English
        let (answered, _, _) = store().lookup(lang, "common_bridge_note").unwrap();
        assert_eq!(answered, "en", "{lang}: the bridge note is still a draft");
        assert_eq!(store().catalog(lang).map(|c| c.len()), Some(7), "{lang}: the seven approved strings and nothing else");
    }
}

#[test]
fn gateways_json_is_docs_own_gateway_list_plus_the_two_api_only_gateways() {
    let json: serde_json::Value = serde_json::from_str(doc_l10n::GATEWAYS_JSON).unwrap();
    let obj = json.as_object().unwrap();
    let got: std::collections::BTreeSet<&str> = obj.keys().filter(|k| !k.starts_with('_')).map(String::as_str).collect();
    assert_eq!(got.len(), 98, "DOC's 96 codes and the 2 API-only gateways");
    for (k, v) in obj.iter().filter(|(k, _)| !k.starts_with('_')) {
        assert_eq!(v.as_str(), Some(k.as_str()), "{k} maps to itself: the relations come from the API snapshot");
    }
    assert_eq!(obj["_api_only"], serde_json::json!(["arb", "hy"]));
    assert_eq!(obj["_not_in_api"], serde_json::json!(["aju"]));
    assert!(obj["_source"].as_str().unwrap().contains("GATEWAY_LANGUAGES"));
    // every gateway of the API snapshot is in the set, and `aju` (DOC's, not the API's) is not a gateway there
    let rel: serde_json::Value = serde_json::from_str(doc_l10n::GATEWAY_RELATIONS_JSON).unwrap();
    let api: std::collections::BTreeSet<&str> = rel["relations"].as_object().unwrap().values().flat_map(|v| v.as_array().unwrap().iter().map(|g| g.as_str().unwrap())).collect();
    assert!(api.is_subset(&got), "API gateways missing from the set: {:?}", api.difference(&got).collect::<Vec<_>>());
    assert!(!api.contains("aju") && got.contains("aju"));
    // when the Python source is at hand (a full checkout), the set is its list; CI's static job also holds this with `ci/gen_gateways.py --check`
    let py = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../backend/doc/domain/constants.py");
    if let Ok(src) = fs::read_to_string(py) {
        let start = src.find("GATEWAY_LANGUAGES: Final").unwrap();
        let start = start + src[start..].find("frozenset(").unwrap();
        let block = &src[src[start..].find('[').unwrap() + start..];
        let block = &block[..block.find(']').unwrap()];
        let doc: std::collections::BTreeSet<&str> = block.split('"').skip(1).step_by(2).collect();
        let want: std::collections::BTreeSet<&str> = doc.iter().copied().chain(["arb", "hy"]).collect();
        assert_eq!(doc.len(), 96);
        assert_eq!(got, want);
    }
    // the chain of a gateway language lists it once; a comment key is not a language
    let chain = store().chain("es-419");
    assert_eq!(chain.iter().filter(|(l, _)| l == "es-419").count(), 1);
}
