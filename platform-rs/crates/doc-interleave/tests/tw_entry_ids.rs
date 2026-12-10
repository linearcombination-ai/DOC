#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The id of a Translation Words entry is one id for one entry (the Proposed look).
//!
//! Two shapes of the real repositories broke it. Hindi and Russian have a file of the same stem in two folders (`kt/forsaken.md` and `other/forsaken.md`, two different words): both
//! entries had `{lang}-forsaken`, and in Hindi a list link went to the other word. Eight languages have an article with a later heading that begins with its title (a `#` or `###`
//! line): the id was written on each, so an id stood twice. Now the entry of the first folder in the order the reader takes them (`kt`, `names`, `other`) keeps `{lang}-{stem}`, the
//! other is `{lang}-{folder}-{stem}`, and only the first heading that begins with the title has the id. The id of every word that has no such twin is what it was, and the
//! Python-parity compat (`as_built`) writes what the Python writes.

use std::collections::BTreeSet;

use doc_interleave::run_json;
use doc_interleave::tw::{entry_id, entry_slugs};
use doc_model::model::{TwBook, TwEntry};
use serde_json::{json, Value};

/// (word, path, article HTML as the reader writes it). `kt/forsaken` and `other/forsaken` are two words with one stem; `other/joy` has a later heading that begins with its title.
fn articles() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        ("Abandon", "bible/other/forsaken.md", "<h3>Abandon</h3><h4>Definition:</h4><p>To leave a place.</p>"),
        ("Forsaken", "bible/kt/forsaken.md", "<h3>Forsaken</h3><h4>Definition:</h4><p>Left alone by God. See <a href=\"#en-faith\">Faith</a>.</p>"),
        ("Faith", "bible/kt/faith.md", "<h3>Faith</h3><p>Trust.</p>"),
        ("Joy", "bible/other/joy.md", "<h3>Joy</h3><p>Gladness.</p><h3>Joy and gladness in the Bible</h3><p>More.</p>"),
    ]
}

fn tw_json(pairs: &[(&str, &str, &str)]) -> Value {
    let pairs: Vec<Value> = pairs.iter().map(|(w, p, c)| json!({"localized_word": w, "path": p, "content": c})).collect();
    json!({"lang_code": "en", "lang_name": "English", "resource_type_name": "Translation Words", "resource_type": "tw", "lang_direction": "ltr", "name_content_pairs": pairs})
}

fn books(pairs: &[(&str, &str, &str)], chapters: &[&str]) -> Value {
    let chapters: Vec<Value> = chapters
        .iter()
        .enumerate()
        .map(|(i, text)| json!([i + 1, {"content": format!("<p><span>{text}</span></p>"), "verses": [["1", format!("<span>{text}</span>")]]}]))
        .collect();
    json!({"usfm": [{"lang_code": "en", "lang_name": "English", "book_code": "mrk", "national_book_name": "Mark", "resource_type_name": "Bible", "resource_type": "ulb", "chapters": chapters}],
           "tw": [tw_json(pairs)]})
}

fn run(books: Value, compat: &str, mode: &str) -> String {
    let resources = json!([{"lang_code": "en", "resource_type": "ulb", "book_code": "mrk"}, {"lang_code": "en", "resource_type": "tw", "book_code": "mrk"}]);
    let input = json!({
        "request": {"assembly_strategy_kind": "blo", "document_request_source": "ui", "tw_mode": mode, "resource_requests": resources},
        "books": books, "bug_compat": compat, "structure": if compat == "fixed" { "proposed_look" } else { "as_built" }, "xref_links": true, "labels": {},
    });
    let out: Value = serde_json::from_str(&run_json(&input.to_string())).unwrap();
    assert_eq!(out["ok"], json!(true), "{out}");
    out["parts"].as_array().unwrap().iter().map(|p| p["content"].as_str().unwrap()).collect::<String>()
}

/// Every `{attr}="..."` or `{attr}='...'` value of the HTML whose value starts with `prefix`.
fn values(html: &str, open: &str, quote: char, prefix: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find(open) {
        let after = &rest[i + open.len()..];
        let end = after.find(quote).unwrap();
        if after[..end].starts_with(prefix) {
            out.push(after[..end].to_string());
        }
        rest = &after[end..];
    }
    out
}

