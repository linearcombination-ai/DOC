#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The Translation Words definitions block (`tw_mode` include or include_used) in the Proposed look: a Heading 1 with the resource type's name that starts a page (`ceb` in
//! brackets when the request has several languages), each entry a Heading 2 (its word), the entry's sections Heading 4, the text under a section indented, bullets as bullets
//! (the items of a list inside an item flattened), links to another entry drawn plain. A request of Translation Words alone has the same look as one with a Bible. The
//! Python-parity compat keeps the Heading 2 title and the entries as they were, and link mode is untouched.

use doc_interleave::run_json;
use serde_json::{json, Value};

const ENTRY: &str = "<h3>Abraham</h3><h4>Definition:</h4><p>A man.</p><h4>Facts:</h4><ul><li>one<ul><li>nested</li></ul></li><li>two</li></ul><p>See also: <a href=\"#en-isaac\">Isaac</a></p><blockquote><p>quote</p></blockquote>";

fn tw(lang: &str, rtl: bool) -> Value {
    json!({"lang_code": lang, "lang_name": lang, "resource_type_name": "Translation Words", "resource_type": "tw", "lang_direction": if rtl { "rtl" } else { "ltr" },
           "name_content_pairs": [{"localized_word": "Abraham", "path": "bible/names/abraham.md", "content": ENTRY},
                                  {"localized_word": "Isaac", "path": "bible/names/isaac.md", "content": "<h3>Isaac</h3><p>A son.</p>"}]})
}

fn usfm(lang: &str, text: &str) -> Value {
    json!({"lang_code": lang, "lang_name": lang, "book_code": "jud", "national_book_name": "Jude", "resource_type_name": "Bible", "resource_type": "ulb",
           "chapters": [[1, {"content": format!("<p>{text}</p>"), "verses": [["1", format!("<span>{text}</span>")]]}]]})
}

struct Run {
    parts: Vec<Value>,
}

impl Run {
    fn contents(&self) -> Vec<&str> {
        self.parts.iter().map(|p| p["content"].as_str().unwrap()).collect()
    }
}

fn run(types: &[(&str, &str)], books: Value, strategy: &str, tw_mode: &str, compat: &str, structure: &str) -> Run {
    let resources: Vec<Value> = types.iter().map(|(l, t)| json!({"lang_code": l, "resource_type": t, "book_code": "jud"})).collect();
    let input = json!({
        "request": {"assembly_strategy_kind": strategy, "document_request_source": "ui", "tw_mode": tw_mode, "resource_requests": resources},
        "books": books, "bug_compat": compat, "structure": structure, "xref_links": true,
    });
    let out: Value = serde_json::from_str(&run_json(&input.to_string())).unwrap();
    assert_eq!(out["ok"], json!(true), "{out}");
    Run { parts: out["parts"].as_array().unwrap().clone() }
}

fn words_only(mode: &str, compat: &str, structure: &str) -> Run {
    run(&[("en", "tw")], json!({"tw": [tw("en", false)]}), "lbo", mode, compat, structure)
}

fn with_bible(mode: &str, strategy: &str, compat: &str, structure: &str) -> Run {
    run(&[("en", "ulb"), ("en", "tw")], json!({"usfm": [usfm("en", "Abraham was there")], "tw": [tw("en", false)]}), strategy, mode, compat, structure)
}

/// the part of the definitions: the one that holds the first entry
fn entries(r: &Run) -> String {
    r.contents().into_iter().find(|c| c.contains("Abraham</h") && !c.contains("<span>")).expect("the definitions part").to_string()
}

// ---------------------------------------------------------------- the interleaver's parts (as_built structure, fixed compat)

#[test]
fn the_section_has_a_heading_1_part_that_starts_a_page_and_no_heading_2() {
    for mode in ["include", "include_used"] {
        for strategy in ["lbo", "blo", "lvo", "bvo"] {
            let r = with_bible(mode, strategy, "fixed", "as_built");
            // the chapter's own word lists have the same heading: the definitions' is the one the entries follow
            let all = r.contents();
            let at = (0..all.len().saturating_sub(1)).position(|i| all[i] == "<h1 class='book-name'>Translation Words</h1>" && all[i + 1].starts_with("<h3 id=\"en-abraham\">")).unwrap_or_else(|| panic!("{mode} {strategy}: no heading in {all:?}"));
            assert_eq!(r.parts[at]["add_page_break"], json!(true), "{mode} {strategy}: the heading starts a page");
            assert!(r.contents()[at + 1].starts_with("<h3 id=\"en-abraham\">Abraham</h3>"), "{mode} {strategy}: the entries follow the heading");
            assert!(!r.contents().iter().any(|c| c.contains("<h2>Translation Words</h2>")), "{mode} {strategy}: no Heading 2 title");
            // the word lists after the chapter are headed as they were: no page break
            let lists: Vec<&Value> = r.parts.iter().filter(|p| p["content"].as_str().unwrap().starts_with("<h1 class='book-name'>") && p["add_page_break"] != json!(true)).collect();
            assert!(!lists.is_empty(), "{mode} {strategy}: the chapter's own headings are not marked");
        }
    }
}

