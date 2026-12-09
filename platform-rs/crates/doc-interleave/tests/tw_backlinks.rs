#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Translation Words backlinks (an include mode, the Proposed look): every word link of a chapter's list (a verse's, in the verse layouts) has its own id
//! `use-{lang}-{book}-{chapter}-{stem}`, and each definition says under its title where the word is used, a Heading 4 "Used in" and one paragraph of links to those ids:
//! books in the document's order, chapters ascending, at most `tw::MAX_USE_LINKS` links and then "and N more". An entry with no use, and a request with no Bible, have
//! none; link mode and the Python-parity compat are what they were (no id, no paragraph).

use std::collections::{BTreeMap, BTreeSet};

use doc_interleave::run_json;
use doc_interleave::tw::MAX_USE_LINKS;
use doc_l10n::{LabelSet, Step};
use serde_json::{json, Value};

fn tw(lang: &str, rtl: bool) -> Value {
    json!({"lang_code": lang, "lang_name": lang, "resource_type_name": "Translation Words", "resource_type": "tw", "lang_direction": if rtl { "rtl" } else { "ltr" },
           "name_content_pairs": [{"localized_word": "Grace", "path": "bible/other/grace.md", "content": "<h3>Grace</h3><h4>Definition:</h4><p>Kindness.</p>"},
                                  {"localized_word": "Faith", "path": "bible/kt/faith.md", "content": "<h3>Faith</h3><p>Trust.</p>"},
                                  {"localized_word": "Hope", "path": "bible/kt/hope.md", "content": "<h3>Hope</h3><p>Waiting.</p>"}]})
}

/// A Bible book: `chapters` are the texts of its chapters (chapter 1 first), each with one verse `1`, `2`, ... per word of the text.
fn bible(lang: &str, code: &str, name: &str, resource_type: &str, chapters: &[(u32, &[&str])]) -> Value {
    let chapters: Vec<Value> = chapters
        .iter()
        .map(|(n, verses)| {
            let content = verses.iter().map(|v| format!("<span>{v}</span>")).collect::<String>();
            let verses: Vec<Value> = verses.iter().enumerate().map(|(i, v)| json!([(i + 1).to_string(), format!("<span>{v}</span>")])).collect();
            json!([n, {"content": format!("<p>{content}</p>"), "verses": verses}])
        })
        .collect();
    json!({"lang_code": lang, "lang_name": lang, "book_code": code, "national_book_name": name, "resource_type_name": "Bible", "resource_type": resource_type, "chapters": chapters})
}

struct Run {
    parts: Vec<Value>,
}

impl Run {
    fn contents(&self) -> Vec<&str> {
        self.parts.iter().map(|p| p["content"].as_str().unwrap()).collect()
    }
    fn all(&self) -> String {
        self.contents().concat()
    }
    /// the block of the definitions of the entry whose id is `id` (up to the next entry's title)
    fn entry(&self, id: &str) -> String {
        let open = format!("<h2 id=\"{id}\"");
        let c = self.contents().into_iter().find(|c| c.contains(&open)).unwrap_or_else(|| panic!("no entry {id}: {:?}", self.contents()));
        let at = c.find(&open).unwrap();
        let rest = &c[at..];
        let end = rest[1..].find("<h2").map_or(rest.len(), |i| i + 1);
        rest[..end].to_string()
    }
}

fn request(strategy: &str, mode: &str, resources: &[(&str, &str, &str)], books: Value, compat: &str, labels: Value) -> Run {
    let resources: Vec<Value> = resources.iter().map(|(l, t, b)| json!({"lang_code": l, "resource_type": t, "book_code": b})).collect();
    let input = json!({
        "request": {"assembly_strategy_kind": strategy, "document_request_source": "ui", "tw_mode": mode, "resource_requests": resources},
        "books": books, "bug_compat": compat, "structure": "proposed_look", "xref_links": true, "labels": labels,
    });
    let out: Value = serde_json::from_str(&run_json(&input.to_string())).unwrap();
    assert_eq!(out["ok"], json!(true), "{out}");
    Run { parts: out["parts"].as_array().unwrap().clone() }
}

