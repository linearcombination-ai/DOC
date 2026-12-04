//! The stage 1 proof: a catalog file in Sefer's style (flat JSON, snake_case ids, whole-sentence messages with a plural, a select, a list and an escaped
//! brace) is read by Rust, formatted for two languages, gated by approval, and hashed for a cache key. `frontend-stet/src/lib/l10n.test.ts` reads the same
//! files with the Svelte toolchain.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use doc_l10n::{list, parent, source_hash, Arg, Catalog, Message, State, Step, Store};

const EN: &str = include_str!("fixtures/sefer_style/en.json");
const ES: &str = include_str!("fixtures/sefer_style/es-419.json");
const ES_STATES: &str = include_str!("fixtures/sefer_style/es-419.states.json");

fn store() -> Store {
    let mut s = Store::new(Catalog::english(EN).unwrap());
    s.add(Catalog::translation("es-419", ES, Some(ES_STATES)).unwrap());
    s.set_gateways(r#"{"qu": "es-419", "xx": "yy"}"#).unwrap();
    s
}

fn msg<'a>(s: &'a Store, lang: &str, id: &str) -> &'a Message {
    &s.catalog(lang).unwrap().get(id).unwrap().message
}

#[test]
fn every_message_of_the_file_parses_and_names_its_placeholders() {
    let s = store();
    for lang in ["en", "es-419"] {
        for id in s.catalog(lang).unwrap().ids() {
            msg(&s, lang, id).check().unwrap();
        }
    }
    assert_eq!(msg(&s, "en", "doc_title_page_line").placeholders().unwrap(), ["language", "own_name", "resources", "books"]);
    assert_eq!(msg(&s, "en", "doc_testament_phrase").placeholders().unwrap(), ["testament", "books"]);
}

#[test]
fn a_whole_sentence_with_placeholders_is_filled_in() {
    let s = store();
    let args = [("language", Arg::Str("French")), ("own_name", Arg::Str("Français")), ("resources", Arg::Str("Unlocked Literal Bible, Translation Notes")), ("books", Arg::Str("Mark"))];
    assert_eq!(msg(&s, "en", "doc_title_page_line").format("en", &args).unwrap(), "French (Français): Unlocked Literal Bible, Translation Notes for Mark");
    assert_eq!(msg(&s, "es-419", "doc_title_page_line").format("es-419", &args).unwrap(), "French (Français): Unlocked Literal Bible, Translation Notes para Mark");
}

#[test]
fn plural_follows_the_languages_rules() {
    let s = store();
    let en = msg(&s, "en", "doc_book_count");
    assert_eq!(en.format("en", &[("count", Arg::Int(1))]).unwrap(), "1 book selected");
    assert_eq!(en.format("en", &[("count", Arg::Int(0))]).unwrap(), "0 books selected");
    assert_eq!(en.format("en", &[("count", Arg::Int(66))]).unwrap(), "66 books selected");
    let es = msg(&s, "es-419", "doc_book_count");
    assert_eq!(es.format("es-419", &[("count", Arg::Int(1))]).unwrap(), "1 libro seleccionados");
    // a language with more than two categories: Russian "one / few / many / other", Arabic "zero / one / two / few / many / other"
    let ru = Message::new("{n, plural, one {# книга} few {# книги} many {# книг} other {# книги}}");
    let ru_of = |n: i64| ru.format("ru", &[("n", Arg::Int(n))]).unwrap();
    assert_eq!((ru_of(1).as_str(), ru_of(2).as_str(), ru_of(5).as_str(), ru_of(21).as_str()), ("1 книга", "2 книги", "5 книг", "21 книга"));
    let ar = Message::new("{n, plural, zero {صفر} one {واحد} two {اثنان} few {# قليل} many {# كثير} other {# آخر}}");
    let ar_of = |n: i64| ar.format("ar", &[("n", Arg::Int(n))]).unwrap();
    assert_eq!((ar_of(0).as_str(), ar_of(2).as_str()), ("صفر", "اثنان"));
    assert!(ar_of(3).ends_with("قليل") && ar_of(11).ends_with("كثير"));
    // exact matches and an offset are part of the syntax too
    let exact = Message::new("{n, plural, =0 {none} =1 {just one} other {many}}");
    assert_eq!(exact.format("en", &[("n", Arg::Int(0))]).unwrap(), "none");
}