/// `(id, heading text)` of every `<h2 id=...>` entry heading.
fn entries(html: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find("<h2 id=\"") {
        let after = &rest[i + 8..];
        let id = after[..after.find('"').unwrap()].to_string();
        let at = after.find('>').unwrap() + 1;
        out.push((id, after[at..at + after[at..].find("</h2>").unwrap()].to_string()));
        rest = &after[at..];
    }
    out
}

/// The block of the entry with `id`, up to the next entry's heading.
fn entry_block(html: &str, id: &str) -> String {
    let open = format!("<h2 id=\"{id}\"");
    let at = html.find(&open).unwrap_or_else(|| panic!("no entry {id}"));
    let rest = &html[at..];
    rest[..rest[1..].find("<h2").map_or(rest.len(), |i| i + 1)].to_string()
}

fn two_folders() -> Value {
    books(&articles(), &["Forsaken, abandon, faith and joy", "faith, abandon", "forsaken"])
}

#[test]
fn two_folders_with_one_stem_have_two_ids_and_the_first_folder_keeps_the_plain_one() {
    for mode in ["include", "include_used"] {
        let all = run(two_folders(), "fixed", mode);
        let entries = entries(&all);
        let kt: Vec<&(String, String)> = entries.iter().filter(|(_, t)| t == "Forsaken").collect();
        let other: Vec<&(String, String)> = entries.iter().filter(|(_, t)| t == "Abandon").collect();
        assert_eq!(kt.len(), 1, "{mode}");
        assert_eq!(other.len(), 1, "{mode}");
        assert_eq!(kt[0].0, "en-forsaken", "{mode}: the word of kt/ keeps the id it always had");
        assert_eq!(other[0].0, "en-other-forsaken", "{mode}: the word of other/ is named by its folder");
        let ids: BTreeSet<&String> = entries.iter().map(|(i, _)| i).collect();
        assert_eq!(ids.len(), entries.len(), "{mode}: an id twice: {entries:?}");
        // a word that has no twin has the id it always had
        assert!(ids.contains(&"en-faith".to_string()) && ids.contains(&"en-joy".to_string()), "{mode}: {ids:?}");
    }
}

#[test]
fn every_list_link_goes_to_the_entry_of_its_own_word_for_both_words() {
    for mode in ["include", "include_used"] {
        let all = run(two_folders(), "fixed", mode);
        let entries = entries(&all);
        let mut checked = BTreeSet::new();
        // the chapters' lists: `<span id='use-...'><a href='#target'>word</a></span>`
        for piece in all.split("<span id='use-").skip(1) {
            let rest = &piece[piece.find("<a href='#").unwrap() + 10..];
            let target = &rest[..rest.find('\'').unwrap()];
            let word = &rest[rest.find('>').unwrap() + 1..rest.find("</a>").unwrap()];
            let heading: Vec<&(String, String)> = entries.iter().filter(|(i, _)| i == target).collect();
            assert_eq!(heading.len(), 1, "{mode}: the link {word:?} goes to #{target}");
            assert_eq!(heading[0].1, word, "{mode}: the link {word:?} goes to the entry {:?}", heading[0].1);
            checked.insert(word.to_string());
        }
        assert!(checked.contains("Forsaken") && checked.contains("Abandon"), "{mode}: both words are links: {checked:?}");
    }
}