/// Mark (chapters 1 to 3 and 5: grace; chapter 2 also faith) and Luke (chapters 2 and 4: grace), English.
fn two_books() -> Value {
    json!({"usfm": [
        bible("en", "mrk", "Mark", "ulb", &[(1, &["grace"]), (2, &["grace and faith"]), (3, &["grace"]), (4, &["nothing"]), (5, &["grace"])]),
        bible("en", "luk", "Luke", "ulb", &[(1, &["nothing"]), (2, &["grace"]), (3, &["nothing"]), (4, &["grace"])]),
    ], "tw": [tw("en", false)]})
}

fn ids_of(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find(" id='use-") {
        let after = &rest[i + 5..];
        let end = after.find('\'').unwrap();
        out.push(after[..end].to_string());
        rest = &after[end..];
    }
    out
}

fn links_of(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find("href=\"#use-") {
        let after = &rest[i + 7..];
        let end = after.find('"').unwrap();
        out.push(after[..end].to_string());
        rest = &after[end..];
    }
    out
}

const MARK_LUKE: &str = "<h4>Used in</h4>\n<p class=\"indented\">Mark <a href=\"#use-en-mrk-1-grace\">1</a>, <a href=\"#use-en-mrk-2-grace\">2</a>, <a href=\"#use-en-mrk-3-grace\">3</a>, <a href=\"#use-en-mrk-5-grace\">5</a>; Luke <a href=\"#use-en-luk-2-grace\">2</a>, <a href=\"#use-en-luk-4-grace\">4</a></p>\n";

fn mark_luke(mode: &str, strategy: &str) -> Run {
    request(strategy, mode, &[("en", "ulb", "mrk"), ("en", "ulb", "luk"), ("en", "tw", "mrk")], two_books(), "fixed", json!({}))
}

#[test]
fn a_word_link_has_its_own_id_and_the_definition_lists_the_chapters_books_in_order_chapters_ascending() {
    for strategy in ["lbo", "blo"] {
        for mode in ["include", "include_used"] {
            let r = mark_luke(mode, strategy);
            let grace = r.entry("en-grace");
            assert!(grace.starts_with(&format!("<h2 id=\"en-grace\">Grace</h2>\n{MARK_LUKE}<h4>Definition:</h4>")), "{strategy} {mode}: {grace}");
            assert!(r.all().contains("<span id='use-en-mrk-2-faith'><a href='#en-faith'>Faith</a></span>"), "{strategy} {mode}");
            assert!(r.entry("en-faith").starts_with("<h2 id=\"en-faith\">Faith</h2>\n<h4>Used in</h4>\n<p class=\"indented\">Mark <a href=\"#use-en-mrk-2-faith\">2</a></p>\n"), "{strategy} {mode}");
        }
    }
}

#[test]
fn every_use_link_has_a_target_and_the_ids_are_unique_lower_case_and_short_enough_for_a_word_bookmark() {
    for strategy in ["lbo", "blo", "lvo", "bvo"] {
        let r = mark_luke("include", strategy);
        let all = r.all();
        let ids = ids_of(&all);
        assert!(!ids.is_empty(), "{strategy}");
        let unique: BTreeSet<&String> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len(), "{strategy}: an id twice");
        for id in &ids {
            assert_eq!(id, &id.to_lowercase(), "{strategy}");
            assert!(id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'), "{strategy}: {id}");
        }
        let links = links_of(&all);
        assert!(!links.is_empty(), "{strategy}");
        for l in &links {
            assert!(unique.contains(l), "{strategy}: dead use link {l}");
        }
    }
}

#[test]
fn an_entry_with_no_use_has_no_used_in_and_include_used_keeps_only_used_entries() {
    let r = mark_luke("include", "lbo");
    let hope = r.entry("en-hope");
    assert!(!hope.contains("Used in") && !hope.contains("use-"), "{hope}");
    assert_eq!(hope, "<h2 id=\"en-hope\">Hope</h2>\n<p>Waiting.</p>\n");
    let used = mark_luke("include_used", "lbo");
    assert!(!used.all().contains("id=\"en-hope\""));
    assert!(used.entry("en-grace").contains("Used in"));
}

