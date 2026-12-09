#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! A word link of a chapter's Translation Words list goes to the entry of that word, in every shape of an article's file name and title the real repositories have. The shape that
//! failed: es-419's Translation Words has an article `groan (3).md` (a space and brackets in its file stem), so the entry's id was `es-419-groan (3)`; the look cut the id at the
//! space (`id="es-419-groan`, the quote never closed) and the Word writer, reading the tag to its closing `>`, took the entries after it, up to the next quote that balanced, for
//! the attributes of one heading: those entries were gone from the Word file and every id they had (`es-419-name`, `es-419-time`, ...) sat on the heading that came after them.
//!
//! Asked here, in the parts the look gives (what the PDF and the Word file are both made from): every attribute of every tag is well formed, an id has no white space, every list
//! link `#id` has exactly one entry heading with that id and the heading is the link's word, and a word with no heading to carry an id is plain text. The Python-parity compat
//! (`as_built`) writes the stem as it was.

use doc_interleave::run_json;
use serde_json::{json, Value};

/// (word, file, article HTML as the reader writes it).
fn articles() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        ("Gemido", "bible/other/groan (3).md", "<h3>Gemido</h3><h4>Definición:</h4><p>Un sonido bajo.</p>"),
        ("Gemir", "bible/other/groan.md", "<h3>Gemir</h3><p>Hacer un gemido.</p>"),
        ("Nombre", "bible/kt/name.md", "<h3>Nombre, nombres</h3><h4>Definición:</h4><p>El nombre.</p>"),
        ("Tiempo", "bible/other/time.md", "<h3>Tiempo</h3><p>El tiempo.</p>"),
        ("Pagano", "bible/other/pagan.md", "<h3>Pagano, Gentil</h3><p>Un pagano.</p>"),
        ("culpa", "bible/other/guilt.md", "<h3>culpa, culpable</h3><p>La culpa.</p>"),
        ("Ángel", "bible/kt/angel.md", "<h3>Ángel, ángeles</h3><p>Un ángel.</p>"),
        ("Pan & Vino", "bible/other/breadwine.md", "<h3>Pan &amp; Vino</h3><p>Pan y vino.</p>"),
        ("Dios' Casa", "bible/kt/godshouse.md", "<h3>Dios' Casa</h3><p>La casa.</p>"),
        ("Sin título", "bible/other/untitled.md", "<p>An article whose first line is not its title.</p>"),
    ]
}

fn tw() -> Value {
    let pairs: Vec<Value> = articles().into_iter().map(|(w, p, c)| json!({"localized_word": w, "path": p, "content": c})).collect();
    json!({"lang_code": "es-419", "lang_name": "Español", "resource_type_name": "Palabras de traducción", "resource_type": "tw", "lang_direction": "ltr", "name_content_pairs": pairs})
}

fn mateo() -> Value {
    let words = ["gemido", "gemir", "nombre", "tiempo", "pagano", "culpa", "ángel", "pan & vino", "dios' casa", "sin título"];
    let text: String = words.iter().map(|w| format!("<span>{w} </span>")).collect();
    let verses: Vec<Value> = words.iter().enumerate().map(|(i, w)| json!([(i + 1).to_string(), format!("<span>{w}</span>")])).collect();
    json!({"usfm": [{"lang_code": "es-419", "lang_name": "Español", "book_code": "mat", "national_book_name": "Mateo", "resource_type_name": "Biblia", "resource_type": "ulb",
                     "chapters": [[1, {"content": format!("<p>{text}</p>"), "verses": verses}]]}],
            "tw": [tw()]})
}

fn run(compat: &str, structure: &str, mode: &str) -> Vec<String> {
    let resources = json!([{"lang_code": "es-419", "resource_type": "ulb", "book_code": "mat"}, {"lang_code": "es-419", "resource_type": "tw", "book_code": "mat"}]);
    let input = json!({
        "request": {"assembly_strategy_kind": "blo", "document_request_source": "ui", "tw_mode": mode, "resource_requests": resources},
        "books": mateo(), "bug_compat": compat, "structure": structure, "xref_links": true, "labels": {},
    });
    let out: Value = serde_json::from_str(&run_json(&input.to_string())).unwrap();
    assert_eq!(out["ok"], json!(true), "{out}");
    out["parts"].as_array().unwrap().iter().map(|p| p["content"].as_str().unwrap().to_string()).collect()
}

