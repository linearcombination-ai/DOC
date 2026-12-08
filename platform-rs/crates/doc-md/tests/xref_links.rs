#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The links in the notes of Translation Notes (captain, 2026-12-08): a reference to another note and a Translation Words link in a note introduction are working
//! links where their target is in the document, plain text where it is not (the link text is never changed), and the setting that turns the links off makes every one
//! of them plain text. The readers' side: the marked anchor, the id the note carries, the count of what could not be a link.

use std::collections::BTreeMap;

use doc_md::links::{ReaderCompat, Req};
use doc_md::readers::{read_books, Dto, ReadBooks, ReaderSettings};
use doc_model::model::Direction;
use doc_model::tree::{Tree, TreeData};

const NOTE_WITH_LINKS: &str = "A note that refers to other notes: ([Jude 1:4](../01/04.md)).\n\nAnd without parentheses: see [Jude 1:4](../01/04.md).\n\nAnd with the rc form: [Jude 1:4](rc://en/tn/help/jud/01/04).\n";
const NOTE_WITH_DEAD_LINKS: &str = "A note that is not there: ([Jude 1:99](../01/99.md)).\n\nWithout parentheses: see [Jude 1:99](../01/99.md).\n\nThe rc form: [Jude 1:98](rc://en/tn/help/jud/01/98).\n\nA book that is not in the document: ([Luke 1:5](../../luk/01/05.md)).\n\nA link out of the document: <https://example.org/page>.\n";
const INTRO: &str = "# Introduction\n\nThe words: [[rc://en/tw/dict/bible/kt/holyspirit]] and [[rc://en/tw/dict/bible/names/jude]].\n\nSee also (See: [Holy Spirit](../kt/holyspirit.md)).\n";

fn tree() -> Tree {
    let mut tree = Tree::default();
    let files: Vec<String> = ["jud/01/01.md", "jud/01/02.md", "jud/01/04.md", "jud/01/intro.md", "jud/front/intro.md"].iter().map(|f| (*f).to_string()).collect();
    let mut texts = BTreeMap::new();
    texts.insert("jud/01/01.md".to_string(), Some(NOTE_WITH_LINKS.to_string()));
    texts.insert("jud/01/02.md".to_string(), Some(NOTE_WITH_DEAD_LINKS.to_string()));
    texts.insert("jud/01/04.md".to_string(), Some("The note that is there.\n".to_string()));
    texts.insert("jud/01/intro.md".to_string(), Some(INTRO.to_string()));
    texts.insert("jud/front/intro.md".to_string(), Some(INTRO.to_string()));
    tree.add_dir("en_tn", &TreeData { files, texts: texts.into_iter().collect() });
    let files: Vec<String> = ["bible/kt/holyspirit.md", "bible/names/jude.md"].iter().map(|f| (*f).to_string()).collect();
    let mut texts = BTreeMap::new();
    texts.insert(files[0].clone(), Some("# Holy Spirit, Spirit of God\n\nThe spirit.\n".to_string()));
    texts.insert(files[1].clone(), Some("# Jude\n\nA man.\n".to_string()));
    tree.add_dir("en_tw", &TreeData { files, texts: texts.into_iter().collect() });
    tree
}

fn read(xref_links: bool) -> ReadBooks {
    let types = ["tn", "tw"];
    let dtos: Vec<Dto> = types
        .iter()
        .map(|t| Dto { lang_code: "en".into(), lang_name: "English".into(), resource_type: (*t).into(), resource_type_name: String::new(), book_code: "jud".into(), lang_direction: Direction::Ltr, dir: format!("en_{t}") })
        .collect();
    let reqs: Vec<Req> = dtos.iter().map(|d| Req { lang_code: d.lang_code.clone(), resource_type: d.resource_type.clone(), book_code: "jud".into() }).collect();
    let settings = ReaderSettings { generate_docx: true, show_tn_book_intro: true, compat: ReaderCompat::fixed(), xref_links, heading_names: BTreeMap::new(), own_names: BTreeMap::new() };
    read_books(&dtos, &reqs, &tree(), &settings).expect("reads")
}

fn verse(rb: &ReadBooks, label: &str) -> String {
    rb.tn[0].chapters.0[0].1.verses.iter().find(|v| v.label.raw == label).unwrap().html.clone()
}

fn intros(rb: &ReadBooks) -> [String; 2] {
    [rb.tn[0].chapters.0[0].1.intro_html.clone(), rb.tn[0].book_intro.clone()]
}

