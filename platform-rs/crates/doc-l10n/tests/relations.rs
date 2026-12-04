//! The relation snapshot (`catalog/gateway_relations.json`, DOC's language API at a date): the reader, the order, the committed file's own invariants, and the
//! promise that nothing changes until a rule is passed: the default chain, lookup and labels of every language in the snapshot equal what a store without it gives.
//! No rule is chosen; the rules below belong to the tests only.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use doc_l10n::{no_relative_gateway, Catalog, Store, EN_JSON, GATEWAYS_JSON, GATEWAY_CURATION_JSON, GATEWAY_RELATIONS_JSON};

/// What `ci/refresh_gateway_relations.py` makes from `tests/fixtures/gateway_relations/page{1,2}.json` (the python test holds the file equal to that).
const FIXTURE: &str = include_str!("fixtures/gateway_relations/expected.json");

fn with(json: &str) -> Store {
    let mut s = Store::new(Catalog::english(EN_JSON).unwrap());
    s.set_relations(json).unwrap();
    s
}

fn real() -> &'static Store {
    doc_l10n::store()
}

fn chain(s: &Store, lang: &str) -> Vec<String> {
    s.chain(lang).into_iter().map(|(t, st)| format!("{t}:{st:?}")).collect()
}

#[test]
fn the_reader_gives_a_languages_gateways_in_the_stored_order() {
    let s = with(FIXTURE);
    let info = s.relations_info().unwrap();
    assert_eq!((info.rows, info.dependents, info.gateways, info.date.as_str()), (34, 21, 13, "2026-12-04"));
    assert!(info.source.starts_with("https://api.bibleineverylanguage.org/v1/graphql"));
    assert_eq!(s.candidate_gateways("cds"), ["ar", "arb", "fr"]);
    assert_eq!(s.candidate_gateways("kmr-SY-jazira"), ["ar", "arb", "en"], "case of the API's own spelling is folded");
    assert_eq!(s.candidate_gateways("KMR_sy_JAZIRA"), ["ar", "arb", "en"], "case and underscore of the asked tag");
    assert_eq!(s.candidate_gateways("aoa"), ["pt", "pt-br"]);
    assert_eq!(s.candidate_gateways("hni-x-Bu4Du1 Hani"), ["zh"], "a code with a space is kept as it is");
    assert_eq!(s.candidate_gateways("ur-deva"), ["hi"], "a script code has its own row");
}

#[test]
fn a_dialect_or_region_tag_without_its_own_row_uses_the_nearest_parent_and_a_stranger_has_none() {
    let s = with(FIXTURE);
    assert_eq!(s.candidate_gateways("aoa-x-somedialect"), ["pt", "pt-br"], "private use to its language");
    assert_eq!(s.candidate_gateways("gl-ES"), ["es", "es-419"], "region to its language");
    assert!(s.candidate_gateways("ur-latn").is_empty(), "a script subtag is not a child of `ur`, and `ur` has no row here");
    assert!(s.candidate_gateways("zz").is_empty());
    assert!(s.candidate_gateways("").is_empty());
    assert!(s.candidate_gateways("pt").is_empty(), "a gateway that is nobody's dependent has no gateway");
}

#[test]
fn the_stored_order_is_kept_not_sorted_again() {
    let hand = r#"{"_source":"s","_date":"d","_rows":3,"_dependents":1,"_gateways":3,"relations":{"xx":["zz","aa","mm"]}}"#;
    assert_eq!(with(hand).candidate_gateways("xx"), ["zz", "aa", "mm"]);
}

