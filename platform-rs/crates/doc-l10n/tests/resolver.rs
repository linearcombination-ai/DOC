//! The gateway-language resolver (`resolve_gateway`, the captain's rule of 2026-12-05): the data files, the rule on small cases, the outcomes over the whole relation snapshot
//! (the gateway scout's table, section 2.4), and the label chain that uses it **only** under the approval switch `draft` (`required` is rule C exactly as before).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};

use doc_l10n::{resolve_gateway, shipped_store, Approval, Exception, GatewaySet, Group, Labeler, Resolved, Step, Store, GATEWAY_ALIASES_JSON, GATEWAY_EXCEPTIONS_JSON, GATEWAY_FLAGS_JSON, GATEWAY_RELATIONS_JSON};

const CONTENT_JSON: &str = include_str!("fixtures/gateway_flags/primary_content_languages.json");

fn set() -> GatewaySet {
    GatewaySet::parse(GATEWAY_FLAGS_JSON, GATEWAY_ALIASES_JSON, GATEWAY_EXCEPTIONS_JSON).unwrap()
}

fn relations() -> BTreeMap<String, Vec<String>> {
    let v: serde_json::Value = serde_json::from_str(GATEWAY_RELATIONS_JSON).unwrap();
    v["relations"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_array().unwrap().iter().map(|g| g.as_str().unwrap().to_string()).collect())).collect()
}

fn content_languages() -> BTreeSet<String> {
    let v: serde_json::Value = serde_json::from_str(CONTENT_JSON).unwrap();
    assert_eq!(v["_count"].as_u64().unwrap() as usize, v["languages"].as_array().unwrap().len());
    v["languages"].as_array().unwrap().iter().map(|l| l.as_str().unwrap().to_string()).collect()
}