/// The start tags of an HTML text, as text up to their `>` read the way the Word writer reads a tag (a quote opens a value that runs to the same quote): a tag whose quotes do not
/// balance is returned with `!` before it.
fn start_tags(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    let b = html.as_bytes();
    while i < b.len() {
        if b[i] == b'<' && b.get(i + 1).is_some_and(u8::is_ascii_alphabetic) {
            let mut quote = None;
            let mut j = i;
            while j < b.len() {
                match (quote, b[j]) {
                    (None, b'>') => break,
                    (None, q @ (b'"' | b'\'')) => quote = Some(q),
                    (Some(q), c) if c == q => quote = None,
                    _ => {}
                }
                j += 1;
            }
            let tag = &html[i..j.min(html.len())];
            // a start tag does not run across a block: an element's name is inside the tag's first word
            out.push(if tag.contains('\n') || tag.contains("</") { format!("!{tag}") } else { tag.to_string() });
            i = j;
        }
        i += 1;
    }
    out
}

fn attr(tag: &str, name: &str, quote: char) -> Option<String> {
    let open = format!(" {name}={quote}");
    let at = tag.find(&open)? + open.len();
    Some(tag[at..at + tag[at..].find(quote)?].to_string())
}

/// `(id, heading text)` of every `<h2 id=...>` of the parts.
fn entries(parts: &[String]) -> Vec<(String, String)> {
    let all = parts.concat();
    let mut out = Vec::new();
    let mut rest = all.as_str();
    while let Some(i) = rest.find("<h2 id=\"") {
        let after = &rest[i + 8..];
        let id = after[..after.find('"').unwrap()].to_string();
        let text_at = after.find('>').unwrap() + 1;
        out.push((id, after[text_at..text_at + after[text_at..].find("</h2>").unwrap()].to_string()));
        rest = &after[text_at..];
    }
    out
}

#[test]
fn every_tag_of_the_look_is_well_formed_and_no_id_has_white_space() {
    for mode in ["include", "include_used"] {
        let parts = run("fixed", "proposed_look", mode);
        for tag in start_tags(&parts.concat()) {
            assert!(!tag.starts_with('!'), "{mode}: a tag whose quote never closes: {tag}");
            if let Some(id) = attr(&tag, "id", '"').or_else(|| attr(&tag, "id", '\'')) {
                assert!(!id.chars().any(char::is_whitespace) && !id.contains(['(', ')']), "{mode}: an id with white space or a bracket: {id:?} in {tag}");
            }
        }
    }
}

#[test]
fn every_list_link_goes_to_the_entry_of_its_own_word_and_a_word_with_no_heading_is_plain_text() {
    for mode in ["include", "include_used"] {
        let parts = run("fixed", "proposed_look", mode);
        let entries = entries(&parts);
        let list = parts.iter().find(|p| p.contains("class=\"tw-list\"")).expect("the chapter's word list");
        let mut linked = 0;
        for tag_and_text in list.split("<a href='#").skip(1) {
            let target = &tag_and_text[..tag_and_text.find('\'').unwrap()];
            let word = &tag_and_text[tag_and_text.find('>').unwrap() + 1..tag_and_text.find("</a>").unwrap()];
            let holders: Vec<&(String, String)> = entries.iter().filter(|(id, _)| id == target).collect();
            assert_eq!(holders.len(), 1, "{mode}: the link {word:?} goes to #{target}, which {} entries have", holders.len());
            let heading = holders[0].1.replace("&amp;", "&").replace("&quot;", "\"");
            let words: Vec<&str> = heading.split(',').map(str::trim).collect();
            assert!(words.contains(&word), "{mode}: the link {word:?} goes to the entry {heading:?}");
            linked += 1;
        }
        assert_eq!(linked, 9, "{mode}: the nine words that have a heading are links: {list}");
        // the article that does not start with its title has no heading to carry an id: its word is text, not a link to nowhere
        assert!(list.contains("<span>Sin título</span>"), "{mode}: {list}");
        assert!(!list.contains("sin-titulo") && !list.contains("untitled"), "{mode}: no link and no id for it: {list}");
        // the entries named in the captain's hand test are in the document, each once
        for id in ["es-419-name", "es-419-time", "es-419-pagan", "es-419-guilt", "es-419-groan", "es-419-groan--3-"] {
            assert_eq!(entries.iter().filter(|(i, _)| i == id).count(), 1, "{mode}: entry {id}");
        }
    }
}

#[test]
fn the_python_parity_compat_writes_the_stem_as_it_was() {
    let all = run("as_built", "as_built", "include").concat();
    assert!(all.contains("<h3 id=\"es-419-groan (3)\">Gemido"), "the parity compat keeps the stem: {all}");
    assert!(all.contains("<span><a href='#es-419-groan (3)'>Gemido</a></span>"));
    assert!(!all.contains("groan--3-"));
}