#[test]
fn a_snapshot_that_does_not_add_up_or_is_not_the_shape_is_refused() {
    let ok = r#"{"_source":"s","_date":"d","_rows":2,"_dependents":1,"_gateways":2,"relations":{"xx":["a","b"]}}"#;
    let mut s = Store::new(Catalog::english("{}").unwrap());
    assert!(s.set_relations(ok).is_ok());
    for (what, bad) in [
        ("rows", ok.replace("\"_rows\":2", "\"_rows\":3")),
        ("dependents", ok.replace("\"_dependents\":1", "\"_dependents\":2")),
        ("gateways", ok.replace("\"_gateways\":2", "\"_gateways\":1")),
        ("source", ok.replace("\"_source\":\"s\",", "")),
        ("repeat", ok.replace("[\"a\",\"b\"]", "[\"a\",\"a\"]")),
        ("self", ok.replace("[\"a\",\"b\"]", "[\"xx\",\"b\"]")),
        ("empty list", ok.replace("[\"a\",\"b\"]", "[]").replace("\"_rows\":2", "\"_rows\":0").replace("\"_gateways\":2", "\"_gateways\":0")),
        ("not a string", ok.replace("[\"a\",\"b\"]", "[\"a\",2]")),
        ("not a list", ok.replace("[\"a\",\"b\"]", "\"a\"")),
        ("two keys, one language", ok.replace("\"xx\":[\"a\",\"b\"]", "\"xx\":[\"a\",\"b\"],\"XX\":[\"c\"]").replace("\"_rows\":2", "\"_rows\":3")),
        ("array", "[]".to_string()),
        ("not json", "{".to_string()),
    ] {
        let mut t = Store::new(Catalog::english("{}").unwrap());
        assert!(t.set_relations(&bad).is_err(), "{what} must be refused");
        assert!(t.candidate_gateways("xx").is_empty(), "{what}: a refused file leaves nothing behind");
    }
}

#[test]
fn the_committed_snapshot_is_readable_and_its_header_and_order_hold() {
    let json: serde_json::Value = serde_json::from_str(GATEWAY_RELATIONS_JSON).unwrap();
    let rel = json["relations"].as_object().unwrap();
    // the keys are in plain code order, each list is in plain code order without repeats, and nobody is their own gateway
    let keys: Vec<&String> = rel.keys().collect();
    assert!(keys.windows(2).all(|w| w[0] < w[1]), "dependents in ascending code order, none twice");
    let mut rows = 0;
    let mut gateways = std::collections::BTreeSet::new();
    for (dep, list) in rel {
        let list: Vec<&str> = list.as_array().unwrap().iter().map(|g| g.as_str().unwrap()).collect();
        assert!(!list.is_empty() && list.windows(2).all(|w| w[0] < w[1]), "{dep}: gateways ascending, none twice");
        assert!(!list.contains(&dep.as_str()), "{dep} is not its own gateway");
        rows += list.len();
        gateways.extend(list);
    }
    assert_eq!(json["_rows"].as_u64().unwrap() as usize, rows);
    assert_eq!(json["_dependents"].as_u64().unwrap() as usize, rel.len());
    assert_eq!(json["_gateways"].as_u64().unwrap() as usize, gateways.len());
    for key in ["_source", "_query", "_date", "_order"] {
        assert!(json[key].as_str().is_some_and(|s| !s.is_empty()), "{key} is recorded");
    }
    assert_eq!((rows, rel.len(), gateways.len()), (8967, 8641, 97), "the snapshot read on 2026-12-04; a refresh changes these three numbers and this line");
    // and the build's store has read it
    let info = real().relations_info().unwrap();
    assert_eq!((info.rows, info.dependents, info.gateways), (rows, rel.len(), gateways.len()));
}

#[test]
fn facts_of_the_data_that_the_report_states() {
    let s = real();
    assert_eq!(s.candidate_gateways("aoa"), ["pt", "pt-br"]);
    assert_eq!(s.candidate_gateways("aao"), ["ar", "arb"]);
    assert_eq!(s.candidate_gateways("cds"), ["ar", "arb", "fr"]);
    // the 12 STET languages each have `en` as their only gateway
    for l in ["bg", "ceb", "es-419", "fr", "gu", "id", "pt-br", "ru", "sw", "tl", "tpi", "vi"] {
        assert_eq!(s.candidate_gateways(l), ["en"], "{l}");
    }
}

