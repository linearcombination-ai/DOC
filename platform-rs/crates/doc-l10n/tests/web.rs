//! The web catalogs (`catalog/web/<area>/`): the files are well formed, the code of the frontends and the catalog agree, and the gate (approved text first, drafts
//! only under the draft switch, the hash of the English text, the placeholders) is the one of the documents.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use doc_l10n::{resource_type_name, source_hash, web_drafts, Approval, Arg, Message, WebStore, EN_JSON, RESOURCE_TYPE_CODES, WEB_AREAS, WEB_EN};

/// The languages that have web drafts: read from the directories (`build.rs` carries the same list), so a batch of languages adds files only. Every area must hold the same set.
fn draft_languages() -> Vec<String> {
    let mut per_area: Vec<(String, Vec<String>)> = Vec::new();
    for area in WEB_AREAS {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("catalog/web").join(area).join("draft");
        let mut langs: Vec<String> = fs::read_dir(&dir).unwrap().flatten().filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".json").filter(|s| !s.ends_with(".states")).map(str::to_string)).collect();
        langs.sort();
        per_area.push((area.to_string(), langs));
    }
    for (area, langs) in &per_area {
        assert_eq!(langs, &per_area[0].1, "{area}: the same languages as {}", per_area[0].0);
    }
    per_area.remove(0).1
}

fn flat(json: &str) -> BTreeMap<String, String> {
    serde_json::from_str(json).expect("a flat JSON object of strings")
}

fn english() -> BTreeMap<String, String> {
    let mut all = BTreeMap::new();
    for (area, json) in WEB_EN {
        for (id, text) in flat(json) {
            assert!(id.starts_with(&format!("{area}_")), "`{id}` is in the area `{area}` and must start with `{area}_`");
            assert!(all.insert(id.clone(), text).is_none(), "`{id}` is in two areas");
        }
    }
    all
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

#[test]
fn the_english_files_are_snake_case_parse_and_do_not_collide_with_the_document_ids() {
    assert_eq!(WEB_EN.map(|(a, _)| a), WEB_AREAS, "WEB_EN and WEB_AREAS name the same areas in the same order");
    let en = english();
    assert!(en.len() >= 80, "the web English catalog is not empty: {}", en.len());
    let doc = flat(EN_JSON);
    for (id, text) in &en {
        let parts: Vec<&str> = id.split('_').collect();
        assert!(parts.len() >= 2 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())) && parts[0].chars().all(|c| c.is_ascii_lowercase()), "`{id}` is not snake_case");
        Message::new(text.clone()).check().unwrap_or_else(|e| panic!("`{id}` does not parse: {e}"));
        assert!(!doc.contains_key(id), "`{id}` is also a document id");
    }
}

#[test]
fn the_build_carries_every_area_directory_and_every_drafted_language_of_the_directories() {
    // `build.rs` lists the areas and the drafts from `catalog/web`: what it carries is what the directories hold
    let mut dirs: Vec<String> = fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("catalog/web")).unwrap().flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().to_string()).collect();
    dirs.sort();
    let mut carried: Vec<String> = WEB_AREAS.iter().map(|a| a.to_string()).collect();
    carried.sort();
    assert_eq!(carried, dirs, "the areas the build carries are the directories under catalog/web");
    let mut langs: Vec<&str> = web_drafts().into_iter().map(|(_, l, _, _)| l).collect();
    langs.sort_unstable();
    langs.dedup();
    assert_eq!(langs, draft_languages().iter().map(String::as_str).collect::<Vec<_>>(), "the build carries the languages the draft directories hold");
    assert_eq!(web_drafts().len(), langs.len() * WEB_AREAS.len(), "one entry per language and area");
}

#[test]
fn every_draft_is_readable_under_the_draft_switch_and_nothing_is_read_under_required() {
    let en = english();
    let draft = WebStore::new(Approval::Draft);
    let required = WebStore::new(Approval::Required);
    let drafted = draft_languages();
    assert!(drafted.len() >= 6, "the six languages of the first round are still there: {drafted:?}");
    for lang in &drafted {
        let lang = lang.as_str();
        let served = draft.served(lang);
        let missing: Vec<&String> = en.keys().filter(|id| !served.messages.contains_key(*id)).collect();
        assert!(missing.is_empty(), "{lang}: not readable as a draft (stale hash, bad placeholders or missing): {missing:?}");
        assert_eq!(served.language, lang);
        assert_eq!(served.approval, "draft");
        let none = required.served(lang);
        assert!(none.messages.is_empty(), "{lang}: a draft was served under `required`");
        assert_eq!(none.language, "en");
        assert_eq!(none.approval, "required");
    }
    // the picker: English alone under `required`; English and every drafted language under `draft`, each with its own name
    let names: Vec<(String, String)> = draft.languages().into_iter().map(|l| (l.code, l.name)).collect();
    let mut codes: Vec<&str> = names.iter().map(|(c, _)| c.as_str()).collect();
    assert_eq!(codes[0], "en");
    codes.sort_unstable();
    let mut want: Vec<&str> = std::iter::once("en").chain(drafted.iter().map(String::as_str)).collect();
    want.sort_unstable();
    assert_eq!(codes, want, "English and every drafted language is offered");
    assert_eq!(names[0].1, "English");
    assert!(names.iter().all(|(_, n)| !n.is_empty()));
    assert_eq!(required.languages().len(), 1);
}

