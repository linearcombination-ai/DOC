//! The relation snapshot (`catalog/gateway_relations.json`, DOC's language API at a date): the reader, the order, the committed file's own invariants, and the
//! promise that nothing changes until a rule is passed: the default chain, lookup and labels of every language in the snapshot equal what a store without it gives.
//! No rule is chosen; the rules below belong to the tests only.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use doc_l10n::{no_relative_gateway, Catalog, Step, Store, EN_JSON, GATEWAYS_JSON, GATEWAY_RELATIONS_JSON};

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
fn the_default_chain_lookup_and_labels_are_what_they_were_before_the_snapshot_existed() {
    // a store with everything the build has except the relation snapshot
    let mut before = Store::new(Catalog::english(EN_JSON).unwrap());
    before.set_gateways(GATEWAYS_JSON).unwrap();
    let after = real();
    let json: serde_json::Value = serde_json::from_str(GATEWAY_RELATIONS_JSON).unwrap();
    let mut langs: Vec<String> = json["relations"].as_object().unwrap().keys().cloned().collect();
    langs.extend(["en", "", "es-419", "bg", "pt-br-x-nothing", "ur-deva"].map(String::from));
    for lang in &langs {
        assert_eq!(chain(&before, lang), chain(after, lang), "chain of {lang:?}");
        assert_eq!(after.chain(lang), after.chain_with(lang, &no_relative_gateway), "the default is the none rule: {lang:?}");
        // the STET label group, and one string, resolve as before (before has no translations, so compare with the same translations: use `after` with a rule that adds nothing)
        let a = after.labels(lang, &["stet_"]);
        let b = after.labels_with(lang, &["stet_"], &no_relative_gateway);
        assert_eq!((a.language(), a.step(), a.version()), (b.language(), b.step(), b.version()), "labels of {lang:?}");
        assert_eq!(after.lookup(lang, "stet_header").map(|(l, st, _)| (l, st)), after.lookup_with(lang, "stet_header", &no_relative_gateway).map(|(l, st, _)| (l, st)));
    }
}

#[test]
fn a_rule_is_the_only_way_a_relative_gateway_reaches_the_chain() {
    let s = real();
    let first = |_: &str, c: &[&str]| c.iter().take(1).map(|x| x.to_string()).collect::<Vec<_>>();
    let all = |_: &str, c: &[&str]| c.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let liar = |_: &str, _: &[&str]| vec!["zh".to_string(), "pt-br".to_string()];
    let with_rule = |l: &str, r: &dyn Fn(&str, &[&str]) -> Vec<String>| s.chain_with(l, r).into_iter().map(|(t, st)| format!("{t}:{st:?}")).collect::<Vec<_>>();
    // by default: exact, then English
    assert_eq!(chain(s, "abz"), ["abz:Exact", "en:English"]);
    assert_eq!(with_rule("abz", &first), ["abz:Exact", "id:Gateway", "en:English"]);
    // a language with two candidates: first, or all in order
    assert_eq!(with_rule("aoa", &first), ["aoa:Exact", "pt:Gateway", "en:English"]);
    assert_eq!(with_rule("aoa", &all), ["aoa:Exact", "pt:Gateway", "pt-br:Gateway", "en:English"]);
    // a rule cannot add what is not a candidate, and a language without candidates gets nothing
    // (a chosen gateway brings its parents, as the explicit table's gateway does: `pt-br`, then `pt`; `zh` is not a candidate of `aoa` and is dropped)
    assert_eq!(with_rule("aoa", &liar), ["aoa:Exact", "pt-br:Gateway", "pt:Gateway", "en:English"]);
    assert_eq!(with_rule("zz", &all), ["zz:Exact", "en:English"]);
    // the chain ends with English whatever the rule does, and English asked for stays alone
    assert_eq!(with_rule("en", &all), ["en:Exact"]);
    assert_eq!(s.chain_with("cds", &all).last().map(|(t, st)| (t.as_str(), *st)), Some(("en", Step::English)));
    // labels: `abz` has no label set of its own; through its gateway `id` (approved, STET) it gets id's set when a rule allows it
    assert_eq!(s.labels("abz", &["stet_"]).language(), "en");
    let l = s.labels_with("abz", &["stet_"], &first);
    assert_eq!((l.language(), l.step()), ("id", Step::Gateway));
    // `aoa` has `pt` (no set) then `pt-br` (approved): "all in order" reaches pt-br, "first" does not
    assert_eq!(s.labels_with("aoa", &["stet_"], &first).language(), "en");
    assert_eq!(s.labels_with("aoa", &["stet_"], &all).language(), "pt-br");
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