#[test]
fn the_none_rule_is_the_chain_as_it_was_before_the_snapshot_and_the_stet_twelve_are_unchanged_by_the_default() {
    // a store with everything the build has except the relation snapshot and the curation
    let mut before = Store::new(Catalog::english(EN_JSON).unwrap());
    before.set_gateways(GATEWAYS_JSON).unwrap();
    let after = real();
    let json: serde_json::Value = serde_json::from_str(GATEWAY_RELATIONS_JSON).unwrap();
    let mut langs: Vec<String> = json["relations"].as_object().unwrap().keys().cloned().collect();
    langs.extend(["en", "", "es-419", "bg", "pt-br-x-nothing", "ur-deva"].map(String::from));
    for lang in &langs {
        let none: Vec<_> = after.chain_with(lang, &no_relative_gateway);
        assert_eq!(chain(&before, lang), none.iter().map(|(t, st)| format!("{t}:{st:?}")).collect::<Vec<_>>(), "the none rule, {lang:?}");
        // the default is rule C and is only ever longer by gateways, then English as before
        let default = after.chain(lang);
        assert_eq!(default, after.chain_with(lang, &|l, c| after.curated_gateways(l, c)), "{lang:?}");
        assert_eq!(default.last().map(|(t, _)| t.as_str()), Some("en"));
    }
    // the twelve languages whose strings are approved, and English: the default chain, labels and lookups are identical to the none rule's (each is answered by its own tag)
    for l in ["bg", "ceb", "es-419", "fr", "gu", "id", "pt-br", "ru", "sw", "tl", "tpi", "vi", "en"] {
        assert_eq!(after.chain(l), after.chain_with(l, &no_relative_gateway), "{l}");
        let (a, b) = (after.labels(l, &["stet_"]), after.labels_with(l, &["stet_"], &no_relative_gateway));
        assert_eq!((a.language(), a.step(), a.version()), (b.language(), b.step(), b.version()), "{l}");
        for id in ["stet_header", "stet_footer", "stet_date_format", "stet_column_status", "doc_chapter_label", "common_bridge_note"] {
            assert_eq!(after.lookup(l, id).map(|(t, st, e)| (t, st, e.message.source().to_string())), after.lookup_with(l, id, &no_relative_gateway).map(|(t, st, e)| (t, st, e.message.source().to_string())), "{l} {id}");
        }
    }
}

fn rust_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    for e in read.flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n != "target" && n != "node_modules") {
                rust_files(&p, out);
            }
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

#[test]
fn nothing_outside_this_crate_asks_the_store_for_a_chain_labels_or_lookup_except_stets_own_table_test() {
    // rule C is the default, so a document that asked the store for a language's labels would change when a relative gateway is approved. None does: the documents read
    // English through `text` / `fmt`. The one user of `store()` is a unit test of doc-stet that reads the twelve STET languages' own strings.
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap();
    let mut files = Vec::new();
    rust_files(&crates, &mut files);
    let mut users: Vec<String> = files
        .iter()
        .filter(|p| !p.components().any(|c| c.as_os_str() == "doc-l10n"))
        .filter(|p| std::fs::read_to_string(p).is_ok_and(|s| s.contains("doc_l10n::store()") || s.contains("doc_l10n::Store")))
        .map(|p| p.strip_prefix(&crates).unwrap().to_string_lossy().replace('\\', "/"))
        .collect();
    users.sort();
    assert_eq!(users, ["doc-stet/src/strings.rs"], "a new user of the store must be checked against rule C (and this test updated on purpose)");
}

