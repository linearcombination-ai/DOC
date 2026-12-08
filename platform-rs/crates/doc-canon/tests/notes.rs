#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The look's chapter (the Word file and the PDF) with its notes: the caller where the note stood (with the space the source had there), the notes after the chapter's text as
//! `p.doc-note` paragraphs, footnotes first and then cross references, ids that are unique in the whole document, and the verse layouts' rows.

use doc_canon::look::{ulb_chapter_html, ulb_chapter_html_with, UlbOptions};
use doc_canon::notes::{chapter_verses, NoteIds, Shape};
use doc_canon::usfm::{parse_book, ChapterModel};

fn chapter(name: &str, number: u32) -> ChapterModel {
    let src = std::fs::read_to_string(format!("{}/../../fixtures/notes/{name}.usfm", env!("CARGO_MANIFEST_DIR"))).unwrap();
    parse_book(&src).chapters.into_iter().find(|c| c.number == number).unwrap()
}

fn luke_ids() -> NoteIds {
    NoteIds::new(&["en", "ulb", "luk"])
}

#[test]
fn luke_1_the_caller_stands_where_the_note_was_and_the_space_after_it_is_kept() {
    let html = ulb_chapter_html_with(&chapter("luk-1-2", 1), &UlbOptions::default(), &luke_ids());
    let want = concat!(
        "<p class=\"ulb-chapter-num\">1</p>\n",
        "<p class=\"ulb-text\"><sup class=\"vn\">1</sup>Many have undertaken to compile an account of the things that have been fulfilled among us, ",
        "<sup class=\"vn\">2</sup>just as those who from the beginning were eyewitnesses.",
        "<sup class=\"doc-note-caller\" id=\"footnote-caller-en-ulb-luk-1-1\"><a class=\"doc-xref\" href=\"#footnote-target-en-ulb-luk-1-1\">1</a></sup> handed down to us. ",
        "<sup class=\"vn\">3</sup>It seemed good to me also, most excellent Theophilus,",
        "<sup class=\"doc-note-caller\" id=\"footnote-caller-en-ulb-luk-1-2\"><a class=\"doc-xref\" href=\"#footnote-target-en-ulb-luk-1-2\">2</a></sup> to write it out in order.",
        "<sup class=\"doc-note-caller\"></sup>",
        "<sup class=\"vn\">4</sup>so that you may know the certainty of the things you were taught.</p>\n",
        "<p class=\"doc-note\"><sup class=\"doc-note-caller\" id=\"footnote-target-en-ulb-luk-1-1\"><a class=\"doc-xref\" href=\"#footnote-caller-en-ulb-luk-1-1\">1</a></sup> <b class=\"doc-note-ref\">1:2</b> Or <i>servants of the word</i></p>\n",
        "<p class=\"doc-note\"><sup class=\"doc-note-caller\" id=\"footnote-target-en-ulb-luk-1-2\"><a class=\"doc-xref\" href=\"#footnote-caller-en-ulb-luk-1-2\">2</a></sup> <b class=\"doc-note-ref\">1:3</b> The Greek word means <i>most excellent</i></p>\n",
        "<p class=\"doc-note\"><b class=\"doc-note-ref\">1:3</b> Acts 1:1</p>\n",
    );
    // the cross reference's caller is empty (`\x -`): the look writes none, so `sup.doc-note-caller` above is a mistake of this expectation
    let want = want.replace("<sup class=\"doc-note-caller\"></sup>", "");
    assert_eq!(html, want);
}

/// The Luke defect the scout found: the Word and PDF path joined the text on both sides of a note without the space the source had (`eyewitnesses.handed`, `Theophilus,to`).
#[test]
fn the_text_on_both_sides_of_a_note_is_not_run_together() {
    let html = ulb_chapter_html(&chapter("luk-1-2", 1), &UlbOptions::default());
    assert!(html.contains("</sup> handed down to us."), "{html}");
    assert!(html.contains("</sup> to write it out in order."), "{html}");
    assert!(!html.contains("eyewitnesses.handed") && !html.contains("Theophilus,to"), "{html}");
}

#[test]
fn a_chapter_with_no_note_is_the_html_it_always_was() {
    let c = chapter("luk-1-2", 1);
    let stripped = doc_canon::usfm::ChapterModel {
        blocks: c
            .blocks
            .iter()
            .map(|b| match b {
                doc_canon::usfm::Block::Para { marker, runs } => doc_canon::usfm::Block::Para { marker: marker.clone(), runs: runs.iter().filter(|r| !matches!(r, doc_canon::usfm::Run::Note(_))).cloned().collect() },
                other => other.clone(),
            })
            .collect(),
        ..c
    };
    let html = ulb_chapter_html(&stripped, &UlbOptions::default());
    assert!(!html.contains("doc-note") && !html.contains("footnote"), "{html}");
    assert!(html.starts_with("<p class=\"ulb-chapter-num\">1</p>\n<p class=\"ulb-text\"><sup class=\"vn\">1</sup>Many have undertaken"), "{html}");
}

