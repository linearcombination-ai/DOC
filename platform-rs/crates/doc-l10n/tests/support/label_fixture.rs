#![allow(dead_code)]
//! TEST-ONLY label fixture: languages that exist nowhere but in tests (private-use ISO 639 codes `qaa` to `qae`), approved here so a test can prove what happens
//! once an approved label set exists. Nothing here is compiled into a build: the file is read only by test binaries (`#[path = ".../label_fixture.rs"] mod label_fixture;`),
//! and the shipped catalog (`catalog/`) holds no text of these languages. A test builds a [`Labeler`] over its own store; `Labeler::shipped()` never sees them.
//!
//! | tag | what it is |
//! |---|---|
//! | `qaa` | a complete approved set for the DOC, Passages and STET groups (every id the groups hold) |
//! | `qac` | DOC group incomplete: `doc_testament_both` is a draft; the Passages and STET groups are complete |
//! | `qad` | DOC group stale: `doc_chapter_label` is approved for an older English text (an English change reset it); Passages and STET complete |
//! | `qab` | no catalog of its own; its gateway language is `qaa` (a relation, as the API snapshot has them) |
//! | `qae` | no catalog of its own; two gateways `qac` and `qaa`, curated in that order |
//!
//! Every message is the English one behind a marker (`[qaa] Chapter {number}`), so a test can see which language's words a document has, except the few that
//! a language would plainly write otherwise (separator, footer pattern, date format).

use doc_l10n::{source_hash, Catalog, Labeler, Store, EN_JSON};
use serde_json::{json, Map, Value};

pub const COMPLETE: &str = "qaa";
pub const GATEWAY_ONLY: &str = "qab";
pub const DOC_INCOMPLETE: &str = "qac";
pub const DOC_STALE: &str = "qad";
pub const TWO_GATEWAYS: &str = "qae";

const RELATIONS: &str = r#"{"_source": "test fixture", "_date": "2026-12-04", "_rows": 3, "_dependents": 2, "_gateways": 2, "relations": {"qab": ["qaa"], "qae": ["qac", "qaa"]}}"#;
const CURATION: &str = r#"{"_status": "TEST FIXTURE", "combinations": {"qaa+qac": ["qac", "qaa"]}}"#;

fn in_a_group(id: &str) -> bool {
    ["doc_", "passages_", "stet_", "common_"].iter().any(|p| id.starts_with(p))
}

fn text(lang: &str, id: &str, english: &str) -> String {
    match id {
        "common_list_separator" => " | ".to_string(),
        "doc_page_footer" => format!("[{lang}] p. {{page}}/{{pages}}"),
        "stet_date_format" => "%Y.%m.%d %H:%M:%S".to_string(),
        _ => format!("[{lang}] {english}"),
    }
}

/// The store: English, the two relations and the curation, and the fixture languages; `changes` are `(language, id, new text)`: the text of an approved message
/// changed (its approval stays: a person who approved the text approved this one).
pub fn store(changes: &[(&str, &str, &str)]) -> Store {
    build(&[COMPLETE], RELATIONS, changes)
}

/// A store where each of `tags` also has a complete approved set (the words `[<tag>] ...`), as `qaa` does: for a test whose requests name real languages (`es-419`) that the
/// shipped catalog has no approved DOC or Passages set for.
pub fn store_complete_for(tags: &[&str]) -> Store {
    let mut all = vec![COMPLETE];
    all.extend_from_slice(tags);
    build(&all, RELATIONS, &[])
}

/// A store where `tag` has no set of its own and its gateway language is `qaa` (a relation, as the API snapshot has them).
pub fn store_gateway_for(tag: &str) -> Store {
    let relations = format!(r#"{{"_source": "test fixture", "_date": "2026-12-04", "_rows": 1, "_dependents": 1, "_gateways": 1, "relations": {{"{tag}": ["qaa"]}}}}"#);
    build(&[COMPLETE], &relations, &[])
}

fn build(complete: &[&str], relations: &str, changes: &[(&str, &str, &str)]) -> Store {
    let mut store = Store::new(Catalog::english(EN_JSON).expect("english"));
    store.set_relations(relations).expect("relations");
    store.set_curation(CURATION).expect("curation");
    let english = doc_l10n::store().english();
    let ids: Vec<&str> = english.ids().filter(|id| in_a_group(id)).collect();
    let mut langs: Vec<&str> = complete.to_vec();
    langs.extend([DOC_INCOMPLETE, DOC_STALE]);
    for lang in langs {
        let (mut messages, mut states) = (Map::new(), Map::new());
        for id in &ids {
            let en = english.get(id).expect("id").message.source();
            let changed = changes.iter().find(|(l, i, _)| *l == lang && i == id).map(|(_, _, t)| (*t).to_string());
            messages.insert((*id).to_string(), Value::String(changed.unwrap_or_else(|| text(lang, id, en))));
            let approved = match (lang, *id) {
                (DOC_INCOMPLETE, "doc_testament_both") => None,
                (DOC_STALE, "doc_chapter_label") => Some(source_hash("Chapter {n}")),
                _ => Some(source_hash(en)),
            };
            if let Some(h) = approved {
                states.insert((*id).to_string(), json!({"state": "approved", "en": h}));
            }
        }
        store.add(Catalog::translation(lang, &Value::Object(messages).to_string(), Some(&Value::Object(states).to_string())).expect("fixture catalog"));
    }
    store
}

/// A labeler over [`store`] with no change.
pub fn labeler() -> Labeler {
    Labeler::with_store(store(&[]))
}

/// A labeler over [`store`] with some approved text changed.
pub fn labeler_with(changes: &[(&str, &str, &str)]) -> Labeler {
    Labeler::with_store(store(changes))
}

/// A labeler over [`store_complete_for`].
pub fn labeler_complete_for(tags: &[&str]) -> Labeler {
    Labeler::with_store(store_complete_for(tags))
}

/// A labeler over [`store_gateway_for`].
pub fn labeler_gateway_for(tag: &str) -> Labeler {
    Labeler::with_store(store_gateway_for(tag))
}