#[test]
fn rule_c_is_the_default_one_gateway_as_it_is_several_in_the_curated_order() {
    let s = real();
    let c = |l: &str| chain(s, l);
    // one gateway
    assert_eq!(c("abz"), ["abz:Exact", "id:Gateway", "en:English"]);
    // several: all of them, in the curated order (the draft: largest content first)
    assert_eq!(c("aoa"), ["aoa:Exact", "pt-br:Gateway", "pt:Gateway", "en:English"]);
    assert_eq!(c("aao"), ["aao:Exact", "arb:Gateway", "ar:Gateway", "en:English"]);
    assert_eq!(c("cds"), ["cds:Exact", "arb:Gateway", "fr:Gateway", "ar:Gateway", "en:English"]);
    // `en` among the gateways is English, the last step as itself
    assert_eq!(c("arb"), ["arb:Exact", "ar:Gateway", "en:English"]);
    // a language with none: as before
    assert_eq!(c("zz"), ["zz:Exact", "en:English"]);
    // labels follow: `abz` takes `id`'s approved STET set; `aoa` takes `pt-br`'s (pt has none, pt-br is first anyway)
    assert_eq!(s.labels("abz", &["stet_"]).language(), "id");
    assert_eq!(s.labels("aoa", &["stet_"]).language(), "pt-br");
    assert_eq!(s.labels("cds", &["stet_"]).language(), "fr", "arb has no set, fr has");
    // the none rule is still there
    assert_eq!(s.labels_with("abz", &["stet_"], &no_relative_gateway).language(), "en");
}

#[test]
fn a_rule_passed_by_the_caller_still_replaces_the_default() {
    let s = real();
    let first = |_: &str, c: &[&str]| c.iter().take(1).map(|x| x.to_string()).collect::<Vec<_>>();
    let all = |_: &str, c: &[&str]| c.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let liar = |_: &str, _: &[&str]| vec!["zh".to_string(), "pt-br".to_string(), "en".to_string()];
    let with_rule = |l: &str, r: &dyn Fn(&str, &[&str]) -> Vec<String>| s.chain_with(l, r).into_iter().map(|(t, st)| format!("{t}:{st:?}")).collect::<Vec<_>>();
    assert_eq!(with_rule("aoa", &first), ["aoa:Exact", "pt:Gateway", "en:English"], "stored order, first");
    assert_eq!(with_rule("aoa", &all), ["aoa:Exact", "pt:Gateway", "pt-br:Gateway", "en:English"], "stored order, all");
    assert_eq!(with_rule("aoa", &liar), ["aoa:Exact", "pt-br:Gateway", "pt:Gateway", "en:English"], "zh is not a candidate, en is the last step as itself");
    assert_eq!(with_rule("zz", &all), ["zz:Exact", "en:English"]);
    assert_eq!(with_rule("en", &all), ["en:Exact"]);
    assert_eq!(s.labels_with("aoa", &["stet_"], &first).language(), "en", "pt has no set");
    assert_eq!(s.labels_with("aoa", &["stet_"], &all).language(), "pt-br");
}

const CURATION: &str = include_str!("fixtures/gateway_relations/expected_curation.json");