/// The text of the HTML: its tags taken out.
fn text(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

const LINK_1_4: &str = "<a class=\"doc-xref\" href=\"#en-065-ch-001-v-004\">Jude 1:4</a>";

#[test]
fn a_reference_to_a_note_that_exists_is_a_marked_link_and_the_note_carries_the_id() {
    let rb = read(true);
    let v = verse(&rb, "01");
    // all three shapes are links to the same note: with parentheses, without, the rc form
    assert_eq!(v.matches(LINK_1_4).count(), 3, "{v}");
    assert!(verse(&rb, "04").starts_with("<h4 id=\"en-065-ch-001-v-004\">Jude 1:4</h4>"), "{}", verse(&rb, "04"));
    // the other notes carry the id of their own verse; nothing was counted dead for the note that exists
    assert!(verse(&rb, "01").starts_with("<h4 id=\"en-065-ch-001-v-001\">"));
    assert!(!rb.xref_dead.iter().any(|f| f.samples.iter().any(|s| s.contains("en-065-ch-001-v-004"))), "{:?}", rb.xref_dead);
}

#[test]
fn a_reference_that_cannot_be_a_link_is_its_text_and_is_one_counted_finding() {
    let rb = read(true);
    let v = verse(&rb, "02");
    assert!(!v.contains("<a href=\"../") && !v.contains("<a class=\"doc-xref\""), "no link to a note that is not there: {v}");
    for t in ["Jude 1:99", "Jude 1:98", "Luke 1:5"] {
        assert!(v.contains(t), "the link text {t} stays: {v}");
    }
    // a link out of the document is as the note wrote it
    assert!(v.contains("<a href=\"https://example.org/page\">https://example.org/page</a>"), "{v}");
    // one finding for the language and the resource type, a count, the first three samples
    assert_eq!(rb.xref_dead.len(), 1, "{:?}", rb.xref_dead);
    let f = &rb.xref_dead[0];
    assert_eq!((f.code, f.lang.as_deref(), f.resource.as_deref(), f.count), (doc_model::model::FindingCode::XrefDeadInOutput, Some("en"), Some("tn"), Some(4)));
    assert_eq!(f.samples.len(), 3);
    // what each sample says: the text of the link and what it pointed at
    assert!(f.samples.contains(&"Jude 1:99 (#en-065-ch-001-v-099: note file missing)".to_string()), "{:?}", f.samples);
    assert!(f.samples.contains(&"Luke 1:5 (../../luk/01/05.md)".to_string()), "{:?}", f.samples);
}

#[test]
fn a_translation_words_link_in_an_introduction_points_at_the_entry_by_its_file_name() {
    let rb = read(true);
    for intro in intros(&rb) {
        // the target is the file stem (what the entry's heading is the id of), the text is the entry's word: `Holy Spirit` has a space and capitals the id has not
        assert!(intro.contains("<a class=\"doc-xref\" href=\"#en-holyspirit\">Holy Spirit</a>"), "{intro}");
        assert!(intro.contains("<a class=\"doc-xref\" href=\"#en-jude\">Jude</a>"), "{intro}");
        assert!(!intro.contains("](#"), "no literal markdown left: {intro}");
    }
}

#[test]
fn the_off_setting_makes_every_link_of_the_notes_plain_text_and_says_nothing() {
    let rb = read(false);
    for v in [verse(&rb, "01"), verse(&rb, "02"), verse(&rb, "04")] {
        assert!(!v.contains("<a href=\"#") && !v.contains("doc-xref") && !v.contains("<a href=\"../"), "{v}");
    }
    for intro in intros(&rb) {
        assert!(!intro.contains("<a ") && !intro.contains("](#"), "{intro}");
        assert!(intro.contains("Holy Spirit") && intro.contains("Jude"), "{intro}");
    }
    assert!(!verse(&rb, "04").contains(" id=\"en-065"), "no target ids when the links are off: {}", verse(&rb, "04"));
    assert!(rb.xref_dead.is_empty(), "off: nothing to report: {:?}", rb.xref_dead);
    // an external link is still a link
    assert!(verse(&rb, "02").contains("<a href=\"https://example.org/page\">https://example.org/page</a>"));
}

#[test]
fn the_text_of_the_notes_is_the_same_with_the_links_on_and_off() {
    let (on, off) = (read(true), read(false));
    for label in ["01", "02", "04"] {
        assert_eq!(text(&verse(&on, label)), text(&verse(&off, label)), "{label}");
    }
    for (a, b) in intros(&on).iter().zip(intros(&off).iter()) {
        assert_eq!(text(a), text(b));
    }
}