/// The resolver without the exceptions table (a set whose exceptions file is empty).
fn without_exceptions() -> GatewaySet {
    GatewaySet::parse(GATEWAY_FLAGS_JSON, GATEWAY_ALIASES_JSON, r#"{"_status":"x","_owner":"","exceptions":{}}"#).unwrap()
}

/// The same, with no aliases either: the plain walk over the flagged set.
fn plain() -> GatewaySet {
    GatewaySet::parse(GATEWAY_FLAGS_JSON, r#"{"aliases":{}}"#, r#"{"_status":"x","_owner":"","exceptions":{}}"#).unwrap()
}

fn mini(flags: &[&str], aliases: &str, exceptions: &str) -> Result<GatewaySet, doc_l10n::L10nError> {
    let body: Vec<String> = flags.iter().map(|f| format!("\"{f}\":{{}}")).collect();
    GatewaySet::parse(&format!(r#"{{"_date":"d","_flagged":{},"flags":{{{}}}}}"#, flags.len(), body.join(",")), aliases, exceptions)
}

// ---------------------------------------------------------------- the data files

#[test]
fn the_set_is_the_api_flag_of_2026_12_05_and_dutch_with_english_the_source() {
    let s = set();
    assert_eq!((s.flagged(), s.date()), (37, "2026-12-05"));
    assert_eq!(s.added().collect::<Vec<_>>(), ["nl"], "Dutch, added by the captain on 2026-12-05; the API does not flag it");
    assert_eq!(s.members().count(), 38, "37 flagged + nl");
    assert!(s.contains("en") && s.contains("EN"));
    assert_eq!(s.targets().count(), 37, "the languages to draft are the members other than English (36 flagged + nl; nl already has label files, so nothing new is drafted for it)");
    assert!(!s.targets().any(|t| t == "en"));
    // a few of the flagged ones, and a few that DOC's own list has but the API does not flag
    for yes in ["am", "arb", "ceb", "es-419", "fr", "ha", "ilo", "my", "nl", "plt", "pmy", "pt-br", "ru", "sw", "tl", "tpi", "ur", "ur-deva", "zh"] {
        assert!(s.contains(yes), "{yes} is in the set");
    }
    for no in ["pt", "es", "ar", "ms", "zlm", "bi", "bg", "swh", "swc", "id-x-dcv", "cmn", "mg", "npi", "fil"] {
        assert!(!s.contains(no), "{no} is not in the set");
    }
    // the file's own header agrees with its data (the python test holds the file equal to what the saved responses give)
    let v: serde_json::Value = serde_json::from_str(GATEWAY_FLAGS_JSON).unwrap();
    assert_eq!(v["_flagged"], 37);
    assert_eq!(v["flags"].as_object().unwrap().len(), 37);
    assert!(v["flags"].get("nl").is_none(), "nl is not an API flag: it is in the set through `members_added`");
}

#[test]
fn the_alias_table_is_the_captains_ten_and_the_exceptions_are_an_unreviewed_draft_with_no_owner() {
    let s = set();
    let aliases: Vec<(&str, &str)> = s.aliases().iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    assert_eq!(
        aliases,
        [("ar", "arb"), ("cmn", "zh"), ("es", "es-419"), ("fil", "tl"), ("id-x-dcv", "id"), ("mg", "plt"), ("npi", "ne"), ("pt", "pt-br"), ("swc", "sw"), ("swh", "sw")],
        "pt->pt-br, es->es-419, ar->arb, swh and swc->sw, id-x-dcv->id, cmn->zh, mg->plt, npi->ne, fil->tl"
    );
    for unmapped in ["ms", "zlm", "bi", "bem", "bg", "abs"] {
        assert_eq!(s.alias(unmapped), unmapped, "{unmapped} stays unmapped (captain)");
    }
    assert_eq!(s.exceptions_review(), ("UNREVIEWED DRAFT", ""), "marked as an unreviewed draft curation, the owner field left empty");
    let e = s.exceptions();
    assert_eq!(e["bnm"], Exception::Gateway("fr".to_string()));
    for none in ["dz", "kls", "mve"] {
        assert_eq!(e[none], Exception::None, "{none}");
    }
    let romani: Vec<&String> = e.keys().filter(|k| k.starts_with("rmn-")).collect();
    assert_eq!(romani.len(), 14, "the Romani varieties that name only Bulgarian");
    assert!(romani.iter().all(|k| e[*k] == Exception::None));
    assert_eq!(e.len(), 4 + 14);
}

#[test]
fn a_set_with_a_mistake_in_a_table_is_refused() {
    let ok_flags = ["en", "fr", "pt-br"];
    assert!(mini(&ok_flags, r#"{"aliases":{"pt":"pt-br"}}"#, r#"{"_status":"x","_owner":"","exceptions":{"bnm":"fr","dz":"none"}}"#).is_ok());
    for (what, aliases, exceptions) in [
        ("an alias to a language that is not in the set", r#"{"aliases":{"pt":"pt"}}"#, r#"{"_status":"x","_owner":"","exceptions":{}}"#),
        ("an alias from a member of the set", r#"{"aliases":{"fr":"pt-br"}}"#, r#"{"_status":"x","_owner":"","exceptions":{}}"#),
        ("an alias to itself", r#"{"aliases":{"zz":"zz"}}"#, r#"{"_status":"x","_owner":"","exceptions":{}}"#),
        ("an alias that is not a string", r#"{"aliases":{"pt":3}}"#, r#"{"_status":"x","_owner":"","exceptions":{}}"#),
        ("an exception naming a language that is not in the set", r#"{"aliases":{}}"#, r#"{"_status":"x","_owner":"","exceptions":{"bnm":"de"}}"#),
        ("an exception with no status", r#"{"aliases":{}}"#, r#"{"_owner":"","exceptions":{}}"#),
        ("an exception file with no owner field", r#"{"aliases":{}}"#, r#"{"_status":"x","exceptions":{}}"#),
        ("an exception listed twice (case folded)", r#"{"aliases":{}}"#, r#"{"_status":"x","_owner":"","exceptions":{"bnm":"fr","BNM":"none"}}"#),
        ("no aliases object", r#"{}"#, r#"{"_status":"x","_owner":"","exceptions":{}}"#),
    ] {
        assert!(mini(&ok_flags, aliases, exceptions).is_err(), "{what} must be refused");
    }
    // a flag file whose header is not its data, or that flags nothing
    assert!(GatewaySet::parse(r#"{"_date":"d","_flagged":2,"flags":{"en":{}}}"#, r#"{"aliases":{}}"#, r#"{"_status":"x","_owner":"","exceptions":{}}"#).is_err());
    assert!(GatewaySet::parse(r#"{"_date":"d","_flagged":0,"flags":{}}"#, r#"{"aliases":{}}"#, r#"{"_status":"x","_owner":"","exceptions":{}}"#).is_err());
    assert!(GatewaySet::parse("[]", r#"{"aliases":{}}"#, r#"{"_status":"x","_owner":"","exceptions":{}}"#).is_err());
}

#[test]
fn members_added_and_heart_aliases_are_checked() {
    let flags = ["en", "fr", "pt-br"];
    let ex = r#"{"_status":"x","_owner":"","exceptions":{}}"#;
    let ok = mini(&flags, r#"{"members_added":{"nl":"why"},"heart_aliases":["pt"],"aliases":{"pt":"pt-br"}}"#, ex).unwrap();
    assert_eq!((ok.flagged(), ok.members().count(), ok.added().collect::<Vec<_>>(), ok.heart_aliases().collect::<Vec<_>>()), (3, 4, vec!["nl"], vec!["pt"]));
    for (what, aliases) in [
        ("an added member the API already flags", r#"{"members_added":{"fr":"why"},"aliases":{}}"#),
        ("members_added that is not an object", r#"{"members_added":["nl"],"aliases":{}}"#),
        ("a reason that is not a string", r#"{"members_added":{"nl":3},"aliases":{}}"#),
        ("a heart alias with no alias", r#"{"heart_aliases":["es"],"aliases":{"pt":"pt-br"}}"#),
        ("heart_aliases that is not an array", r#"{"heart_aliases":"pt","aliases":{"pt":"pt-br"}}"#),
        ("an alias that starts at an added member", r#"{"members_added":{"nl":"why"},"aliases":{"nl":"fr"}}"#),
    ] {
        assert!(mini(&flags, aliases, ex).is_err(), "{what} must be refused");
    }
}

// ---------------------------------------------------------------- the rule, on small cases

#[test]
fn a_heart_language_that_is_itself_pt_es_or_ar_reads_the_alias_target_and_dutch_is_a_gateway() {
    let s = set();
    assert_eq!(s.heart_aliases().collect::<Vec<_>>(), ["ar", "es", "pt"]);
    // the language itself, whatever its own relations say (pt names en and others in the data), and its dialect tags
    assert_eq!(resolve_gateway("pt", &["en"], &s), Resolved::SelfAlias { heart: "pt".into(), gateway: "pt-br".into() });
    assert_eq!(resolve_gateway("es", &[], &s).gateway(), Some("es-419"));
    assert_eq!(resolve_gateway("AR", &["en", "fr"], &s), Resolved::SelfAlias { heart: "ar".into(), gateway: "arb".into() });
    assert_eq!(resolve_gateway("es-ES", &["fr"], &s).gateway(), Some("es-419"));
    assert_eq!(resolve_gateway("pt-PT", &[], &s).gateway(), Some("pt-br"));
    // an exception still wins; a member of the set is never read as its parent (es-419 is a member, `es` is not)
    assert_eq!(resolve_gateway("es-419", &["en"], &s).gateway(), Some("en"));
    // only those three: Filipino, Swahili (swh) and the others are aliases of relations only
    assert_eq!(resolve_gateway("fil", &["en"], &s).gateway(), Some("en"));
    assert_eq!(resolve_gateway("swh", &["en"], &s).gateway(), Some("en"));
    // Dutch is in the set: a heart language that names only nl reads nl
    assert_eq!(resolve_gateway("srn", &["nl"], &s), Resolved::Relation { relation: "nl".into(), gateway: "nl".into() });
    assert_eq!(resolve_gateway("srn", &["nl"], &plain()).gateway(), None, "without the added member (the API's flags alone) nl was no gateway");
}

#[test]
fn the_first_relation_is_the_first_in_ascending_code_order_that_is_in_the_set() {
    let s = set();
    // the API's order does not matter: the codes are put in ascending order here (sjp: hi, bn in the flat table; bn, hi when asked nested)
    assert_eq!(resolve_gateway("sjp", &["hi", "bn"], &s), Resolved::Relation { relation: "bn".into(), gateway: "bn".into() });
    assert_eq!(resolve_gateway("sjp", &["bn", "hi"], &s), Resolved::Relation { relation: "bn".into(), gateway: "bn".into() });
    // Bajjika: ne, hi -> hi
    assert_eq!(resolve_gateway("vjk", &["ne", "hi"], &s).gateway(), Some("hi"));
    // aliases: `pt` comes first and is read as pt-br; `ar` as arb; the relation is kept as the data names it
    assert_eq!(resolve_gateway("aoa", &["pt-br", "pt"], &s), Resolved::Relation { relation: "pt".into(), gateway: "pt-br".into() });
    assert_eq!(resolve_gateway("aao", &["arb", "ar"], &s), Resolved::Relation { relation: "ar".into(), gateway: "arb".into() });
    assert_eq!(resolve_gateway("x", &["swc", "sw"], &s).gateway(), Some("sw"));
    assert_eq!(resolve_gateway("x", &["id-x-dcv", "id"], &s).gateway(), Some("id"));
    assert_eq!(resolve_gateway("x", &["mg", "plt"], &s).gateway(), Some("plt"));
    // a relation that is not in the set is skipped for the next one that is (sn is not flagged, en is)
    assert_eq!(resolve_gateway("kck-x-pfumbi", &["sn", "en"], &s), Resolved::Relation { relation: "en".into(), gateway: "en".into() });
    assert_eq!(resolve_gateway("kck-x-pfumbi", &["sn", "en"], &s).gateway(), Some("en"), "English is an answer; the caller reads it as English");
    // case and underscore of the codes
    assert_eq!(resolve_gateway("X_Y", &["PT"], &s).gateway(), Some("pt-br"));
}

#[test]
fn no_relation_and_no_relation_in_the_set_are_no_gateway() {
    let s = set();
    assert_eq!(resolve_gateway("zz", &[], &s), Resolved::NoRelation);
    assert_eq!(resolve_gateway("zz", &[], &s).gateway(), None);
    // Malay, Bislama, Bemba, Bulgarian and Ambonese Malay stay unmapped (captain): their heart languages stay English
    for g in ["ms", "zlm", "bi", "bem", "bg", "abs"] {
        assert_eq!(resolve_gateway("zz", &[g], &s), Resolved::NotInSet, "{g}");
    }
    assert_eq!(resolve_gateway("zz", &["ms", "zlm"], &s), Resolved::NotInSet);
}

#[test]
fn an_exception_wins_over_the_data_and_a_dialect_reads_its_languages_entry() {
    let s = set();
    // Batanga: es first in the data (-> es-419), fr by the reviewer's table
    assert_eq!(resolve_gateway("bnm", &["es", "fr"], &s), Resolved::Exception { key: "bnm".into(), gateway: Some("fr".into()) });
    assert_eq!(resolve_gateway("bnm", &["es", "fr"], &without_exceptions()), Resolved::Relation { relation: "es".into(), gateway: "es-419".into() });
    // "none": Dzongkha would read Nepali, Kalasha and Marwari (Pakistan) Urdu
    for (h, g) in [("dz", "ne"), ("kls", "ur"), ("mve", "ur")] {
        assert_eq!(resolve_gateway(h, &[g], &s), Resolved::Exception { key: h.into(), gateway: None });
        assert_eq!(resolve_gateway(h, &[g], &s).gateway(), None);
        assert_eq!(resolve_gateway(h, &[g], &without_exceptions()).gateway(), Some(g));
    }
    // a dialect tag with no entry of its own reads its language's (as every lookup here does); case does not matter
    assert_eq!(resolve_gateway("dz-x-somedialect", &["ne"], &s), Resolved::Exception { key: "dz".into(), gateway: None });
    assert_eq!(resolve_gateway("DZ", &["ne"], &s).gateway(), None);
    // an exception applies even when the data has no relation
    assert_eq!(resolve_gateway("bnm", &[], &s).gateway(), Some("fr"));
}

// ---------------------------------------------------------------- the whole snapshot

fn counts(heart: impl Iterator<Item = String>, set: &GatewaySet, rel: &BTreeMap<String, Vec<String>>) -> BTreeMap<&'static str, usize> {
    // the drafting targets of the first round's plan, the table the gateway scout counted (the right-to-left ones and Chinese were left out then; Chinese has drafts since batch 4a, and stays in this historic count so the pinned numbers below are still the scout's); nl is counted on its own line: it has label files already
    let draft_set: BTreeSet<&str> = set.targets().filter(|t| !matches!(*t, "arb" | "fa" | "ur" | "zh")).collect();
    let mut c = BTreeMap::new();
    for h in heart {
        let candidates: Vec<&str> = rel.get(&h).map(|v| v.iter().map(String::as_str).collect()).unwrap_or_default();
        let bucket = match resolve_gateway(&h, &candidates, set) {
            Resolved::NoRelation => "no relation",
            Resolved::NotInSet => "no gateway of the set",
            Resolved::Exception { gateway: None, .. } => "exception: none",
            Resolved::SelfAlias { .. } => "itself pt, es or ar",
            r => match r.gateway() {
                Some("en") => "English",
                Some("nl") => "Dutch (labels exist)",
                Some(g) if draft_set.contains(g) => "a language to draft",
                _ => "waiting (right to left or Chinese)",
            },
        };
        *c.entry(bucket).or_insert(0) += 1;
    }
    c
}

#[test]
fn over_the_snapshot_the_plain_walk_gives_the_scouts_table_exactly() {
    // the gateway scout's report, section 2.4, third column ("Walk: first listed that is in the flag set"), for the 995 heart languages (not flagged) with Primary content:
    // 740 in the draft set, 183 English, 37 waiting, 26 no gateway of the set, 9 no relation at all. The scout counted in the API's flat order and this rule takes ascending code order;
    // the buckets are the same for Primary content because no language has two relations in the set that fall in different buckets (a test below says so for the whole snapshot)
    let (s, rel) = (plain(), relations());
    let heart: Vec<String> = content_languages().into_iter().filter(|l| !s.contains(l)).collect();
    assert_eq!(heart.len(), 995, "1,031 languages with Primary content, 36 of the 37 flagged ones among them");
    let c = counts(heart.into_iter(), &s, &rel);
    assert_eq!(
        c,
        BTreeMap::from([("a language to draft", 740), ("English", 183), ("waiting (right to left or Chinese)", 37), ("no gateway of the set", 26), ("no relation", 9)]),
        "the scout's table, section 2.4"
    );
}

#[test]
fn with_the_aliases_the_26_with_no_gateway_shrink_to_17_and_the_exceptions_move_nine_more() {
    let rel = relations();
    let heart = |s: &GatewaySet| content_languages().into_iter().filter(|l| !s.contains(l)).collect::<Vec<_>>();
    // the scout (section 2.4, last paragraph): "with the alias table the 26 shrink to 17"
    let s = without_exceptions();
    let c = counts(heart(&s).into_iter(), &s, &rel);
    assert_eq!(c["no gateway of the set"], 17, "{c:?}");
    assert_eq!(c.values().sum::<usize>(), 994);
    assert_eq!((c["a language to draft"], c["English"], c["waiting (right to left or Chinese)"], c["no relation"]), (747, 182, 39, 9), "the nine that found a gateway: 7 in the draft set, 2 waiting; English is 182 because nl, which named en, is now a member of the set and no longer a heart language");
    // with the reviewer's draft exceptions: Dzongkha leaves the draft set (ne -> none), Kalasha and Marwari leave the waiting languages (ur -> none), and the six Romani varieties
    // with content, which name Bulgarian, are now an exception rather than "no gateway of the set": 746 + 182 + 37 + 11 + 9 + 9 = 994 (995 before nl joined the set; no language with Primary content names only nl, so only nl itself, English, leaves the count)
    let s = set();
    let c = counts(heart(&s).into_iter(), &s, &rel);
    assert_eq!(
        c,
        BTreeMap::from([("a language to draft", 746), ("English", 182), ("waiting (right to left or Chinese)", 37), ("no gateway of the set", 11), ("exception: none", 9), ("no relation", 9)]),
        "{c:?}"
    );
}

#[test]
fn over_all_8641_dependents_the_outcomes_are_these_and_a_refresh_that_moves_them_shows_here() {
    // not only the languages with content: every dependent of the snapshot that is not itself flagged (8,605 of 8,641; 36 flagged ones name a gateway too, `en` mostly)
    let (s, rel) = (set(), relations());
    assert_eq!(rel.len(), 8641);
    let heart: Vec<String> = rel.keys().filter(|l| !s.contains(l)).cloned().collect();
    assert_eq!(heart.len(), 8604);
    let c = counts(heart.into_iter(), &s, &rel);
    assert_eq!(
        c,
        BTreeMap::from([("a language to draft", 5690), ("English", 1738), ("waiting (right to left or Chinese)", 719), ("no gateway of the set", 414), ("exception: none", 17), ("Dutch (labels exist)", 25), ("itself pt, es or ar", 1)]),
        "{c:?}"
    );
    // against 2026-12-05 before the captain's four calls (5,691 / 1,739 / 719 / 439 / 17): the 25 that name only nl moved from "no gateway of the set" to Dutch (439 to 414); nl itself left the
    // heart languages (English 1,739 to 1,738: it named en); one language that is itself pt, es or ar reads its alias target directly (a language to draft, 5,691 to 5,690)
    // every dependent has a relation, so there is no `no relation` here; the 160 languages with no row at all are the ones the API does not list as dependents
    assert!(!c.contains_key("no relation"));
}

#[test]
fn the_order_never_decides_between_buckets_in_the_snapshot_except_where_the_data_has_two_gateways_of_the_set() {
    // the scout found that the API's flat order and ascending order differ for 21 languages with several gateways; for the outcome of the rule they matter only when two relations
    // are both in the set after the aliases. List those (the reviewer's attention, and the reason the order is written into the code).
    let (s, rel) = (set(), relations());
    let mut both: Vec<(String, Vec<String>)> = Vec::new();
    for (h, rs) in &rel {
        let in_set: BTreeSet<String> = rs.iter().map(|r| s.alias(r)).filter(|g| s.contains(g)).collect();
        if in_set.len() > 1 {
            both.push((h.clone(), in_set.into_iter().collect()));
        }
    }
    let of = |h: &str| both.iter().find(|(k, _)| k == h).map(|(_, v)| v.clone());
    assert_eq!(of("sjp"), Some(vec!["bn".to_string(), "hi".to_string()]), "Surjapuri: ascending order reads Bengali, the API's flat order Hindi");
    assert_eq!(of("vjk"), Some(vec!["hi".to_string(), "ne".to_string()]));
    // Wakde: id and pmy are both flagged; pmy itself names id
    assert_eq!(of("wkd"), Some(vec!["id".to_string(), "pmy".to_string()]));
    assert!(both.len() >= 5, "{both:?}");
    assert!(both.iter().all(|(_, v)| v.len() == 2), "{both:?}");
}

// ---------------------------------------------------------------- the label chain

fn store(approval: Approval) -> Store {
    shipped_store(approval)
}

#[test]
fn the_shipped_store_has_the_set_and_its_tables() {
    for approval in [Approval::Required, Approval::Draft] {
        let st = store(approval);
        let gs = st.gateway_set().expect("the flag snapshot, the aliases and the exceptions are read");
        assert_eq!(gs.flagged(), 37);
        assert_eq!(st.resolve_gateway("bnm").unwrap().gateway(), Some("fr"));
    }
}

#[test]
fn under_required_the_chain_is_rule_c_for_every_language_of_the_snapshot_and_under_draft_it_is_the_resolvers() {
    let required = store(Approval::Required);
    let draft = store(Approval::Draft);
    let rel = relations();
    let mut moved = 0usize;
    for lang in rel.keys() {
        // required: the default chain is rule C, exactly (the explicit rule C chain is the very function the default used before)
        let c = required.chain_with(lang, &|l, c| required.curated_gateways(l, c));
        assert_eq!(required.chain(lang), c, "{lang}: required keeps rule C");
        // draft: the resolver's single gateway replaces the relative gateways of rule C; everything before it (exact tag, parents, the table's gateway) is the same
        let d = draft.chain(lang);
        let want_related: Vec<String> = match draft.resolve_gateway(lang).unwrap().gateway() {
            Some(g) if g != "en" => vec![g.to_string()],
            _ => vec![],
        };
        let related: Vec<&String> = d.iter().filter(|(_, step)| *step == Step::Gateway).map(|(t, _)| t).collect();
        let table_gateway: Vec<String> = no_relative(&draft, lang);
        for r in &want_related {
            assert!(d.iter().any(|(t, _)| t == r), "{lang}: the resolver's gateway {r} is a step of {d:?} (a step the tag already has as its own is not repeated)");
        }
        // a gateway brings its parents (pt-br: pt), as in every chain
        let mut allowed: Vec<String> = table_gateway.clone();
        for g in &want_related {
            let mut c = Some(g.clone());
            while let Some(x) = c {
                allowed.push(x.clone());
                c = doc_l10n::parent(&x);
            }
        }
        assert!(related.iter().all(|t| allowed.contains(t)), "{lang}: no other relative gateway under draft: {d:?}");
        assert_eq!(d.last().unwrap(), &("en".to_string(), Step::English));
        if d != c {
            moved += 1;
        }
    }
    assert!(moved > 500, "the resolver changes the draft chain of many languages: {moved}");
}

/// The gateways of the explicit table (`gateways.json`) for `lang` under no rule: the part of the chain both rules share.
fn no_relative(st: &Store, lang: &str) -> Vec<String> {
    st.chain_with(lang, &doc_l10n::no_relative_gateway).into_iter().filter(|(_, s)| *s == Step::Gateway).map(|(t, _)| t).collect()
}

#[test]
fn under_draft_a_heart_language_reads_its_resolved_gateways_words_and_under_required_it_does_not() {
    let draft = Labeler::with_store(store(Approval::Draft));
    let required = Labeler::with_store(store(Approval::Required));
    // (heart, gateway read): Batanga reads French by the exception (Spanish by the data), Galician es->es-419, Bajjika hi (ne is second), Wakde id (pmy second), Moile id, Angolar pt-br (pt is its first relation, read as pt-br), Abkhaz ru (drafted in batch 3)
    for (heart, gateway) in [("bnm", "fr"), ("gl", "es-419"), ("vjk", "hi"), ("wkd", "id"), ("had-x-moile", "id"), ("aoa", "pt-br"), ("ab", "ru")] {
        let set = draft.resolve(Group::Doc, heart);
        assert_eq!((set.language.as_str(), set.step, set.draft), (gateway, Step::Gateway, true), "{heart}");
        assert!(!set.messages.is_empty());
        assert!(required.resolve(Group::Doc, heart).is_english(), "{heart}: nothing is read under required");
    }
    // Dzongkha (exception: none) and the Pakistani Urdu-script languages stay English; so do languages whose first relation is in the set but has no drafts yet
    // (Kalasha and Maiwa read Urdu `ur`, which no batch has drafted: batch 3 drafted `ur-deva`, the Devanagari script, which is not `ur`; Angolar read Portuguese, now `pt-br`, and Abkhaz
    // read Russian, now `ru`)
    for heart in ["dz", "kls", "mve", "ms", "zlm"] {
        let set = draft.resolve(Group::Doc, heart);
        assert!(set.is_english(), "{heart}: {set:?}");
    }
    // the relation of a language in the set is not read as a heart language's: `fr` is `fr`, exact
    let fr = draft.resolve(Group::Doc, "fr");
    assert_eq!((fr.language.as_str(), fr.step), ("fr", Step::Exact));
}