#[test]
fn mark_15_28_verse_28_is_its_number_and_a_caller_and_the_note_follows_the_chapter() {
    for name in ["mrk-15-unclosed", "mrk-15-closed"] {
        let html = ulb_chapter_html_with(&chapter(name, 15), &UlbOptions::default(), &NoteIds::new(&["en", "ulb", "mrk"]));
        assert!(
            html.contains("<sup class=\"vn\">28</sup><sup class=\"doc-note-caller\" id=\"footnote-caller-en-ulb-mrk-15-1\"><a class=\"doc-xref\" href=\"#footnote-target-en-ulb-mrk-15-1\">1</a></sup>") && html.contains("<sup class=\"vn\">29</sup>Those passing by mocked him."),
            "{name}: {html}"
        );
        assert!(
            html.ends_with("<p class=\"doc-note\"><sup class=\"doc-note-caller\" id=\"footnote-target-en-ulb-mrk-15-1\"><a class=\"doc-xref\" href=\"#footnote-caller-en-ulb-mrk-15-1\">1</a></sup> The best ancient copies do not have Mark 15:28, <i>The scripture was fulfilled that says, 'He was counted with the lawless ones.'</i></p>\n"),
            "{name}: {html}"
        );
    }
}

#[test]
fn the_ids_are_unique_in_the_document_two_chapters_two_books() {
    let a = ulb_chapter_html_with(&chapter("luk-1-2", 1), &UlbOptions::default(), &luke_ids()) + &ulb_chapter_html_with(&chapter("luk-1-2", 2), &UlbOptions::default(), &luke_ids());
    let b = ulb_chapter_html_with(&chapter("mrk-15-closed", 15), &UlbOptions::default(), &NoteIds::new(&["en", "ulb", "mrk"]));
    let all = a + &b;
    let mut ids = Vec::new();
    for piece in all.split(" id=\"").skip(1) {
        ids.push(piece.split('"').next().unwrap().to_string());
    }
    let mut sorted = ids.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), ids.len(), "{ids:?}");
    assert!(ids.iter().any(|i| i == "footnote-caller-en-ulb-luk-2-1") && ids.iter().any(|i| i == "footnote-target-en-ulb-luk-1-2"));
}

#[test]
fn the_verse_layouts_get_each_verses_notes_for_themselves() {
    let rows = chapter_verses(&chapter("luk-1-2", 1), &luke_ids(), Shape::Look);
    assert_eq!(rows.iter().map(|r| r.label.as_str()).collect::<Vec<_>>(), ["1", "2", "3", "4"]);
    assert!(rows[0].notes.is_empty() && rows[3].notes.is_empty());
    assert_eq!(rows[0].html, "<span class=\"verse\">\nMany have undertaken to compile an account of the things that have been fulfilled among us, \n</span>");
    assert!(rows[1].html.contains("eyewitnesses.\n<sup class=\"doc-note-caller\" id=\"footnote-caller-en-ulb-luk-1-1\"><a class=\"doc-xref\" href=\"#footnote-target-en-ulb-luk-1-1\">1</a></sup> handed down to us."), "{}", rows[1].html);
    assert_eq!(rows[1].notes, "<p class=\"doc-note\"><sup class=\"doc-note-caller\" id=\"footnote-target-en-ulb-luk-1-1\"><a class=\"doc-xref\" href=\"#footnote-caller-en-ulb-luk-1-1\">1</a></sup> <b class=\"doc-note-ref\">1:2</b> Or <i>servants of the word</i></p>\n");
    // verse 3 has a footnote and a cross reference: the footnote first, as in the chapter layouts
    assert!(rows[2].notes.starts_with("<p class=\"doc-note\"><sup class=\"doc-note-caller\" id=\"footnote-target-en-ulb-luk-1-2\">") && rows[2].notes.ends_with("<b class=\"doc-note-ref\">1:3</b> Acts 1:1</p>\n"), "{}", rows[2].notes);
    // Mark 15:28 is a verse of a caller and nothing else; the note is under it
    let mrk = chapter_verses(&chapter("mrk-15-unclosed", 15), &NoteIds::new(&["en", "ulb", "mrk"]), Shape::Look);
    assert_eq!(mrk[1].label, "28");
    assert!(mrk[1].html.starts_with("<span class=\"verse\">\n\n<sup class=\"doc-note-caller\" id=\"footnote-caller-en-ulb-mrk-15-1\">"), "{}", mrk[1].html);
    assert!(mrk[1].notes.contains("The best ancient copies do not have Mark 15:28,"));
    assert!(mrk[0].notes.is_empty());
}