#[test]
fn at_most_the_cap_of_links_then_and_n_more() {
    let chapters: Vec<(u32, &[&str])> = (1..=30).map(|n| (n, &["grace"][..])).collect();
    let books = json!({"usfm": [bible("en", "mrk", "Mark", "ulb", &chapters)], "tw": [tw("en", false)]});
    let r = request("lbo", "include", &[("en", "ulb", "mrk"), ("en", "tw", "mrk")], books, "fixed", json!({}));
    let grace = r.entry("en-grace");
    assert_eq!(MAX_USE_LINKS, 24);
    assert_eq!(links_of(&grace).len(), MAX_USE_LINKS, "{grace}");
    assert!(grace.contains("<a href=\"#use-en-mrk-24-grace\">24</a>, and 6 more</p>"), "{grace}");
    assert!(!grace.contains("use-en-mrk-25-grace"), "{grace}");
    // all the ids are in the word lists, the ones not linked too
    assert!(r.all().contains("<span id='use-en-mrk-30-grace'>"));
    // exactly the cap: no "and 0 more"
    let chapters: Vec<(u32, &[&str])> = (1..=24).map(|n| (n, &["grace"][..])).collect();
    let books = json!({"usfm": [bible("en", "mrk", "Mark", "ulb", &chapters)], "tw": [tw("en", false)]});
    let grace = request("lbo", "include", &[("en", "ulb", "mrk"), ("en", "tw", "mrk")], books, "fixed", json!({})).entry("en-grace");
    assert_eq!(links_of(&grace).len(), 24);
    assert!(!grace.contains("more"), "{grace}");
}

#[test]
fn the_cap_runs_across_books_and_cuts_inside_a_book() {
    let first: Vec<(u32, &[&str])> = (1..=20).map(|n| (n, &["grace"][..])).collect();
    let second: Vec<(u32, &[&str])> = (1..=10).map(|n| (n, &["grace"][..])).collect();
    let books = json!({"usfm": [bible("en", "mrk", "Mark", "ulb", &first), bible("en", "luk", "Luke", "ulb", &second)], "tw": [tw("en", false)]});
    let grace = request("lbo", "include", &[("en", "ulb", "mrk"), ("en", "ulb", "luk"), ("en", "tw", "mrk")], books, "fixed", json!({})).entry("en-grace");
    assert_eq!(links_of(&grace).len(), 24, "{grace}");
    assert!(grace.contains("; Luke <a href=\"#use-en-luk-1-grace\">1</a>, <a href=\"#use-en-luk-2-grace\">2</a>, <a href=\"#use-en-luk-3-grace\">3</a>, <a href=\"#use-en-luk-4-grace\">4</a>, and 6 more</p>"), "{grace}");
}

#[test]
fn the_verse_layouts_have_verse_ids_and_chapter_colon_verse_links() {
    let books = json!({"usfm": [bible("en", "mrk", "Mark", "ulb", &[(1, &["nothing", "nothing", "grace", "nothing", "nothing", "nothing", "grace"]), (2, &["grace"])])], "tw": [tw("en", false)]});
    for strategy in ["lvo", "bvo"] {
        let r = request(strategy, "include", &[("en", "ulb", "mrk"), ("en", "tw", "mrk")], books.clone(), "fixed", json!({}));
        let all = r.all();
        assert!(all.contains("<span id='use-en-mrk-1-v-3-grace'><a href='#en-grace'>Grace</a></span>"), "{strategy}");
        let grace = r.entry("en-grace");
        assert!(grace.contains("<p class=\"indented\">Mark <a href=\"#use-en-mrk-1-v-3-grace\">1:3</a>, <a href=\"#use-en-mrk-1-v-7-grace\">1:7</a>, <a href=\"#use-en-mrk-2-v-1-grace\">2:1</a></p>"), "{strategy}: {grace}");
        for l in links_of(&grace) {
            assert!(all.contains(&format!("id='{l}'")), "{strategy}: {l}");
        }
    }
}