#[test]
fn select_chooses_by_text_and_falls_to_other() {
    let s = store();
    let m = msg(&s, "en", "doc_testament_phrase");
    assert_eq!(m.format("en", &[("testament", Arg::Str("ot")), ("books", Arg::Str(""))]).unwrap(), "Old Testament");
    assert_eq!(m.format("en", &[("testament", Arg::Str("both")), ("books", Arg::Str(""))]).unwrap(), "Old and New Testaments");
    assert_eq!(m.format("en", &[("testament", Arg::Str("none")), ("books", Arg::Str("Genesis, Jude"))]).unwrap(), "Genesis, Jude");
    assert_eq!(msg(&s, "es-419", "doc_testament_phrase").format("es-419", &[("testament", Arg::Str("nt")), ("books", Arg::Str(""))]).unwrap(), "Nuevo Testamento");
}

#[test]
fn a_list_is_formatted_in_the_languages_own_pattern_and_goes_in_as_a_placeholder() {
    assert_eq!(list("en", &["Genesis", "Exodus", "Jude"]), "Genesis, Exodus, and Jude");
    assert_eq!(list("es-419", &["Génesis", "Éxodo", "Judas"]), "Génesis, Éxodo y Judas");
    assert_eq!(list("en", &["Genesis", "Exodus"]), "Genesis and Exodus");
    assert_eq!(list("en", &["Genesis"]), "Genesis");
    assert_eq!(list("en", &[]), "");
    let s = store();
    let items = list("es-419", &["a", "b", "c"]);
    assert_eq!(msg(&s, "es-419", "doc_resources_list").format("es-419", &[("resources", Arg::Str(&items))]).unwrap(), "Recursos: a, b y c");
}

#[test]
fn quotes_and_numbers_behave_as_icu_says() {
    let s = store();
    assert_eq!(msg(&s, "en", "doc_quoted_brace").format("en", &[]).unwrap(), "Use {braces} like this; it's fine");
    assert_eq!(msg(&s, "en", "doc_quoted_brace").plain(), Some("Use {braces} like this; it's fine"));
    assert_eq!(msg(&s, "en", "doc_page_label").plain(), None, "a message with placeholders has no plain text");
    // a number printed by `#` takes the locale's grouping; a count that must print as written goes in as text
    let n = Message::new("{n, plural, other {# books}}");
    assert_eq!(n.format("en", &[("n", Arg::Int(1234))]).unwrap(), "1,234 books");
    let t = Message::new("{n} books");
    assert_eq!(t.format("en", &[("n", Arg::Str("1234"))]).unwrap(), "1234 books");
    // a missing value is an error, not a panic and not an empty string
    assert!(t.format("en", &[]).is_err());
    assert!(Message::new("{unclosed").check().is_err());
}