#[test]
fn the_draft_files_are_all_draft_with_the_english_hash_and_the_english_placeholders() {
    let en = english();
    let mut count = 0;
    for (area, lang, messages, states) in web_drafts() {
        let (messages, states): (BTreeMap<String, String>, serde_json::Value) = (flat(messages), serde_json::from_str(states).unwrap());
        assert_eq!(messages.len(), states.as_object().unwrap().len(), "{area}/{lang}: a states entry for every message and no other");
        for (id, text) in &messages {
            let english = en.get(id).unwrap_or_else(|| panic!("{area}/{lang}: `{id}` is not an English id"));
            assert!(id.starts_with(&format!("{area}_")), "{area}/{lang}: `{id}` is in the wrong area file");
            let entry = &states[id];
            assert_eq!(entry["state"], "draft", "{area}/{lang}: `{id}` must be a draft, never approved");
            assert_eq!(entry["en"], source_hash(english).as_str(), "{area}/{lang}: `{id}` was drafted from other English text than the source has");
            let (a, b) = (Message::new(text.clone()), Message::new(english.clone()));
            a.check().unwrap_or_else(|e| panic!("{area}/{lang}: `{id}` does not parse: {e}"));
            let (mut pa, mut pb) = (a.placeholders().unwrap(), b.placeholders().unwrap());
            pa.sort();
            pb.sort();
            assert_eq!(pa, pb, "{area}/{lang}: `{id}` must use the English placeholders");
            count += 1;
        }
        // an area's draft has every id of that area
        let area_ids: BTreeSet<&String> = en.keys().filter(|i| i.starts_with(&format!("{area}_"))).collect();
        assert_eq!(messages.keys().collect::<BTreeSet<_>>(), area_ids, "{area}/{lang}: the draft covers every id of the area");
    }
    assert_eq!(count, en.len() * draft_languages().len());
    // every area has the same draft files, and no approved web file (nothing is approved yet)
    for area in WEB_AREAS {
        let dir = root().join("crates/doc-l10n/catalog/web").join(area);
        let mut files: Vec<String> = fs::read_dir(dir.join("draft")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| !n.ends_with(".states.json")).collect();
        files.sort();
        // file names sort by bytes ("ur-deva.json" before "ur.json": `-` is before `.`), the languages by tag
        let mut want: Vec<String> = draft_languages().iter().map(|l| format!("{l}.json")).collect();
        want.sort();
        assert_eq!(files, want, "{area}: the draft files");
        let approved: Vec<String> = fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n != "en.json" && n != "draft").collect();
        assert!(approved.is_empty(), "{area}: approved web files are not wired into the build yet: {approved:?}");
    }
}

// ---------------------------------------------------------------- the gate, on fixtures

const FX_EN: &str = r#"{"x_a":"Back","x_b":"{n, plural, one {# item} other {# items}} selected","x_c":"Hello {name}","common_language_name":"English"}"#;

fn fixture(approved: &[(&str, &str, &str)], drafts: &[(&str, &str, &str)], approval: Approval) -> WebStore {
    let a: Vec<(&str, &str, &str, &str)> = approved.iter().map(|(l, m, s)| ("x", *l, *m, *s)).collect();
    let d: Vec<(&str, &str, &str, &str)> = drafts.iter().map(|(l, m, s)| ("x", *l, *m, *s)).collect();
    WebStore::from_parts(&[("x", FX_EN)], &a, &d, approval)
}

fn h(id: &str) -> String {
    source_hash(&flat(FX_EN)[id])
}

fn states(state: &str, ids: &[&str]) -> String {
    let entries: Vec<String> = ids.iter().map(|i| format!("\"{i}\":{{\"state\":\"{state}\",\"en\":\"{}\"}}", h(i))).collect();
    format!("{{{}}}", entries.join(","))
}

#[test]
fn a_page_is_served_per_string_and_approved_text_wins_over_a_draft() {
    let approved = r#"{"x_a":"Retour approuvé","common_language_name":"Français"}"#;
    let draft = r#"{"x_a":"Retour brouillon","x_c":"Bonjour {name}","common_language_name":"Français (brouillon)"}"#;
    let (sa, sd) = (states("approved", &["x_a", "common_language_name"]), states("draft", &["x_a", "x_c", "common_language_name"]));
    let draft_store = fixture(&[("fr", approved, &sa)], &[("fr", draft, &sd)], Approval::Draft);
    let served = draft_store.served("fr");
    assert_eq!(served.messages["x_a"], "Retour approuvé", "approved text wins");
    assert_eq!(served.messages["x_c"], "Bonjour {name}", "a draft fills what the approved catalog lacks");
    assert!(!served.messages.contains_key("x_b"), "an id that no catalog has is left to English");
    assert_eq!(draft_store.languages().iter().find(|l| l.code == "fr").unwrap().name, "Français", "the approved name wins in the picker too");
    let required_store = fixture(&[("fr", approved, &sa)], &[("fr", draft, &sd)], Approval::Required);
    let served = required_store.served("fr");
    assert_eq!(served.messages.len(), 2, "only the approved messages under `required`");
    assert!(!served.messages.contains_key("x_c"));
    assert_ne!(served.version, draft_store.served("fr").version, "the version follows the text and the switch");
}