#[test]
fn a_request_with_no_bible_has_no_use_ids_and_no_used_in() {
    for mode in ["include", "include_used"] {
        let r = request("lbo", mode, &[("en", "tw", "mrk")], json!({"tw": [tw("en", false)]}), "fixed", json!({}));
        let all = r.all();
        assert!(!all.contains("use-") && !all.contains("Used in"), "{mode}");
        assert!(all.contains("id=\"en-grace\""), "{mode}: the definitions are there");
    }
}

#[test]
fn link_mode_and_the_python_parity_compat_have_no_id_and_no_used_in() {
    let link = mark_luke("link", "lbo");
    assert!(!link.all().contains("use-") && !link.all().contains("Used in"));
    // link mode is the same for the parity compat and the product's
    let parity_link = request("lbo", "link", &[("en", "ulb", "mrk"), ("en", "ulb", "luk"), ("en", "tw", "mrk")], two_books(), "as_built", json!({}));
    assert_eq!(link.contents(), parity_link.contents());
    for mode in ["include", "include_used"] {
        let parity = request("lbo", mode, &[("en", "ulb", "mrk"), ("en", "ulb", "luk"), ("en", "tw", "mrk")], two_books(), "as_built", json!({}));
        let all = parity.all();
        assert!(!all.contains("use-") && !all.contains("Used in"), "{mode}: the parity compat is what it was");
        assert!(all.contains("<span><a href='#en-grace'>Grace</a></span>"), "{mode}");
    }
}

#[test]
fn two_bibles_of_a_language_have_different_ids_and_the_first_is_the_one_linked() {
    let books = json!({"usfm": [bible("en", "mrk", "Mark", "ulb", &[(1, &["grace"])]), bible("en", "mrk", "Mark", "ayt", &[(1, &["grace"])])], "tw": [tw("en", false)]});
    for strategy in ["lbo", "blo"] {
        let r = request(strategy, "include", &[("en", "ulb", "mrk"), ("en", "ayt", "mrk"), ("en", "tw", "mrk")], books.clone(), "fixed", json!({}));
        let ids = ids_of(&r.all());
        let unique: BTreeSet<&String> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len(), "{strategy}: {ids:?}");
        assert!(ids.contains(&"use-en-ulb-mrk-1-grace".to_string()) && ids.contains(&"use-en-ayt-mrk-1-grace".to_string()), "{strategy}: {ids:?}");
        let grace = r.entry("en-grace");
        assert_eq!(links_of(&grace), ["use-en-ulb-mrk-1-grace"], "{strategy}: one link for the chapter, to the first Bible: {grace}");
    }
    // one Bible: no resource type in the id
    let one = request("lbo", "include", &[("en", "ulb", "mrk"), ("en", "tw", "mrk")], json!({"usfm": [bible("en", "mrk", "Mark", "ulb", &[(1, &["grace"])])], "tw": [tw("en", false)]}), "fixed", json!({}));
    assert_eq!(ids_of(&one.all()), ["use-en-mrk-1-grace"]);
}

#[test]
fn two_languages_have_their_own_ids_and_their_own_uses() {
    let books = json!({"usfm": [bible("en", "mrk", "Mark", "ulb", &[(1, &["grace"])]), bible("es-419", "mrk", "Marcos", "ulb", &[(1, &["nada"]), (2, &["grace"])])],
                       "tw": [tw("en", false), tw("es-419", false)]});
    let r = request("lbo", "include", &[("en", "ulb", "mrk"), ("es-419", "ulb", "mrk"), ("en", "tw", "mrk"), ("es-419", "tw", "mrk")], books, "fixed", json!({}));
    assert_eq!(links_of(&r.entry("en-grace")), ["use-en-mrk-1-grace"]);
    let es = r.entry("es-419-grace");
    assert_eq!(links_of(&es), ["use-es-419-mrk-2-grace"], "{es}");
    assert!(es.contains("<p class=\"indented\">Marcos <a href=\"#use-es-419-mrk-2-grace\">2</a></p>"), "{es}");
}

