#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Footnotes and cross references: the reader keeps them, the verse text does not change, the caller numbers are Python's, and DOC's own HTML shape equals what the real
//! .NET sidecar and DOC's `clean_chapter_html` make of the same chapter (`fixtures/notes/python/`, written by `scripts/notes_python.py`), apart from the ids (unique in the
//! whole document here, per chapter in Python) and the plain link style (`class="doc-xref"`).

use doc_usfm::notes::{caller_text, chapter_html_doc, chapter_verses, entries, NoteIds, Shape};
use doc_usfm::usfm::{parse_book, ChapterModel, Run};
use fancy_regex::Regex;

fn fixture(rel: &str) -> String {
    std::fs::read_to_string(format!("{}/../../fixtures/notes/{rel}", env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn chapter(name: &str, number: u32) -> ChapterModel {
    parse_book(&fixture(&format!("{name}.usfm"))).chapters.into_iter().find(|c| c.number == number).unwrap_or_else(|| panic!("{name} has no chapter {number}"))
}

/// The ids of a document are `footnote-caller-{chapter}-{index}` here and `footnote-caller-{index}` in Python: the number is the note's place in the chapter in both. The link
/// style class is ours.
fn ours(html: &str) -> String {
    let id = Regex::new(r"footnote-(caller|target)-\d+-(\d+)").unwrap();
    id.replace_all(html, "footnote-$1-$2").replace(" class=\"doc-xref\"", "")
}

/// The block of notes: whitespace between and inside the tags is not compared (the sidecar writes line breaks where this writes none; HTML shows both alike).
fn block(html: &str) -> String {
    // a `\w` word entry inside a note stays a `span.word-entry` in Python's block (`clean_chapter_html` unwraps them only in the verses): the text is the same
    let words = Regex::new(r#"<span class="word-entry">(.*?)</span>"#).unwrap();
    let html = words.replace_all(html, "$1").to_string();
    let ws = Regex::new(r"\s+").unwrap();
    let tags = Regex::new(r"\s*(</?(?:div|hr|span|b)(?: [^>]*)?/?>)\s*").unwrap();
    let one = ws.replace_all(&html, " ");
    tags.replace_all(&one, "$1").trim().to_string()
}

fn python_chapter(name: &str, number: u32) -> String {
    fixture(&format!("python/{name}.ch{number}.html"))
}

fn python_verses(name: &str, number: u32) -> Vec<(String, String)> {
    serde_json::from_str(&fixture(&format!("python/{name}.ch{number}.verses.json"))).unwrap()
}

/// The part of Python's chapter before the notes (`</div>` of the chapter) and the notes.
fn split_notes(html: &str) -> (String, String) {
    let at = html.find("</div>\n<hr/>").map_or(html.len(), |i| i + "</div>\n".len());
    (html[..at].to_string(), html[at..].to_string())
}

#[test]
fn caller_text_is_pythons_the_position_for_plus_nothing_for_minus_the_character_otherwise() {
    assert_eq!(caller_text("+", 1), "1");
    assert_eq!(caller_text("+", 12), "12");
    assert_eq!(caller_text("-", 3), "");
    assert_eq!(caller_text("a", 4), "a");
    assert_eq!(caller_text("*", 4), "*");
}

#[test]
fn the_callers_of_a_chapter_count_by_position_footnotes_and_cross_references_apart() {
    // Python (the real sidecar) for `callers.usfm`: footnotes `+ - + a +` read 1, empty, 3, a, 5; cross references `+ - +` read 1, empty, 3
    let c = chapter("callers", 1);
    let es = entries(&c);
    let foot: Vec<&str> = es.iter().filter(|e| !e.note.is_cross_reference()).map(|e| e.shown.as_str()).collect();
    let xref: Vec<&str> = es.iter().filter(|e| e.note.is_cross_reference()).map(|e| e.shown.as_str()).collect();
    assert_eq!(foot, ["1", "", "3", "a", "5"]);
    assert_eq!(xref, ["1", "", "3"]);
    assert_eq!(es.iter().map(|e| e.index).collect::<Vec<_>>(), (1..=8).collect::<Vec<_>>());
    assert_eq!(es.iter().filter_map(|e| e.verse).collect::<Vec<_>>(), [0, 0, 0, 0, 0, 1, 1, 1]);
}

#[test]
fn the_count_starts_again_in_each_chapter() {
    let c2 = chapter("luk-1-2", 2);
    let shown: Vec<String> = entries(&c2).iter().map(|e| e.shown.clone()).collect();
    assert_eq!(shown, ["1", "", "*"], "luke 2: `+`, `-` and `*` callers");
    let c1 = chapter("luk-1-2", 1);
    assert_eq!(entries(&c1).iter().map(|e| (e.note.is_cross_reference(), e.shown.as_str())).collect::<Vec<_>>(), [(false, "1"), (false, "2"), (true, "")]);
}

#[test]
fn a_note_keeps_its_structure_marker_caller_and_parts() {
    let c = chapter("luk-1-2", 1);
    let notes: Vec<_> = c.blocks.iter().flat_map(|b| match b {
        doc_usfm::usfm::Block::Para { runs, .. } => runs.iter().filter_map(|r| if let Run::Note(n) = r { Some(n.clone()) } else { None }).collect::<Vec<_>>(),
        _ => Vec::new(),
    }).collect();
    assert_eq!(notes.len(), 3);
    assert_eq!((notes[0].marker.as_str(), notes[0].caller.as_str()), ("f", "+"));
    let parts: Vec<(&str, &str)> = notes[0].parts.iter().map(|p| (p.marker.as_str(), p.text.trim())).collect();
    assert_eq!(parts, [("fr", "1:2"), ("ft", "Or"), ("fqa", "servants of the word")]);
    assert!(notes[2].is_cross_reference());
    assert_eq!(notes[2].parts.iter().map(|p| (p.marker.as_str(), p.text.trim())).collect::<Vec<_>>(), [("xo", "1:3"), ("xt", "Acts 1:1")]);
}

/// STET and Passages read `text` and `text_doc`: a note changes neither.
#[test]
fn the_verse_text_is_the_text_without_the_notes_as_it_always_was() {
    let c = chapter("luk-1-2", 1);
    let v = &c.verses[1];
    assert_eq!(v.text, "just as those who from the beginning were eyewitnesses. handed down to us.");
    assert_eq!(v.text_doc, v.text);
    assert_eq!(v.note_pieces, ["just as those who from the beginning were eyewitnesses.", "handed down to us."]);
    // a verse with no note has no pieces
    assert!(c.verses[0].note_pieces.is_empty());
    // the same chapter with its notes taken out of the source reads the same
    let plain = parse_book(&fixture("luk-1-2.usfm").replace("\\f + \\fr 1:2 \\ft Or \\fqa servants of the word\\f*", ""));
    assert_eq!(plain.chapters[0].verses[1].text, v.text);
}

#[test]
fn a_verse_that_is_only_a_note_keeps_it_closed_or_not() {
    for name in ["mrk-15-unclosed", "mrk-15-closed"] {
        let c = chapter(name, 15);
        let es = entries(&c);
        assert_eq!(es.len(), 1, "{name}");
        assert_eq!((es[0].verse, es[0].shown.as_str()), (Some(1), "1"), "{name}: verse 28, the second of the chapter");
        assert_eq!(c.verses[1].note_pieces, ["", ""], "{name}");
        assert_eq!(c.verses[1].text, "", "{name}");
        let parts: Vec<(&str, String)> = es[0].note.parts.iter().map(|p| (p.marker.as_str(), p.text.trim().to_string())).collect();
        assert_eq!(parts, [("ft", "The best ancient copies do not have Mark 15:28,".to_string()), ("fqa", "The scripture was fulfilled that says, 'He was counted with the lawless ones.'".to_string())], "{name}");
    }
}

/// The differential check against the real sidecar: each chapter's DOC-shape HTML and each verse's, against what DOC's own code made of the sidecar's HTML.
fn same_as_python(name: &str, number: u32) {
    let c = chapter(name, number);
    let ids = NoteIds::default();
    let (want_text, want_notes) = split_notes(&python_chapter(name, number));
    let got = chapter_html_doc(&c, &ids);
    let (got_text, got_notes) = split_notes(&ours(&got));
    assert_eq!(got_text, want_text, "{name} chapter {number}: the chapter's text\n{got}");
    assert_eq!(block(&got_notes), block(&want_notes), "{name} chapter {number}: the notes after it\n{got}");
    let rows = chapter_verses(&c, &ids, Shape::Doc);
    let want = python_verses(name, number);
    assert_eq!(rows.len(), want.len(), "{name} chapter {number}: the verses");
    for (row, (label, html)) in rows.iter().zip(&want) {
        assert_eq!(&row.label, label);
        assert_eq!(ours(&row.html), *html, "{name} {number}:{label}");
    }
}

#[test]
fn luke_closed_notes_and_a_cross_reference_equal_pythons() {
    same_as_python("luk-1-2", 1);
    same_as_python("luk-1-2", 2);
}

#[test]
fn mark_15_28_the_note_closed_or_not_equals_pythons() {
    same_as_python("mrk-15-unclosed", 15);
    same_as_python("mrk-15-closed", 15);
}

#[test]
fn every_kind_of_caller_equals_pythons() {
    same_as_python("callers", 1);
}

/// Real text: the Indonesian Jude (Alkitab Yang Terbuka) has ten footnotes in its first chapter, with the caller before a comma, before a full stop, before a word, and a
/// verse that ends with its note; the excerpt is rebuilt from DOC's real output for that book and gives the same verses from the sidecar.
#[test]
fn real_notes_in_the_indonesian_jude_equal_pythons() {
    same_as_python("id-jud-excerpt", 1);
}

#[test]
fn the_ids_are_unique_in_the_whole_document() {
    let a = NoteIds::new(&["en", "ulb", "luk"]);
    let b = NoteIds::new(&["en", "ulb", "mrk"]);
    let c = NoteIds::new(&["es-419", "ulb", "luk"]);
    let luke1 = chapter("luk-1-2", 1);
    let luke2 = chapter("luk-1-2", 2);
    let mut seen = std::collections::BTreeSet::new();
    for (ids, ch) in [(&a, &luke1), (&a, &luke2), (&b, &luke1), (&c, &luke1)] {
        let html = chapter_html_doc(ch, ids);
        let re = Regex::new(r#" id="([^"]+)""#).unwrap();
        for m in re.captures_iter(&html) {
            let id = m.unwrap().get(1).unwrap().as_str().to_string();
            assert!(seen.insert(id.clone()), "{id} is written twice");
        }
    }
    assert!(seen.contains("footnote-caller-en-ulb-luk-1-1") && seen.contains("footnote-target-en-ulb-luk-2-1") && seen.contains("footnote-caller-es-419-ulb-luk-1-2"), "{seen:?}");
    // every link has its target
    let html = chapter_html_doc(&luke2, &a);
    assert!(html.contains("href=\"#footnote-target-en-ulb-luk-2-1\"") && html.contains("id=\"footnote-target-en-ulb-luk-2-1\""));
}

#[test]
fn a_chapter_without_a_note_is_what_it_always_was() {
    let c = chapter("luk-1-2", 1);
    let no_notes = ChapterModel { blocks: c.blocks.iter().map(|b| match b {
        doc_usfm::usfm::Block::Para { marker, runs } => doc_usfm::usfm::Block::Para { marker: marker.clone(), runs: runs.iter().filter(|r| !matches!(r, Run::Note(_))).cloned().collect() },
        other => other.clone(),
    }).collect(), ..c.clone() };
    assert_eq!(chapter_html_doc(&no_notes, &NoteIds::default()), doc_usfm::usfm::chapter_html_plain(no_notes.number, &no_notes.verses, no_notes.has_p));
    for row in chapter_verses(&no_notes, &NoteIds::default(), Shape::Doc) {
        assert!(row.notes.is_empty());
    }
}

/// `\fe`, `\ef` and `\ex` are notes here; the sidecar breaks the chapter on them (a named difference, `docs/COMPARISON.md`).
#[test]
fn endnotes_and_extended_notes_are_notes() {
    let c = chapter("kinds", 3);
    let es = entries(&c);
    assert_eq!(es.iter().map(|e| (e.note.marker.as_str(), e.shown.as_str())).collect::<Vec<_>>(), [("fe", "1"), ("ef", "2"), ("f", "3")]);
    assert_eq!(c.verses[0].text, "For God so loved the world, that he gave his only Son, that whoever believes in him should not perish.");
    let html = chapter_html_doc(&c, &NoteIds::new(&["en", "ulb", "jhn"]));
    assert!(html.contains("An endnote about the world.") && html.contains("An extended footnote.") && html.contains("An ordinary footnote."), "{html}");
}