#[test]
fn the_picker_is_sorted_by_the_own_name_with_a_collation_and_carries_the_english_name() {
    // fixture languages in an order that is neither by code nor by name; the collation puts Latin first (accents do not decide), then the scripts after it
    let en = r#"{"common_language_name":"English","common_language_english_name":"English"}"#;
    let (hn, he) = (source_hash("English"), source_hash("English"));
    let states = format!(r#"{{"common_language_name":{{"state":"draft","en":"{hn}"}},"common_language_english_name":{{"state":"draft","en":"{he}"}}}}"#);
    let langs = [("aa", "Nederlands", "Dutch"), ("ab", "हिन्दी", "Hindi"), ("ac", "Español", "Spanish"), ("ad", "Bahasa Indonesia", "Indonesian"), ("ae", "नेपाली", "Nepali"), ("af", "Árabe", "Arabic"), ("ag", "Iloko", "Ilocano")];
    let messages: Vec<String> = langs.iter().map(|(_, n, e)| format!(r#"{{"common_language_name":"{n}","common_language_english_name":"{e}"}}"#)).collect();
    let drafts: Vec<(&str, &str, &str, &str)> = langs.iter().zip(&messages).map(|((code, _, _), m)| ("common", *code, m.as_str(), states.as_str())).collect();
    let store = WebStore::from_parts(&[("common", en)], &[], &drafts, Approval::Draft);
    let list = store.languages();
    let order: Vec<(&str, &str)> = list.iter().map(|l| (l.code.as_str(), l.name.as_str())).collect();
    assert_eq!(
        order,
        [("en", "English"), ("af", "Árabe"), ("ad", "Bahasa Indonesia"), ("ac", "Español"), ("ag", "Iloko"), ("aa", "Nederlands"), ("ae", "नेपाली"), ("ab", "हिन्दी")],
        "English first, then by the own name: Latin (accents are not a first-level difference), then Devanagari"
    );
    assert_eq!(list.iter().find(|l| l.code == "ag").unwrap().english_name.as_deref(), Some("Ilocano"), "the English name comes from the language's own message");
    assert_eq!(list[0].english_name.as_deref(), Some("English"));
    // the JSON a browser reads has `english_name` when there is one and no key when there is none
    let json = serde_json::to_value(&list[0]).unwrap();
    assert_eq!(json["english_name"], "English");
    // the real list: English first, the rest never out of order under the same collation, every offered language has its English name (the six of the first round do)
    let real = WebStore::new(Approval::Draft).languages();
    assert_eq!(real[0].code, "en");
    let collator = icu_collator::Collator::try_new(icu_collator::CollatorPreferences::default(), icu_collator::options::CollatorOptions::default()).unwrap();
    for pair in real[1..].windows(2) {
        assert!(collator.compare(&pair[0].name, &pair[1].name) != std::cmp::Ordering::Greater, "{} before {}", pair[0].name, pair[1].name);
    }
    assert!(real.iter().all(|l| l.english_name.as_deref().is_some_and(|n| !n.is_empty())), "{real:?}");
}

#[test]
fn a_stale_hash_a_wrong_placeholder_and_a_missing_state_are_never_served() {
    // x_a: hash of other English text; x_c: placeholder renamed; x_b: no state at all (a message with no state is a draft with no hash)
    let draft = r#"{"x_a":"Retour","x_b":"{n, plural, one {# élément} other {# éléments}}","x_c":"Bonjour {nom}","common_language_name":"Français"}"#;
    let st = format!(
        "{{\"x_a\":{{\"state\":\"draft\",\"en\":\"00000000\"}},\"x_c\":{{\"state\":\"draft\",\"en\":\"{}\"}},\"common_language_name\":{{\"state\":\"draft\",\"en\":\"{}\"}}}}",
        h("x_c"),
        h("common_language_name")
    );
    let store = fixture(&[], &[("fr", draft, &st)], Approval::Draft);
    let served = store.served("fr");
    assert_eq!(served.messages.keys().map(String::as_str).collect::<Vec<_>>(), ["common_language_name"]);
    // a draft marked approved in a drafts file is still not read as approved text (the draft store reads state draft only)
    let sneaky = states("approved", &["x_a"]);
    let store = fixture(&[], &[("fr", r#"{"x_a":"Retour"}"#, &sneaky)], Approval::Draft);
    assert!(store.served("fr").messages.is_empty());
}

#[test]
fn a_regional_tag_reads_its_parent_and_an_unknown_language_is_all_english() {
    let draft = r#"{"x_a":"Atrás","common_language_name":"Español"}"#;
    let st = states("draft", &["x_a", "common_language_name"]);
    let store = fixture(&[], &[("es", draft, &st)], Approval::Draft);
    let served = store.served("es-419");
    assert_eq!((served.requested.as_str(), served.language.as_str(), served.messages["x_a"].as_str()), ("es-419", "es", "Atrás"));
    let served = store.served("xx");
    assert_eq!((served.language.as_str(), served.messages.len()), ("en", 0));
    let served = store.served("en");
    assert_eq!((served.language.as_str(), served.messages.len()), ("en", 0));
}

// ---------------------------------------------------------------- the code and the catalog agree

fn source_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(read) = fs::read_dir(dir) else { return };
    for e in read.flatten() {
        let p = e.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
        if p.is_dir() {
            if name != "node_modules" && name != ".svelte-kit" && name != "build" && !name.starts_with('.') {
                source_files(&p, out);
            }
        } else if matches!(p.extension().and_then(|x| x.to_str()), Some("svelte" | "ts" | "js")) && !name.ends_with(".d.ts") && !name.contains(".test.") && !name.contains(".spec.") {
            out.push(p);
        }
    }
}

/// The keys of the object literal that follows an id in `t('id', { a: 1, b })`: the names at the object's top level.
fn passed_keys(rest: &str) -> BTreeSet<String> {
    let rest = rest.trim_start();
    let Some(rest) = rest.strip_prefix(',') else { return BTreeSet::new() };
    let Some(rest) = rest.trim_start().strip_prefix('{') else { return BTreeSet::new() };
    let (mut depth, mut keys, mut word, mut expect_key) = (1i32, BTreeSet::new(), String::new(), true);
    let mut chars = rest.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' | '(' | '[' => {
                depth += 1;
                word.clear();
            }
            '}' | ')' | ']' => {
                if depth == 1 && c == '}' {
                    if expect_key && !word.is_empty() {
                        keys.insert(word.clone());
                    }
                    break;
                }
                depth -= 1;
                word.clear();
            }
            ',' if depth == 1 => {
                if expect_key && !word.is_empty() {
                    keys.insert(word.clone());
                }
                word.clear();
                expect_key = true;
            }
            ':' if depth == 1 => {
                if expect_key && !word.is_empty() {
                    keys.insert(word.clone());
                }
                word.clear();
                expect_key = false;
            }
            '\'' | '"' | '`' => {
                // skip a string literal
                while let Some(d) = chars.next() {
                    if d == '\\' {
                        chars.next();
                    } else if d == c {
                        break;
                    }
                }
            }
            c if c.is_alphanumeric() || c == '_' => {
                if depth == 1 && expect_key {
                    word.push(c);
                }
            }
            c if c.is_whitespace() => {}
            _ => word.clear(),
        }
    }
    keys
}

#[test]
fn every_id_the_frontends_ask_for_exists_every_id_is_used_and_the_placeholders_passed_are_the_messages() {
    let en = english();
    let mut files = Vec::new();
    // DOC's own frontend (`../frontend/src`, built on its own, with copies of the kit and the English catalogs: see the copies test below) is the fourth app
    for dir in ["frontend-kit/src", "frontend-passages/src", "frontend-stet/src", "../frontend/src"] {
        source_files(&root().join(dir), &mut files);
    }
    assert!(files.len() > 80, "the scan found the frontends' sources: {}", files.len());
    let call = regex_lite_calls();
    let mut asked: BTreeSet<String> = BTreeSet::new();
    let mut literals: BTreeSet<String> = BTreeSet::new();
    let mut problems = Vec::new();
    for f in &files {
        let src = fs::read_to_string(f).unwrap();
        let name = f.strip_prefix(root()).unwrap().display().to_string();
        // every quoted string that is an id of the catalog counts as a use (the task states are looked up through a table of ids)
        for id in en.keys() {
            if src.contains(&format!("'{id}'")) || src.contains(&format!("\"{id}\"")) {
                literals.insert(id.clone());
            }
        }
        for (at, id) in call(&src) {
            asked.insert(id.clone());
            let Some(english) = en.get(&id) else {
                problems.push(format!("{name}: t('{id}') is not in the catalog"));
                continue;
            };
            let has: BTreeSet<String> = Message::new(english.clone()).placeholders().unwrap().into_iter().collect();
            let got = passed_keys(&src[at..]);
            if got != has {
                problems.push(format!("{name}: t('{id}') passes {got:?} and the message has {has:?}"));
            }
        }
    }
    // `common_language_name` and `common_language_english_name` are read by the server, for the picker (`WebStore::languages`), not by a page
    let unused: Vec<&String> = en.keys().filter(|id| !matches!(id.as_str(), "common_language_name" | "common_language_english_name") && !asked.contains(*id) && !literals.contains(*id)).collect();
    assert!(problems.is_empty(), "{problems:#?}");
    assert!(unused.is_empty(), "in the web catalog but used by no frontend: {unused:?}");
}

/// The Bibles that carry a title of their own, the same in every language: the resource types page shows them as the server gives them, so they have no web message.
const OWN_TITLE_TYPES: [&str; 7] = ["ayt", "blv", "bpb", "cuv", "f10", "nav", "tbi"];

/// The resource types page shows the name of a generic type in the page's language (`doc_resource_type_<code>`, a hyphen in the code is an underscore): the English is the
/// server's name for the code, every drafted language has every one of them, a Bible with a title of its own has none, and the page's table (`frontend/src/lib/resourceTypes.ts`)
/// names the same ids for the same codes.
#[test]
fn the_resource_type_names_of_the_page_cover_the_generic_types_in_every_drafted_language_and_not_the_titles_of_their_own() {
    let en = english();
    let table = fs::read_to_string(root().join("../frontend/src/lib/resourceTypes.ts")).unwrap();
    let mut generic: Vec<String> = Vec::new();
    for code in RESOURCE_TYPE_CODES {
        let id = format!("doc_resource_type_{}", code.replace('-', "_"));
        if OWN_TITLE_TYPES.contains(&code) {
            assert!(!en.contains_key(&id), "`{id}`: a Bible with a title of its own is shown as the server gives it");
            continue;
        }
        assert_eq!(en.get(&id).map(String::as_str), resource_type_name(code), "`{id}`: the English is the server's name for `{code}`");
        let key = if code.contains('-') { format!("'{code}'") } else { code.to_string() };
        assert!(table.contains(&format!("{key}: '{id}'")), "frontend/src/lib/resourceTypes.ts maps `{code}` to `{id}`");
        generic.push(id);
    }
    let ids: BTreeSet<&String> = en.keys().filter(|i| i.starts_with("doc_resource_type_")).collect();
    assert_eq!(ids, generic.iter().collect::<BTreeSet<_>>(), "no other `doc_resource_type_` id");
    assert_eq!(generic.len(), RESOURCE_TYPE_CODES.len() - OWN_TITLE_TYPES.len());
    let languages = draft_languages();
    assert!(languages.len() >= 37, "the drafted languages: {}", languages.len());
    let mut checked = 0;
    for (area, lang, messages, _) in web_drafts() {
        if area != "doc" {
            continue;
        }
        let messages = flat(messages);
        for id in &generic {
            assert!(messages.get(id).is_some_and(|text| !text.trim().is_empty()), "doc/{lang}: `{id}` is drafted");
        }
        assert_eq!(messages.keys().filter(|i| i.starts_with("doc_resource_type_")).count(), generic.len(), "doc/{lang}: no other resource type id");
        checked += 1;
    }
    assert_eq!(checked, languages.len(), "every drafted language was read");
}

fn files_below(dir: &Path, out: &mut Vec<String>, prefix: &str) {
    for e in fs::read_dir(dir).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let rel = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
        if e.path().is_dir() {
            files_below(&e.path(), out, &rel);
        } else {
            out.push(rel);
        }
    }
}

/// DOC's own frontend is built with `frontend/` as its whole build context (the Python stack and the publish job build it the same way), so it cannot import the kit or
/// the catalog by a relative path out of its directory: it holds copies. They are the kit's files byte for byte, never edited there, and this test is what keeps them one
/// piece of code with the kit: a change to the kit that is not copied (or a copy that is edited) fails here.
#[test]
fn the_copies_of_the_kit_and_the_english_catalogs_in_docs_own_frontend_are_the_originals() {
    let (kit_copy, catalog_copy) = (root().join("../frontend/src/lib/kit"), root().join("../frontend/src/lib/catalog"));
    let mut kit = Vec::new();
    files_below(&kit_copy, &mut kit, "");
    kit.sort();
    assert_eq!(kit, ["DocumentFindings.svelte", "FindingItem.svelte", "LanguagePicker.svelte", "findings.ts", "findingsLoad.ts", "l10n/context.ts", "l10n/createL10n.ts", "l10n/filterLanguages.ts", "l10n/messages.ts", "l10n/taskStates.ts"], "the files DOC's frontend takes from the kit");
    for rel in &kit {
        let (copy, original) = (fs::read(kit_copy.join(rel)).unwrap(), fs::read(root().join("frontend-kit/src").join(rel)).unwrap());
        assert!(copy == original, "frontend/src/lib/kit/{rel} differs from platform-rs/frontend-kit/src/{rel}: copy it again (cp), do not edit the copy");
    }
    let mut catalogs = Vec::new();
    files_below(&catalog_copy, &mut catalogs, "");
    catalogs.sort();
    assert_eq!(catalogs, ["common/en.json", "doc/en.json"], "the English catalogs DOC's frontend takes");
    for rel in &catalogs {
        let (copy, original) = (fs::read(catalog_copy.join(rel)).unwrap(), fs::read(root().join("crates/doc-l10n/catalog/web").join(rel)).unwrap());
        assert!(copy == original, "frontend/src/lib/catalog/{rel} differs from crates/doc-l10n/catalog/web/{rel}: copy it again (cp), do not edit the copy");
    }
}

/// Finds `t('id'` (also `$t('id'` and `.t('id'`): the position just after the id's closing quote, and the id.
fn regex_lite_calls() -> impl Fn(&str) -> Vec<(usize, String)> {
    |src: &str| {
        let bytes = src.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i + 3 < bytes.len() {
            if bytes[i] == b't' && bytes[i + 1] == b'(' && (i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_')) {
                let tail = src[i + 2..].trim_start();
                let offset = src.len() - tail.len();
                if let Some(q) = tail.chars().next().filter(|c| *c == '\'' || *c == '"') {
                    if let Some(end) = tail[1..].find(q) {
                        let id = &tail[1..1 + end];
                        if id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') && id.contains('_') {
                            out.push((offset + 1 + end + 1, id.to_string()));
                        }
                    }
                }
            }
            i += 1;
        }
        out
    }
}

/// Decision G8 of the right-to-left plan: a right-to-left draft may wrap each placeholder in the Unicode isolates U+2068 and U+2069 (`<U+2068>{label}<U+2069>`), so a number or a name from the
/// data cannot reorder the sentence around it. The gate that reads a draft compares the placeholder *names* of the ICU syntax tree with the English message's, and the isolates are
/// plain text to it: this pins that they change neither the names (a draft with isolates is readable) nor the formatted text (the value sits between them), for the
/// plural form too, in the Arabic plural locale.
#[test]
fn isolates_around_a_placeholder_leave_the_placeholders_and_the_formatting_alone() {
    let sorted = |m: &Message| {
        let mut names = m.placeholders().unwrap();
        names.sort();
        names
    };
    let english = Message::new("{label}: {count}");
    let isolated = Message::new("\u{2068}{label}\u{2069}: \u{2068}{count}\u{2069}");
    assert_eq!(sorted(&english), sorted(&isolated), "the isolates are text, not placeholders");
    assert_eq!(isolated.format("arb", &[("label", Arg::Str("DOC")), ("count", Arg::Int(3))]).unwrap(), "\u{2068}DOC\u{2069}: \u{2068}3\u{2069}");

    let plural_en = Message::new("{count, plural, =0 {none} one {# item} other {# items}}");
    let plural_ar = Message::new("\u{2068}{count, plural, =0 {لا شيء} one {#} two {#} few {#} many {#} other {#}}\u{2069}");
    assert_eq!(sorted(&plural_en), sorted(&plural_ar));
    assert_eq!(plural_ar.format("arb", &[("count", Arg::Int(0))]).unwrap(), "\u{2068}لا شيء\u{2069}");
    assert_eq!(plural_ar.format("arb", &[("count", Arg::Int(11))]).unwrap(), "\u{2068}11\u{2069}");
}

/// A character that draws nothing: the format characters (bidi controls, zero width space, joiners, the word joiner, the BOM, the soft hyphen) and the line and paragraph
/// separators. A no-break space is not one (it draws a space), nor are the ordinary spaces.
fn is_invisible(c: char) -> bool {
    matches!(c as u32, 0x00AD | 0x061C | 0x180E | 0x200B..=0x200F | 0x2028..=0x202E | 0x2060..=0x2064 | 0x2066..=0x206F | 0xFEFF)
}

/// The invisible characters of the right-to-left drafts. A draft written in the Arabic script (its own name, `common_language_name`, has Arabic letters) writes no invisible
/// character except the isolates U+2068 and U+2069 of decision G8, and Persian (`fa`) also the half-space, the zero width non-joiner U+200C (decision of the captain: Persian
/// orthography writes it in verb prefixes, between a noun and its plural `ها` and in compounds, so the draft carries it; no other Arabic-script language does, and a stray one in
/// Arabic or Urdu would be a mistake that draws nothing). The Indic drafts have their own joiners and `fr` its no-break spaces, so the rule is the Arabic script's, found by the
/// name, and a new Arabic-script language comes under it without a change here.
#[test]
fn an_arabic_script_draft_has_no_invisible_character_but_the_isolates_and_persian_its_half_space() {
    let catalog = Path::new(env!("CARGO_MANIFEST_DIR")).join("catalog");
    let mut checked = BTreeSet::new();
    let mut half_spaces = 0usize;
    for lang in draft_languages() {
        let name = flat(&fs::read_to_string(catalog.join("web/common/draft").join(format!("{lang}.json"))).unwrap()).remove("common_language_name").unwrap_or_default();
        if !name.chars().any(|c| matches!(c as u32, 0x0600..=0x06FF)) {
            continue;
        }
        checked.insert(lang.clone());
        let mut files: Vec<PathBuf> = WEB_AREAS.iter().map(|a| catalog.join("web").join(a).join("draft").join(format!("{lang}.json"))).collect();
        files.push(catalog.join("draft").join(format!("{lang}.json")));
        for file in files {
            for (id, text) in flat(&fs::read_to_string(&file).unwrap()) {
                for c in text.chars().filter(|c| is_invisible(*c)) {
                    let allowed = matches!(c, '\u{2068}' | '\u{2069}') || (c == '\u{200C}' && lang == "fa");
                    assert!(allowed, "{lang}: `{id}` in {} has the invisible character U+{:04X}", file.display(), c as u32);
                    half_spaces += usize::from(c == '\u{200C}');
                }
            }
        }
    }
    assert!(["arb", "fa", "ur"].iter().all(|l| checked.contains(*l)), "the rule reaches arb, fa and ur: {checked:?}");
    assert!(half_spaces > 0, "the Persian draft carries its half-spaces (a draft that lost them reads without the orthography)");
}

/// The half-space of Persian is text for the formatter and for the placeholder gate: it changes neither the placeholder names nor the text round a value.
#[test]
fn a_half_space_in_a_persian_message_leaves_the_placeholders_and_the_formatting_alone() {
    let m = Message::new("\u{2068}{count}\u{2069} کتاب\u{200C}های {count, plural, one {زبان\u{200C}ها} other {زبان\u{200C}ها}}");
    let mut names = m.placeholders().unwrap();
    names.sort();
    assert_eq!(names, vec!["count".to_string()]);
    assert_eq!(m.format("fa", &[("count", Arg::Int(2))]).unwrap(), "\u{2068}2\u{2069} کتاب\u{200C}های زبان\u{200C}ها");
}

/// `UsfmVerseNumberGlued` → `usfm_verse_number_glued`: how serde writes the variants of the findings' code enums (`rename_all = "snake_case"`).
fn snake(variant: &str) -> String {
    let mut out = String::new();
    for (i, c) in variant.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// The variants of `pub enum FindingCode { ... }` in a source file, as the codes serde writes.
fn finding_code_variants(path: &str) -> BTreeSet<String> {
    let src = fs::read_to_string(root().join(path)).unwrap();
    let start = src.find("pub enum FindingCode {").unwrap_or_else(|| panic!("{path}: no FindingCode"));
    let body = &src[start..];
    let body = &body[..body.find("\n}").unwrap()];
    body.lines().map(str::trim).filter(|l| !l.starts_with("//") && !l.starts_with("pub enum")).filter_map(|l| l.strip_suffix(',')).filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric())).map(snake).collect()
}

/// The codes the page's table (`frontend-kit/src/findings.ts`, `FINDING_MESSAGES`: one table for DOC, STET and Passages) knows, with the group and the ids of their title and explanation. The entries are
/// `code: M('group', 'title_id', 'explain_id')`, however the formatter wraps them.
fn findings_table() -> BTreeMap<String, (String, String, String)> {
    let src = fs::read_to_string(root().join("frontend-kit/src/findings.ts")).unwrap();
    let flat = src.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut table = BTreeMap::new();
    let mut rest = flat.as_str();
    while let Some(at) = [rest.find(": M( '"), rest.find(": M('")].into_iter().flatten().min() {
        // a code with a hyphen (the source text checker's) is a quoted key: `'verse-duplicate': M(`
        let code: String = rest[..at].trim_end_matches('\'').chars().rev().take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_' || *c == '-').collect::<Vec<_>>().into_iter().rev().collect();
        let after = &rest[at + 3..];
        let end = after.find(')').expect("a closed M(...)");
        let args: Vec<&str> = after[..end].split('\'').enumerate().filter(|(i, _)| i % 2 == 1).map(|(_, a)| a).collect();
        assert_eq!(args.len(), 3, "a table entry of findings.ts: {code} {args:?}");
        table.insert(code, (args[0].to_string(), args[1].to_string(), args[2].to_string()));
        rest = &after[end..];
    }
    // a message several codes share is a named constant: `const FILE_LOST = M(...)` and `no_table: FILE_TABLE`
    let mut shared: BTreeMap<String, (String, String, String)> = BTreeMap::new();
    let mut rest = flat.as_str();
    while let Some(at) = rest.find("const ") {
        rest = &rest[at + 6..];
        let name: String = rest.chars().take_while(|c| c.is_ascii_uppercase() || *c == '_').collect();
        let tail = &rest[name.len()..];
        if !name.is_empty() && tail.starts_with(" = M('") {
            let end = tail.find(')').expect("a closed M(...)");
            let args: Vec<&str> = tail[..end].split('\'').enumerate().filter(|(i, _)| i % 2 == 1).map(|(_, a)| a).collect();
            assert_eq!(args.len(), 3, "a shared message of findings.ts: {name} {args:?}");
            shared.insert(name, (args[0].to_string(), args[1].to_string(), args[2].to_string()));
        }
    }
    assert!(shared.len() >= 5, "the shared messages of findings.ts were read: {}", shared.len());
    // `code: NAME,` or `code: NAME }` (an upper-case name, not an M(...) call)
    for word in flat.split(|c: char| c == ',' || c == '{' || c == '}').map(str::trim) {
        // (a comment line before the entry is flattened into the same word: the code is the last token before the colon)
        if let Some((code, value)) = word.rsplit_once(": ") {
            if let Some(entry) = shared.get(value.trim()) {
                let code = code.split_whitespace().last().unwrap_or("").trim_matches('\'');
                if !code.is_empty() && code.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-') {
                    table.insert(code.to_string(), entry.clone());
                }
            }
        }
    }
    assert!(table.len() >= 40, "the table of findings.ts was read: {}", table.len());
    table
}