/// A label set of a language of the request: the words of the "Used in" paragraph and the list separator.
fn set(language: &str, messages: &[(&str, &str)]) -> LabelSet {
    LabelSet {
        group: "DOC".into(),
        requested: language.into(),
        language: language.into(),
        step: Step::Exact,
        version: "00000000".into(),
        messages: messages.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<BTreeMap<_, _>>(),
        draft: false,
    }
}

#[test]
fn the_words_are_the_languages_own() {
    let chapters: Vec<(u32, &[&str])> = (1..=26).map(|n| (n, &["grace"][..])).collect();
    let books = json!({"usfm": [bible("qaa", "mrk", "Marcos", "ulb", &chapters)], "tw": [tw("qaa", false)]});
    let labels = json!({"qaa": set("qaa", &[("doc_tw_used_in", "Usado en"), ("doc_tw_used_in_more", "y {count} más"), ("common_list_separator", " · "), ("doc_chapter_label", "Capítulo {number}")])});
    let r = request("lbo", "include", &[("qaa", "ulb", "mrk"), ("qaa", "tw", "mrk")], books, "fixed", labels);
    let grace = r.entry("qaa-grace");
    assert!(grace.contains("<h4>Usado en</h4>"), "{grace}");
    assert!(grace.contains(" · <a href=\"#use-qaa-mrk-24-grace\">24</a> · y 2 más</p>"), "{grace}");
    // a language with no set says it in English
    let books = json!({"usfm": [bible("qaa", "mrk", "Marcos", "ulb", &[(1, &["grace"])])], "tw": [tw("qaa", false)]});
    let en = request("lbo", "include", &[("qaa", "ulb", "mrk"), ("qaa", "tw", "mrk")], books, "fixed", json!({}));
    assert!(en.entry("qaa-grace").contains("<h4>Used in</h4>"));
}

#[test]
fn in_a_right_to_left_part_the_paragraph_takes_the_direction_and_the_numbers_and_latin_names_are_fenced() {
    const RLM: char = '\u{200F}';
    let books = json!({"usfm": [bible("ar", "mrk", "مرقس (Mark)", "ulb", &[(1, &["grace"]), (3, &["grace"])])], "tw": [tw("ar", true)]});
    let r = request("lbo", "include", &[("ar", "ulb", "mrk"), ("ar", "tw", "mrk")], books, "fixed", json!({}));
    let at = r.contents().iter().position(|c| c.contains("id=\"ar-grace\"")).unwrap();
    assert_eq!(r.parts[at]["is_rtl"], json!(true));
    let grace = r.entry("ar-grace");
    let want = format!("<p class=\"indented\">مرقس {RLM}(Mark){RLM} <a href=\"#use-ar-mrk-1-grace\">{RLM}1{RLM}</a>, <a href=\"#use-ar-mrk-3-grace\">{RLM}3{RLM}</a></p>");
    assert!(grace.contains(&want), "{grace}");
    // the verse layouts: chapter:verse as one fenced unit
    let books = json!({"usfm": [bible("ar", "mrk", "مرقس", "ulb", &[(1, &["grace"])])], "tw": [tw("ar", true)]});
    let r = request("lvo", "include", &[("ar", "ulb", "mrk"), ("ar", "tw", "mrk")], books, "fixed", json!({}));
    assert!(r.entry("ar-grace").contains(&format!("<a href=\"#use-ar-mrk-1-v-1-grace\">{RLM}1:1{RLM}</a>")));
    // left to right: no mark anywhere
    assert!(!mark_luke("include", "lbo").all().contains(RLM));
}

#[test]
fn the_names_of_books_are_escaped() {
    let books = json!({"usfm": [bible("en", "mrk", "Mark & <Luke>", "ulb", &[(1, &["grace"])])], "tw": [tw("en", false)]});
    let r = request("lbo", "include", &[("en", "ulb", "mrk"), ("en", "tw", "mrk")], books, "fixed", json!({}));
    assert!(r.entry("en-grace").contains("<p class=\"indented\">Mark &amp; &lt;Luke&gt; <a "));
}