#[test]
fn only_the_definitions_heading_is_marked_and_a_link_document_has_no_mark_at_all() {
    let link = with_bible("link", "lbo", "fixed", "as_built");
    assert!(link.parts.iter().all(|p| p["add_page_break"] != json!(true)), "link mode: no part starts a page");
    assert_eq!(link.contents(), with_bible("link", "lbo", "as_built", "as_built").contents(), "link mode is the same for the parity compat and the product's");
    let inc = with_bible("include", "lbo", "fixed", "as_built");
    assert_eq!(inc.parts.iter().filter(|p| p["add_page_break"] == json!(true)).count(), 1);
}

#[test]
fn the_python_parity_compat_keeps_the_heading_2_and_the_entries_as_they_were() {
    let r = with_bible("include", "lbo", "as_built", "as_built");
    let c = r.contents();
    assert!(c.iter().any(|p| *p == "<h2>Translation Words</h2><h3 id=\"en-abraham\">Abraham</h3><h4>Definition:</h4><p>A man.</p><h4>Facts:</h4><ul><li>one<ul><li>nested</li></ul></li><li>two</li></ul><p>See also: <a href=\"#en-isaac\">Isaac</a></p><blockquote><p>quote</p></blockquote><h3 id=\"en-isaac\">Isaac</h3><p>A son.</p>"), "{c:?}");
    assert!(r.parts.iter().all(|p| p["add_page_break"] != json!(true)));
}

#[test]
fn a_language_with_nothing_to_print_has_no_heading() {
    // include_used with no word in the text: no entry, so no heading and no section
    let r = run(&[("en", "ulb"), ("en", "tw")], json!({"usfm": [usfm("en", "no names here")], "tw": [tw("en", false)]}), "lbo", "include_used", "fixed", "as_built");
    assert!(!r.contents().iter().any(|c| c.contains("Translation Words") || c.contains("<h3")), "{:?}", r.contents());
}

#[test]
fn several_languages_have_a_heading_each_named_by_language() {
    let books = json!({"usfm": [usfm("en", "Abraham"), usfm("ceb", "Abraham")], "tw": [tw("en", false), tw("ceb", false)]});
    let r = run(&[("en", "ulb"), ("ceb", "ulb"), ("en", "tw"), ("ceb", "tw")], books, "lbo", "include", "fixed", "as_built");
    let marked: Vec<&str> = r.parts.iter().filter(|p| p["add_page_break"] == json!(true)).map(|p| p["content"].as_str().unwrap()).collect();
    assert_eq!(marked, ["<h1 class='book-name'>Translation Words (en)</h1>", "<h1 class='book-name'>Translation Words (ceb)</h1>"]);
    let ceb = r.parts.iter().find(|p| p["content"] == json!("<h1 class='book-name'>Translation Words (ceb)</h1>")).unwrap();
    assert_eq!(ceb["is_rtl"], json!(false));
}

#[test]
fn a_right_to_left_language_has_a_right_to_left_heading_and_entries() {
    let r = run(&[("ar", "tw")], json!({"tw": [tw("ar", true)]}), "lbo", "include", "fixed", "as_built");
    let flags: Vec<bool> = r.parts.iter().map(|p| p["is_rtl"].as_bool().unwrap()).collect();
    assert_eq!(r.contents()[0], "<h1 class='book-name'>Translation Words</h1>");
    assert!(flags[..2].iter().all(|f| *f), "{flags:?}");
}

// ---------------------------------------------------------------- the Proposed look