/// Every `.rs` file below a crate's `src` (not its `tests`, which hold fixtures with made-up codes), as text.
fn crate_sources(crate_name: &str) -> Vec<String> {
    fn walk(dir: &Path, out: &mut Vec<String>) {
        for e in fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(fs::read_to_string(&p).unwrap());
            }
        }
    }
    let mut out = Vec::new();
    walk(&root().join("crates").join(crate_name).join("src"), &mut out);
    out
}

/// The string literal right after each occurrence of `marker` (whitespace allowed between them): `Finding::new("code"` and the like.
fn literals_after(src: &str, marker: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = src;
    while let Some(at) = rest.find(marker) {
        rest = &rest[at + marker.len()..];
        if let Some(lit) = rest.trim_start().strip_prefix('"') {
            let code: String = lit.chars().take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_').collect();
            if !code.is_empty() && lit[code.len()..].starts_with('"') {
                out.push(code);
            }
        }
    }
    out
}

/// The codes the STET and Passages sources can write (their cores, the Word reader the STET core uses and the two handlers); the frontend test
/// (`frontend-kit/src/findings.test.ts`) reads the same sources to decide each code is shown or hidden.
fn app_codes() -> BTreeSet<String> {
    let mut codes = BTreeSet::new();
    for krate in ["doc-stet", "doc-passages", "doc-wordread"] {
        for src in crate_sources(krate) {
            codes.extend(literals_after(&src, "Finding::new("));
            // a code chosen by a match: `None => ("verse_missing", format!(..))` (the two codes chosen by an `if` are listed by name in the test below)
            codes.extend(literals_after(&src, "=> ("));
        }
    }
    for krate in ["doc-stet-handler", "doc-passages-handler"] {
        for src in crate_sources(krate) {
            codes.extend(literals_after(&src, "\"code\": "));
            codes.extend(literals_after(&src, "info_finding("));
        }
    }
    codes
}