#[test]
fn only_approved_text_with_a_current_english_hash_and_the_same_placeholders_is_read() {
    let s = store();
    assert!(s.readable("en", "doc_page_label").is_some());
    assert_eq!(s.readable("es-419", "doc_title_page_line").map(|e| e.state), Some(State::Approved));
    assert!(s.readable("es-419", "doc_resources_list").is_none(), "approved, but the English changed since (hash 00000000)");
    assert!(s.readable("es-419", "doc_page_label").is_none(), "proposed is not read");
    assert!(s.readable("es-419", "doc_book_count").is_none(), "no state is a draft");
    assert!(s.readable("es-419", "no_such_id").is_none());
    assert!(s.readable("fr", "doc_title_page_line").is_none(), "no such language");
    // a translation that drops or adds a placeholder is never read, even approved with a current hash
    let mut t = Store::new(Catalog::english(r#"{"a": "Hello {name}"}"#).unwrap());
    let h = source_hash("Hello {name}");
    t.add(Catalog::translation("es", r#"{"a": "Hola"}"#, Some(&format!(r#"{{"a": {{"state": "approved", "en": "{h}"}}}}"#))).unwrap());
    assert!(t.readable("es", "a").is_none());
    t.add(Catalog::translation("fr", r#"{"a": "Bonjour {name}"}"#, Some(&format!(r#"{{"a": {{"state": "approved", "en": "{h}"}}}}"#))).unwrap());
    assert!(t.readable("fr", "a").is_some());
    // an approved entry that never recorded the English hash is not read either
    t.add(Catalog::translation("de", r#"{"a": "Hallo {name}"}"#, Some(r#"{"a": {"state": "approved"}}"#)).unwrap());
    assert!(t.readable("de", "a").is_none());
}

#[test]
fn the_chain_is_exact_tag_parent_gateway_english() {
    let s = store();
    let chain = |l: &str| s.chain(l).into_iter().map(|(t, st)| format!("{t}:{st:?}")).collect::<Vec<_>>();
    assert_eq!(chain("es-419"), ["es-419:Exact", "es:Parent", "en:English"]);
    assert_eq!(chain("ES_419"), ["es-419:Exact", "es:Parent", "en:English"], "case and underscore");
    assert_eq!(chain("qu"), ["qu:Exact", "es-419:Gateway", "es:Gateway", "en:English"]);
    assert_eq!(chain("qu-pe"), ["qu-pe:Exact", "qu:Parent", "es-419:Gateway", "es:Gateway", "en:English"]);
    assert_eq!(chain("en"), ["en:Exact"]);
    assert_eq!(chain("tpi"), ["tpi:Exact", "en:English"]);
    assert_eq!(parent("zh-hant-tw").as_deref(), Some("zh-hant"));
    assert_eq!(parent("zh-hant"), None, "a script subtag is not a child of the plain language");
    assert_eq!(parent("ur-deva"), None);
    assert_eq!(parent("bfa-x-yangwara").as_deref(), Some("bfa"));
    assert_eq!(parent("es"), None);
}

#[test]
fn labels_are_one_languages_whole_set_or_the_next_languages_or_english() {
    let s = store();
    // es-419 has three of six ids approved and current: not the whole `doc_` set, so no es-419 label at all
    let l = s.labels("es-419", &["doc_"]);
    assert_eq!((l.language(), l.step(), l.requested()), ("en", Step::English, "es-419"));
    assert_eq!(l.text("doc_quoted_brace"), Some("Use {braces} like this; it's fine"));
    // a group that is complete in es-419 is read in es-419; `qu` reaches it through its gateway, `es-ar` through its parent chain only if `es` has it (it does not)
    let mut full = Store::new(Catalog::english(r#"{"doc_a": "Chapter", "doc_b": "Page {n}", "ui_x": "Edit"}"#).unwrap());
    let st = |t: &str| format!(r#"{{"state": "approved", "en": "{}"}}"#, source_hash(t));
    full.add(Catalog::translation("es-419", r#"{"doc_a": "Capítulo", "doc_b": "Página {n}"}"#, Some(&format!(r#"{{"doc_a": {}, "doc_b": {}}}"#, st("Chapter"), st("Page {n}")))).unwrap());
    full.set_gateways(r#"{"qu": "es-419"}"#).unwrap();
    let es = full.labels("es-419", &["doc_"]);
    assert_eq!((es.language(), es.step()), ("es-419", Step::Exact));
    assert_eq!(es.text("doc_a"), Some("Capítulo"));
    assert_eq!(es.fmt("doc_b", &[("n", Arg::Str("3"))]).unwrap(), "Página 3");
    let qu = full.labels("qu", &["doc_"]);
    assert_eq!((qu.language(), qu.step(), qu.text("doc_a")), ("es-419", Step::Gateway, Some("Capítulo")));
    let ar = full.labels("es-ar", &["doc_"]);
    assert_eq!((ar.language(), ar.step()), ("en", Step::English), "es-ar has no es-419 in its chain (parent is es, which is not held)");
    // the `ui_` group is not complete in es-419 (no ui_x): per string it is English, whole set it is English, but `doc_` is unaffected by it
    assert_eq!(full.labels("es-419", &["ui_"]).language(), "en");
    assert_eq!(full.lookup("es-419", "doc_a").map(|(l, st, _)| (l, st)), Some(("es-419".to_string(), Step::Exact)));
    assert_eq!(full.lookup("es-419", "ui_x").map(|(l, st, _)| (l, st)), Some(("en".to_string(), Step::English)));
    // a label that is not in the group is not answered by the group's labels
    assert_eq!(es.text("ui_x"), None);
}

#[test]
fn the_catalog_version_is_a_hash_of_what_is_written_after_the_fallback() {
    let en_only = Store::new(Catalog::english(r#"{"doc_a": "Chapter", "doc_b": "Page {n}", "ui_x": "Edit"}"#).unwrap());
    let v_en = en_only.labels("en", &["doc_"]).version();
    assert_eq!(v_en.len(), 8);
    assert!(v_en.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(en_only.labels("tpi", &["doc_"]).version(), v_en, "a language with no approved set writes English words: same version, same cache key");
    assert_ne!(en_only.labels("en", &["ui_"]).version(), v_en, "another group, another version");
    let changed = Store::new(Catalog::english(r#"{"doc_a": "Chapter!", "doc_b": "Page {n}", "ui_x": "Edit"}"#).unwrap());
    assert_ne!(changed.labels("en", &["doc_"]).version(), v_en, "a changed word moves it");
    let ui_changed = Store::new(Catalog::english(r#"{"doc_a": "Chapter", "doc_b": "Page {n}", "ui_x": "Change"}"#).unwrap());
    assert_eq!(ui_changed.labels("en", &["doc_"]).version(), v_en, "a change outside the group does not");
    // a language whose approved set is complete writes other words, so another version; a change to a language not used here costs nothing
    let st = |t: &str| format!(r#"{{"state": "approved", "en": "{}"}}"#, source_hash(t));
    let states = format!(r#"{{"doc_a": {}, "doc_b": {}}}"#, st("Chapter"), st("Page {n}"));
    let mut with_es = Store::new(Catalog::english(r#"{"doc_a": "Chapter", "doc_b": "Page {n}"}"#).unwrap());
    with_es.add(Catalog::translation("es", r#"{"doc_a": "Capítulo", "doc_b": "Página {n}"}"#, Some(&states)).unwrap());
    with_es.add(Catalog::translation("fr", r#"{"doc_a": "Chapitre", "doc_b": "Page {n}"}"#, Some(&states)).unwrap());
    let v_es = with_es.labels("es", &["doc_"]).version();
    assert_ne!(v_es, v_en);
    let mut with_es2 = Store::new(Catalog::english(r#"{"doc_a": "Chapter", "doc_b": "Page {n}"}"#).unwrap());
    with_es2.add(Catalog::translation("es", r#"{"doc_a": "Capítulo", "doc_b": "Página {n}"}"#, Some(&states)).unwrap());
    with_es2.add(Catalog::translation("fr", r#"{"doc_a": "Chapitre CHANGED", "doc_b": "Page {n}"}"#, Some(&states)).unwrap());
    assert_eq!(with_es2.labels("es", &["doc_"]).version(), v_es, "French changed; a Spanish document's version did not");
}

#[test]
fn malformed_files_are_errors_not_panics() {
    assert!(Catalog::english("[1]").is_err());
    assert!(Catalog::english(r#"{"a": {"nested": "x"}}"#).is_err(), "Sefer's Sous catalog is nested; the flat files are what this reads");
    assert!(Catalog::translation("es", "{}", Some(r#"{"a": {"state": "bogus"}}"#)).is_err());
    assert!(Store::new(Catalog::english("{}").unwrap()).set_gateways(r#"{"a": 1}"#).is_err());
}