#[test]
fn the_used_in_links_of_each_word_go_to_its_own_uses_and_no_use_id_is_written_twice() {
    let all = run(two_folders(), "fixed", "include");
    // ids of the word links of the lists
    let use_ids = values(&all, " id='use-", '\'', "");
    let ids: Vec<String> = use_ids.iter().map(|v| format!("use-{v}")).collect();
    let unique: BTreeSet<&String> = ids.iter().collect();
    assert_eq!(unique.len(), ids.len(), "a use id twice: {ids:?}");
    // chapter 1 has both words: two different ids for two different entries
    assert!(unique.contains(&"use-en-mrk-1-forsaken".to_string()) && unique.contains(&"use-en-mrk-1-other-forsaken".to_string()), "{ids:?}");
    let forsaken = entry_block(&all, "en-forsaken");
    let abandon = entry_block(&all, "en-other-forsaken");
    // kt's word is used in chapters 1 and 3, other's in chapters 1 and 2
    assert!(forsaken.contains("Mark <a href=\"#use-en-mrk-1-forsaken\">1</a>, <a href=\"#use-en-mrk-3-forsaken\">3</a>"), "{forsaken}");
    assert!(abandon.contains("Mark <a href=\"#use-en-mrk-1-other-forsaken\">1</a>, <a href=\"#use-en-mrk-2-other-forsaken\">2</a>"), "{abandon}");
    assert!(!forsaken.contains("other-forsaken") && !abandon.contains("use-en-mrk-3"), "no use of the other word: {forsaken} {abandon}");
    // every use link has a target
    for l in values(&all, "href=\"#use-", '"', "") {
        assert!(unique.contains(&format!("use-{l}")), "dead use link {l}");
    }
}

#[test]
fn which_entry_keeps_the_plain_id_does_not_depend_on_the_order_of_the_entries_or_of_the_titles() {
    let base = run(two_folders(), "fixed", "include");
    let mut reversed = articles();
    reversed.reverse();
    let other = run(books(&reversed, &["Forsaken, abandon, faith and joy", "faith, abandon", "forsaken"]), "fixed", "include");
    let ids = |s: &str| entries(s).into_iter().collect::<BTreeSet<_>>();
    assert_eq!(ids(&base), ids(&other));
    // the titles the other way round: the word of kt/ is still the plain one
    let swapped = [
        ("Abandon", "bible/kt/forsaken.md", "<h3>Abandon</h3><p>x</p>"),
        ("Forsaken", "bible/other/forsaken.md", "<h3>Forsaken</h3><p>y</p>"),
    ];
    let slugs = entry_slugs(&serde_json::from_value::<TwBook>(tw_json(&swapped)).unwrap());
    assert_eq!(slugs["bible/kt/forsaken.md"], "forsaken");
    assert_eq!(slugs["bible/other/forsaken.md"], "other-forsaken");
}

#[test]
fn include_used_keeps_the_id_of_an_entry_when_the_word_of_the_other_folder_is_not_printed() {
    // only the word of other/ is in the text: the entry of kt/ is not printed, and the one of other/ keeps the id it has in the full document
    let text = books(&articles(), &["abandon", "abandon"]);
    let used = run(text.clone(), "fixed", "include_used");
    let full = run(text, "fixed", "include");
    let entries_used = entries(&used);
    assert!(entries_used.contains(&("en-other-forsaken".to_string(), "Abandon".to_string())), "{entries_used:?}");
    assert!(!entries_used.iter().any(|(_, t)| t == "Forsaken"), "{entries_used:?}");
    assert!(entries(&full).contains(&("en-other-forsaken".to_string(), "Abandon".to_string())));
    // and the list links of the used document go to it
    assert!(used.contains("<a href='#en-other-forsaken'>Abandon</a>"), "{used}");
}

#[test]
fn only_the_first_heading_that_begins_with_the_title_has_the_id() {
    let all = run(two_folders(), "fixed", "include");
    assert_eq!(all.matches("id=\"en-joy\"").count(), 1, "the id is written once in the document");
    assert!(all.contains("<h2 id=\"en-joy\">Joy</h2>"), "{all}");
    // the later heading is still a heading (at the level of the entries' headings), with no id
    assert!(all.contains("<h2>Joy and gladness in the Bible</h2>"), "{all}");
    // every id of the document is written once
    let ids = values(&all, " id=\"", '"', "en-");
    let unique: BTreeSet<&String> = ids.iter().collect();
    assert_eq!(unique.len(), ids.len(), "{ids:?}");
}