/// The codes the page hides on purpose (`HIDDEN_CODES` of `frontend-kit/src/findings.ts`).
fn hidden_codes() -> BTreeSet<String> {
    let src = fs::read_to_string(root().join("frontend-kit/src/findings.ts")).unwrap();
    let start = src.find("export const HIDDEN_CODES").expect("HIDDEN_CODES");
    let body = &src[start..];
    let body = &body[body.find("new Set([").unwrap()..body.find("])").unwrap()];
    body.split('\'').enumerate().filter(|(i, _)| i % 2 == 1).map(|(_, c)| c.to_string()).collect()
}

/// Every finding code has a place in the page's table (a group, a title, an explanation), and the table names no code that does not exist: a code added to the platform makes
/// this test fail until someone decides which group it belongs to and whether it has a message of its own. The inventory is read from the sources: the resource-level
/// `FindingCode` of doc-contract (the `/findings` routes), the document-level one of doc-model (the core's findings in the findings file), and the codes the job and the
/// label chain write (`"code": "…"`). The codes of the Passages and STET handlers that DOC's page never gets (their own findings files) are listed here and are not in the table.
#[test]
fn every_finding_code_of_the_platform_has_a_group_and_a_message_in_the_page_table() {
    let mut codes: BTreeSet<String> = BTreeSet::new();
    codes.extend(finding_code_variants("crates/doc-contract/src/finding.rs"));
    codes.extend(finding_code_variants("crates/doc-model/src/model.rs"));
    // (the numbering findings of STET and Passages, `scheme_undetermined`, `schemes_differ` and `scheme_dissent`, are written by the job crate: both handlers call it)
    for file in ["crates/doc-jobs/src/pipeline.rs", "crates/doc-jobs/src/scheme_findings.rs", "crates/doc-l10n/src/labeler.rs"] {
        let src = fs::read_to_string(root().join(file)).unwrap();
        let mut rest = src.as_str();
        while let Some(at) = rest.find("\"code\": \"") {
            rest = &rest[at + 9..];
            let code: String = rest.chars().take_while(|c| c.is_ascii_lowercase() || *c == '_').collect();
            if !code.is_empty() {
                codes.insert(code);
            }
        }
    }
    // the email step names its findings in a tuple, not a `"code"` literal
    for code in ["email_in_doubt", "email_not_sent"] {
        assert!(fs::read_to_string(root().join("crates/doc-jobs/src/pipeline.rs")).unwrap().contains(&format!("\"{code}\"")), "{code} is still written by the pipeline");
        codes.insert(code.to_string());
    }
    // the source text findings (`origin: source`): the shipped codes of the checker (`SHIPPED` in doc-usfm) and DOC's own detectors; and the conditions of the Passages and STET
    // handlers that the page's table also knows (their codes are written in the handlers' crates)
    let usfm = fs::read_to_string(root().join("crates/doc-usfm/src/source_findings.rs")).unwrap();
    let shipped = &usfm[usfm.find("pub const SHIPPED").unwrap()..];
    let shipped = &shipped[..shipped.find("];").unwrap()];
    let shipped: Vec<String> = shipped.split('"').enumerate().filter(|(i, _)| i % 2 == 1).map(|(_, c)| c.to_string()).collect();
    assert_eq!(shipped.len(), 10, "the checker's shipped codes: {shipped:?}");
    codes.extend(shipped);
    let detect = fs::read_to_string(root().join("crates/doc-usfm/src/source_detect.rs")).unwrap();
    for code in ["verse-number-glued", "verse-number-bare", "chapter-without-verse-markers", "html-in-text", "merge-conflict-marker"] {
        assert!(detect.contains(&format!("\"{code}\"")), "{code} is still written by DOC's detectors");
        codes.insert(code.to_string());
    }
    for (file, handler_codes) in [
        ("crates/doc-passages/src/build.rs", ["cross_chapter_middle_included", "cross_chapter_middle_skipped", "chapter_not_found"].as_slice()),
        ("crates/doc-stet/src/build.rs", ["range_verses_not_found", "verse_reference_not_understood"].as_slice()),
    ] {
        let src = fs::read_to_string(root().join(file)).unwrap();
        for code in handler_codes {
            assert!(src.contains(&format!("\"{code}\"")), "{file} still writes {code}");
            codes.insert((*code).to_string());
        }
    }
    // the codes of the STET and Passages sources, which share this table (one table for the three apps)
    let app = app_codes();
    assert!(app.len() >= 50 && app.contains("verse_missing") && app.contains("source_row_empty") && app.contains("compat_flags"), "the STET and Passages codes were read: {app:?}");
    codes.extend(app);
    assert!(codes.len() >= 40, "the inventory found the codes: {}", codes.len());

    let table = findings_table();
    let hidden = hidden_codes();
    assert!(hidden.len() >= 10, "the hidden codes were read: {hidden:?}");
    let en = english();
    assert!(hidden.iter().all(|c| !table.contains_key(c)), "a code is either shown or hidden: {:?}", hidden.iter().filter(|c| table.contains_key(*c)).collect::<Vec<_>>());
    let not_written: Vec<&String> = hidden.iter().filter(|c| !codes.contains(*c)).collect();
    assert!(not_written.is_empty(), "the hidden codes name codes the platform does not write: {not_written:?}");
    let missing: Vec<&String> = codes.iter().filter(|c| !table.contains_key(*c) && !hidden.contains(*c)).collect();
    assert!(missing.is_empty(), "finding codes with no entry in frontend-kit/src/findings.ts (add a group and a message, or hide it on purpose in HIDDEN_CODES): {missing:?}");
    let unknown: Vec<&String> = table.keys().filter(|c| !codes.contains(*c)).collect();
    assert!(unknown.is_empty(), "the page's table names codes the platform does not write: {unknown:?}");
    for (code, (group, title, explain)) in &table {
        assert!(["document", "input", "text", "source"].contains(&group.as_str()), "{code}: group `{group}`");
        for id in [title, explain] {
            assert!(en.get(id).is_some_and(|t| !t.trim().is_empty()), "{code}: `{id}` is in the English catalog");
        }
    }
    // the groups the design names: a language with no text, a name that fell back or came from the shared list, labels that fell back, English book names in source, verses not found
    // are the requester's; an unavailable or stale repository, an unreadable file, an invalid catalog row, a bad manifest are the maintainers'
    for code in ["no_verse_text_notice", "name_fell_back_to_english", "labels_fell_back", "english_book_name_in_source", "usfm_not_found"] {
        assert_eq!(table[code].0, "document", "{code}");
    }
    for code in ["repo_unavailable", "repo_served_stale", "repo_unreadable", "catalog_row_invalid", "catalog_served_stale", "manifest_unreadable"] {
        assert_eq!(table[code].0, "source", "{code}");
    }
}