#[test]
fn a_request_with_a_bible_gets_the_heading_1_with_a_page_break_and_the_entries_in_the_look() {
    let r = with_bible("include", "lbo", "fixed", "proposed_look");
    let c = r.contents();
    let at = c.iter().position(|p| p.starts_with("<h1 class=\"resource-title page-break-before\">Translation Words</h1>")).unwrap_or_else(|| panic!("{c:?}"));
    assert_ne!(c[at - 1], "<p class=\"line-space\"></p>", "the page break is the space before it");
    // the entry's first lines are where the word is used (the backlinks: tests/tw_backlinks.rs); the rest of it is what it was
    let defs = entries(&r).replace("<h4>Used in</h4>\n<p class=\"indented\">Jude <a href=\"#use-en-jud-1-abraham\">1</a></p>\n", "");
    assert!(defs.starts_with("<h2 id=\"en-abraham\">Abraham</h2>\n<h4>Definition:</h4>\n<p class=\"indented\">A man.</p>\n<h4>Facts:</h4>\n<ul>\n<li class=\"bullet-3\">one</li>\n<li class=\"bullet-3\">nested</li>\n<li class=\"bullet-3\">two</li>\n</ul>\n<p>See also: <a class=\"doc-xref doc-tw-link\" href=\"#en-isaac\">Isaac</a></p>\n"), "{defs}");
    assert!(defs.contains("<blockquote><p>quote</p></blockquote>"), "an element the look has no rule for is kept: {defs}");
    assert!(defs.contains("<h2 id=\"en-isaac\">Isaac</h2>\n<p>A son.</p>"), "{defs}");
    assert!(!defs.contains("<li>") && !defs.contains("<h3"), "{defs}");
}

#[test]
fn a_request_of_translation_words_alone_has_the_same_look_without_a_page_break() {
    let r = words_only("include", "fixed", "proposed_look");
    let c = r.contents();
    assert_eq!(c[0], "<h1 class=\"resource-title\">Translation Words</h1>", "the first title of the document: nothing to break from");
    // with a Bible each entry says where it is used (the backlinks, tests/tw_backlinks.rs); with Translation Words alone there is no text to go back to, so nothing is added
    let with = entries(&with_bible("include", "lbo", "fixed", "proposed_look")).replace("<h4>Used in</h4>\n<p class=\"indented\">Jude <a href=\"#use-en-jud-1-abraham\">1</a></p>\n", "");
    assert_eq!(entries(&r), with, "the entries are the same as with a Bible");
    assert!(!entries(&r).contains("Used in"));
    assert!(!c.iter().any(|p| p.contains("line-space")), "{c:?}");
}

#[test]
fn the_definitions_are_classified_in_every_strategy_and_for_include_used() {
    for strategy in ["lbo", "blo", "lvo", "bvo"] {
        for mode in ["include", "include_used"] {
            let r = with_bible(mode, strategy, "fixed", "proposed_look");
            assert!(r.contents().iter().any(|c| c.starts_with("<h1 class=\"resource-title page-break-before\">Translation Words</h1>")), "{strategy} {mode}");
            assert!(entries(&r).starts_with("<h2 id=\"en-abraham\">Abraham</h2>"), "{strategy} {mode}");
        }
    }
}

#[test]
fn the_word_lists_of_the_chapters_are_as_they_were() {
    let with = with_bible("include", "lbo", "fixed", "proposed_look");
    // each word link's span has its own id (the target of the "Used in" link, tests/tw_backlinks.rs); the link and the text are as they were
    let list = with.contents().into_iter().find(|c| c.contains("<span id='use-en-jud-1-abraham'><a href='#en-abraham'>Abraham</a></span>")).expect("the chapter's word list");
    assert!(list.starts_with("<p class=\"tw-list\">"), "{list}");
    let parity = with_bible("include", "lbo", "as_built", "proposed_look");
    let old = parity.contents().into_iter().find(|c| c.contains("<span><a href='#en-abraham'>Abraham</a></span>")).unwrap();
    assert_eq!(list.replace(" id='use-en-jud-1-abraham'", ""), old, "the same list for the parity compat, but for the id");
}

#[test]
fn the_parity_compat_with_the_proposed_look_has_the_entries_at_the_levels_they_had() {
    // as_built compat has no heading 1 for the block: nothing marks the entries as definitions, so the look does not move them
    let r = with_bible("include", "lbo", "as_built", "proposed_look");
    assert!(!r.contents().iter().any(|c| c.contains("page-break-before")), "{:?}", r.contents());
}

#[test]
fn link_mode_is_byte_for_byte_what_it_was_in_the_look() {
    let fixed = with_bible("link", "lbo", "fixed", "proposed_look");
    let parity = with_bible("link", "lbo", "as_built", "proposed_look");
    assert_eq!(fixed.contents(), parity.contents());
    assert!(!fixed.contents().iter().any(|c| c.contains("page-break-before")));
}