#[test]
fn the_python_parity_compat_writes_what_the_python_writes() {
    let all = run(two_folders(), "as_built", "include");
    // the stem as it is, on every heading that begins with the title: two entries with one id, and the id twice on an article that repeats its title
    assert_eq!(all.matches("<h3 id=\"en-forsaken\">").count(), 2, "{all}");
    assert!(!all.contains("en-other-forsaken"));
    assert_eq!(all.matches("<h3 id=\"en-joy\">").count(), 2, "{all}");
}

#[test]
fn an_entry_that_has_no_twin_has_the_id_it_always_had() {
    let book: TwBook = serde_json::from_value(tw_json(&articles())).unwrap();
    let slugs = entry_slugs(&book);
    assert_eq!(slugs["bible/kt/faith.md"], "faith");
    assert_eq!(slugs["bible/other/joy.md"], "joy");
    for e in &book.name_content_pairs {
        if !e.path.ends_with("forsaken.md") {
            assert_eq!(entry_id("en", &slugs[&e.path]), entry_id("en", e.path.rsplit('/').next().unwrap().trim_end_matches(".md")));
        }
    }
}

fn entry(word: &str, path: &str) -> TwEntry {
    TwEntry { localized_word: word.into(), path: path.into(), content: format!("<h3>{word}</h3>") }
}

fn book(entries: Vec<TwEntry>) -> TwBook {
    let mut b: TwBook = serde_json::from_value(tw_json(&[])).unwrap();
    b.name_content_pairs = entries;
    b
}

#[test]
fn three_folders_a_name_taken_and_stems_that_are_one_id_after_the_rule_are_all_told_apart() {
    // the same stem in kt, names and other: kt keeps it, the others are named by their folder
    let s = entry_slugs(&book(vec![entry("c", "bible/other/x.md"), entry("b", "bible/names/x.md"), entry("a", "bible/kt/x.md")]));
    assert_eq!((s["bible/kt/x.md"].as_str(), s["bible/names/x.md"].as_str(), s["bible/other/x.md"].as_str()), ("x", "names-x", "other-x"));
    // a file that already has the name another would be given: the plain stems are given first, so the qualified name moves on
    let s = entry_slugs(&book(vec![entry("a", "bible/kt/x.md"), entry("b", "bible/other/x.md"), entry("c", "bible/kt/other-x.md")]));
    assert_eq!(s["bible/kt/other-x.md"], "other-x", "an entry with no twin keeps its id even when a qualified name would be the same");
    assert_eq!(s["bible/other/x.md"], "other-x-2");
    // two stems that are one id once the rule has made them safe
    let s = entry_slugs(&book(vec![entry("a", "bible/other/groan--3-.md"), entry("b", "bible/other/groan (3).md")]));
    let ids: BTreeSet<String> = s.values().map(|v| entry_id("es", v)).collect();
    assert_eq!(ids.len(), 2, "{s:?}");
    // deterministic: the same book gives the same names whatever the order of the entries
    let a = entry_slugs(&book(vec![entry("a", "bible/kt/x.md"), entry("b", "bible/other/x.md"), entry("c", "bible/names/x.md")]));
    let b = entry_slugs(&book(vec![entry("c", "bible/names/x.md"), entry("b", "bible/other/x.md"), entry("a", "bible/kt/x.md")]));
    assert_eq!(a, b);
}

/// The cases that `python/tests/test_tw_survey.py` runs on `ci/tw_survey.py`'s copy of the rule: the survey says an id is told apart or a collision by that copy, so the two must agree.
#[test]
fn the_names_are_the_ones_the_survey_expects_in_every_shared_case() {
    let fixture: Value = serde_json::from_str(include_str!("fixtures/entry_slugs.json")).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    assert!(cases.len() >= 6);
    for case in cases {
        let paths: Vec<&str> = case["paths"].as_array().unwrap().iter().map(|p| p.as_str().unwrap()).collect();
        let want: std::collections::BTreeMap<String, String> = case["slugs"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string())).collect();
        let slugs = entry_slugs(&book(paths.iter().map(|p| entry("w", p)).collect()));
        assert_eq!(slugs, want, "{}", case["name"]);
        let ids: BTreeSet<String> = slugs.values().map(|v| entry_id("xx", v)).collect();
        assert_eq!(ids.len(), slugs.len(), "{}: an id twice", case["name"]);
    }
}