/// The messages of the findings note (`common_finding_*` for the codes, `common_findings_*` for the note, its groups and its severities) exist in English, every drafted language has every
/// one of them, with the placeholders the English has, and the plain-language messages are one line.
#[test]
fn the_findings_messages_are_in_english_and_in_every_drafted_language() {
    let en = english();
    let ids: Vec<&String> = en.keys().filter(|i| i.starts_with("common_finding_") || i.starts_with("common_findings_")).collect();
    assert_eq!(ids.len(), 144, "the findings messages: 14 for the note and 65 pairs of title and explanation: {ids:?}");
    // the table names a title and an explanation that exist, and every `common_finding_*_title` has its `_explain`
    for id in &ids {
        if let Some(stem) = id.strip_suffix("_title").filter(|_| id.starts_with("common_finding_")) {
            assert!(en.contains_key(&format!("{stem}_explain")), "`{id}` has an explanation");
        }
        assert!(!en[*id].contains('\n'), "`{id}` is one line");
    }
    let table = findings_table();
    let used: BTreeSet<&String> = table.values().flat_map(|(_, t, e)| [t, e]).collect();
    for id in ids.iter().filter(|i| i.starts_with("common_finding_")) {
        assert!(used.contains(id), "`{id}` is used by a code of the page's table");
    }
    let languages = draft_languages();
    assert!(languages.len() >= 37, "the drafted languages: {}", languages.len());
    let mut checked = 0;
    for (area, lang, messages, _) in web_drafts() {
        if area != "common" {
            continue;
        }
        let messages = flat(messages);
        for id in &ids {
            let text = messages.get(*id).unwrap_or_else(|| panic!("common/{lang}: `{id}` is drafted"));
            assert!(!text.trim().is_empty(), "common/{lang}: `{id}` is not empty");
            assert!(!text.contains('\n'), "common/{lang}: `{id}` is one line");
            let want: BTreeSet<String> = Message::new(en[*id].clone()).placeholders().unwrap().into_iter().collect();
            let got: BTreeSet<String> = Message::new(text.clone()).placeholders().unwrap_or_else(|e| panic!("common/{lang}: `{id}` does not parse: {e}")).into_iter().collect();
            assert_eq!(got, want, "common/{lang}: `{id}` has the placeholders of the English");
        }
        // the note takes a count: it formats for every count (an ICU plural has its `other` branch) and the number shows where the form is the general one (a form may spell
        // "one note" out, as Arabic does)
        let note = Message::new(messages["common_findings_note"].clone());
        for n in [0, 1, 2, 3, 5, 11, 21, 100] {
            note.format("en", &[("count", Arg::Int(n))]).unwrap_or_else(|e| panic!("common/{lang}: the note formats for {n}: {e}"));
        }
        assert!(note.format("en", &[("count", Arg::Int(3))]).unwrap().contains('3'), "common/{lang}: the count shows in the note");
        checked += 1;
    }
    assert_eq!(checked, languages.len(), "every drafted language was read");
}