#[test]
fn the_curation_reader_gives_the_order_and_the_status_and_refuses_what_does_not_match() {
    let mut s = with(FIXTURE);
    let info = s.set_curation(CURATION).unwrap();
    assert_eq!((info.status.as_str(), info.reviewed_by, info.reviewed_on, info.combinations), ("UNREVIEWED DRAFT", None, None, 7));
    let c = s.candidate_gateways("kmr-SY-jazira");
    assert_eq!(s.curated_gateways("kmr-sy-jazira", &c), ["en", "arb", "ar"]);
    let one = s.candidate_gateways("abz");
    assert_eq!(s.curated_gateways("abz", &one), ["id"]);
    // a set the file does not name falls back to the stored order
    assert_eq!(s.curated_gateways("x", &["q", "p"]), ["q", "p"]);
    for (what, bad) in [
        ("status missing", r#"{"combinations":{}}"#.to_string()),
        ("not the same set", r#"{"_status":"x","combinations":{"a+b":["a","c"]}}"#.to_string()),
        ("repeat", r#"{"_status":"x","combinations":{"a+b":["a","a","b"]}}"#.to_string()),
        ("one gateway", r#"{"_status":"x","combinations":{"a":["a"]}}"#.to_string()),
        ("unsorted key", r#"{"_status":"x","combinations":{"b+a":["a","b"]}}"#.to_string()),
        ("not a list", r#"{"_status":"x","combinations":{"a+b":"a"}}"#.to_string()),
        ("not json", "{".to_string()),
    ] {
        assert!(Store::new(Catalog::english("{}").unwrap()).set_curation(&bad).is_err(), "{what}");
    }
    let signed = CURATION.replace("\"_reviewed_by\": null", "\"_reviewed_by\": \"A. Reviewer\"").replace("UNREVIEWED DRAFT", "REVIEWED");
    assert_eq!(s.set_curation(&signed).unwrap().reviewed_by.as_deref(), Some("A. Reviewer"));
}

#[test]
fn the_committed_curation_is_a_marked_unreviewed_draft_that_names_every_combination_of_the_snapshot() {
    let info = real().curation_info().unwrap();
    assert_eq!(info.status, "UNREVIEWED DRAFT", "when a reviewer signs the file, this test changes with it, on purpose");
    assert_eq!((info.reviewed_by.as_deref(), info.reviewed_on.as_deref()), (None, None));
    let json: serde_json::Value = serde_json::from_str(GATEWAY_CURATION_JSON).unwrap();
    assert!(json.get("_reviewed_by").is_some() && json.get("_reviewed_on").is_some(), "the place for a reviewer's name and date exists");
    // every set of two or more gateways that a language has in the snapshot is in the file (so rule C never falls back), and nothing else is
    let rel: serde_json::Value = serde_json::from_str(GATEWAY_RELATIONS_JSON).unwrap();
    let mut want: Vec<String> = rel["relations"]
        .as_object()
        .unwrap()
        .values()
        .filter_map(|v| {
            let mut g: Vec<&str> = v.as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
            g.sort_unstable();
            (g.len() > 1).then(|| g.join("+"))
        })
        .collect();
    want.sort();
    want.dedup();
    let have: Vec<String> = json["combinations"].as_object().unwrap().keys().cloned().collect();
    assert_eq!(have, want);
    assert_eq!(have.len(), 36);
    // the draft order is largest content first, and the numbers it came from are in the file
    let content = json["content"].as_object().unwrap();
    for (k, order) in json["combinations"].as_object().unwrap() {
        let o: Vec<(&str, u64)> = order.as_array().unwrap().iter().map(|g| (g.as_str().unwrap(), content[g.as_str().unwrap()].as_u64().unwrap())).collect();
        assert!(o.windows(2).all(|w| w[0].1 > w[1].1 || (w[0].1 == w[1].1 && w[0].0 < w[1].0)), "{k}: {o:?}");
    }
    assert_eq!(real().curated_gateways("x", &["pt", "pt-br"]), ["pt-br", "pt"]);
    assert_eq!(real().curated_gateways("x", &["ar", "arb"]), ["arb", "ar"]);
}

#[test]
fn the_snapshot_is_deterministic_to_read() {
    let a = with(GATEWAY_RELATIONS_JSON);
    let b = with(GATEWAY_RELATIONS_JSON);
    let langs = ["cds", "aoa", "abz", "ar", "es-419-x-foo"];
    for l in langs {
        assert_eq!(a.candidate_gateways(l), b.candidate_gateways(l));
        assert_eq!(a.candidate_gateways(l), real().candidate_gateways(l));
    }
}

#[test]
fn the_explicit_gateway_table_adds_nothing_to_any_chain_today() {
    // each member maps to itself, so a store with an empty table gives the same chain as the build's, for every language of the snapshot and every member
    let mut bare = Store::new(Catalog::english(EN_JSON).unwrap());
    bare.set_relations(GATEWAY_RELATIONS_JSON).unwrap();
    bare.set_curation(GATEWAY_CURATION_JSON).unwrap();
    let rel: serde_json::Value = serde_json::from_str(GATEWAY_RELATIONS_JSON).unwrap();
    let table: serde_json::Value = serde_json::from_str(GATEWAYS_JSON).unwrap();
    let mut langs: Vec<String> = rel["relations"].as_object().unwrap().keys().cloned().collect();
    langs.extend(table.as_object().unwrap().keys().filter(|k| !k.starts_with('_')).cloned());
    langs.extend(["en", "", "ar-x-anything", "es-419-x-foo", "pt-br-x-foo"].map(String::from));
    for l in &langs {
        assert_eq!(bare.chain(l), real().chain(l), "{l:?}");
    }
}
