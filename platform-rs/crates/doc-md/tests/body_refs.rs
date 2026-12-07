#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Book names inside the text of notes and questions (`Rom 12:18`, `(Jude 1:8)`): the visible text of a reference takes the language's own name for the
//! book, nothing else changes (links' targets, numbers, English, a language with no name).

use std::collections::BTreeMap;

use doc_md::bookrefs::localize_book_refs;
use doc_md::links::{ReaderCompat, Req};
use doc_md::readers::{heading_book_name, read_books, Dto, ReaderSettings};
use doc_model::model::{Direction, NoteBook};
use doc_model::tree::{Tree, TreeData};

fn names(list: &[(&str, &str)]) -> BTreeMap<String, String> {
    list.iter().map(|(c, n)| ((*c).to_string(), (*n).to_string())).collect()
}

fn ur() -> BTreeMap<String, String> {
    names(&[("rom", "रोमियों"), ("jud", "यहूदाह"), ("1jn", "१ यूहन्ना"), ("jhn", "यूहन्ना"), ("psa", "ज़बूर"), ("mat", "मत्ती"), ("sng", "ग़ज़ल")])
}

fn loc(html: &str) -> String {
    localize_book_refs(html, &ur())
}

#[test]
fn full_names_abbreviations_and_codes_followed_by_chapter_and_verse_are_replaced() {
    assert_eq!(loc("<p>See Romans 12:18 and Rom 12:18 and Rom. 12:18; ROM 12:18, rom 12:18-19.</p>"), "<p>See रोमियों 12:18 and रोमियों 12:18 and रोमियों 12:18; रोमियों 12:18, रोमियों 12:18-19.</p>");
    assert_eq!(loc("<p>(Jude 1:8)</p>"), "<p>(यहूदाह 1:8)</p>");
    assert_eq!(loc("<p>MAT 5:3 and Matt 5:3 and Matthew 5:3</p>"), "<p>मत्ती 5:3 and मत्ती 5:3 and मत्ती 5:3</p>");
    assert_eq!(loc("<p>Psalm 23:1, Ps 23:1, Psalms 23:1</p>"), "<p>ज़बूर 23:1, ज़बूर 23:1, ज़बूर 23:1</p>");
    assert_eq!(loc("<p>Song of Solomon 2:1</p>"), "<p>ग़ज़ल 2:1</p>");
}

#[test]
fn numbered_books_take_their_whole_name_and_are_not_split_into_the_number_and_the_other_book() {
    assert_eq!(loc("<p>1 John 3:4 and 1John 3:4 and 1 Jn 3:4, then John 3:16</p>"), "<p>१ यूहन्ना 3:4 and १ यूहन्ना 3:4 and १ यूहन्ना 3:4, then यूहन्ना 3:16</p>");
    // 2 John has no name here: the text stays and `John` inside it is not turned into the name of John
    assert_eq!(loc("<p>2 John 1:3</p>"), "<p>2 John 1:3</p>");
}

#[test]
fn digits_spacing_and_punctuation_after_the_name_stay_as_written() {
    assert_eq!(loc("<p>Rom 12 : 18</p>"), "<p>रोमियों 12 : 18</p>");
    assert_eq!(loc("<p>Rom ١٢:١٨ and Rom ۱۲: ۱۸</p>"), "<p>रोमियों ١٢:١٨ and रोमियों ۱۲: ۱۸</p>");
    assert_eq!(loc("<p>Rom\u{a0}12:18</p>"), "<p>रोमियों\u{a0}12:18</p>");
}

#[test]
fn only_references_are_rewritten_not_every_occurrence_of_a_name() {
    let s = "<p>John the Baptist; the book of Jude; Mark my words; a job to do; Acts of kindness; Rom 12 alone; Romans.</p>";
    assert_eq!(loc(s), s);
    // inside a word
    assert_eq!(loc("<p>Prom 12:18 and xRom 12:18 and Romans12:18</p>"), "<p>Prom 12:18 and xRom 12:18 and Romans12:18</p>");
}

#[test]
fn nothing_inside_a_tag_changes_only_the_text_of_a_link() {
    let s = "<p><a href=\"../../rom/12/17.md\" title=\"Rom 12:18\" id=\"jud 1:8\">Rom 12:18</a> and <a href=\"https://x.org/Jude 1:8\">Jude 1:8</a> <!-- Rom 1:1 --></p>";
    assert_eq!(
        loc(s),
        "<p><a href=\"../../rom/12/17.md\" title=\"Rom 12:18\" id=\"jud 1:8\">रोमियों 12:18</a> and <a href=\"https://x.org/Jude 1:8\">यहूदाह 1:8</a> <!-- Rom 1:1 --></p>"
    );
    // the rc:// path or an anchor shown as text is not a reference (no chapter:verse after a name)
    assert_eq!(loc("<p>rc://*/ta/man/translate/figs-metaphor and #jud-1-8</p>"), "<p>rc://*/ta/man/translate/figs-metaphor and #jud-1-8</p>");
}

#[test]
fn no_names_means_the_input_byte_for_byte_and_a_name_is_escaped() {
    let s = "<p>Rom 12:18 and Jude 1:8</p>";
    assert_eq!(localize_book_refs(s, &BTreeMap::new()), s);
    // a book with no name stays; one with a blank name stays
    assert_eq!(localize_book_refs(s, &names(&[("rom", "  ")])), s);
    assert_eq!(localize_book_refs(s, &names(&[("rom", "A&B <c>")])), "<p>A&amp;B &lt;c&gt; 12:18 and Jude 1:8</p>");
}

#[test]
fn a_right_to_left_name_ending_in_latin_keeps_its_mark_between_name_and_number() {
    let fenced = heading_book_name("یہوداہ Jude", true);
    let out = localize_book_refs("<p>(Jude 1:8)</p>", &names(&[("jud", &fenced)]));
    assert_eq!(out, format!("<p>(یہوداہ Jude\u{200F} 1:8)</p>"));
}

// ---- through the readers: tn, tnc intros and tq

const NOTE: &str = "# Note title\n\nSee [Rom 12:18](../../rom/12/17.md) and (Jude 1:8) in the text. Rom 12:18 is not Romans.\n";

fn tree(lang: &str) -> Tree {
    let mut tree = Tree::default();
    for t in ["tn", "tq"] {
        let dir = format!("{lang}_{t}");
        let files: Vec<String> = ["jud/01/03.md", "jud/01/01.md", "jud/01/intro.md", "jud/front/intro.md"].iter().map(|f| (*f).to_string()).collect();
        let texts = files.iter().map(|f| (f.clone(), Some(NOTE.to_string()))).collect();
        tree.add_dir(&dir, &TreeData { files, texts });
    }
    tree
}

fn read(lang: &str, body: &[(&str, &str, &str)]) -> (NoteBook, NoteBook) {
    let dtos: Vec<Dto> = ["tn", "tq"]
        .iter()
        .map(|t| Dto { lang_code: lang.into(), lang_name: "Test".into(), resource_type: (*t).into(), resource_type_name: String::new(), book_code: "jud".into(), lang_direction: Direction::Ltr, dir: format!("{lang}_{t}") })
        .collect();
    let reqs: Vec<Req> = dtos.iter().map(|d| Req { lang_code: d.lang_code.clone(), resource_type: d.resource_type.clone(), book_code: "jud".into() }).collect();
    let body_names = body.iter().map(|(l, b, n)| (((*l).to_string(), (*b).to_string()), (*n).to_string())).collect();
    let settings = ReaderSettings { generate_docx: true, show_tn_book_intro: true, compat: ReaderCompat::fixed(), xref_links: false, heading_names: BTreeMap::new(), body_names };
    let rb = read_books(&dtos, &reqs, &tree(lang), &settings).expect("reads");
    (rb.tn[0].clone(), rb.tq[0].clone())
}

fn verse(b: &NoteBook, label: &str) -> String {
    b.chapters.0[0].1.verses.iter().find(|v| v.label.raw == label).unwrap().html.clone()
}

#[test]
fn the_text_of_a_tn_verse_intro_and_a_tq_verse_takes_the_names_and_the_link_target_stays() {
    let (tn, tq) = read("qxr", &[("qxr", "rom", "रोमियों"), ("qxr", "jud", "यहूदाह")]);
    for h in [verse(&tn, "03"), verse(&tq, "03")] {
        assert!(h.contains(">रोमियों 12:18</a>"), "{h}");
        assert!(h.contains("(यहूदाह 1:8)"), "{h}");
        assert!(h.contains("रोमियों 12:18 is not Romans."), "{h}");
        assert!(!h.contains("Rom 12:18") && !h.contains("Jude 1:8"), "{h}");
        // the link keeps its target
        assert!(h.contains("href=\"../../rom/12/17.md\""), "{h}");
    }
    assert!(tn.chapters.0[0].1.intro_html.contains("(यहूदाह 1:8)"), "{}", tn.chapters.0[0].1.intro_html);
    assert!(tn.book_intro.contains("(यहूदाह 1:8)"), "book_intro={:?} chapters={}", tn.book_intro, tn.chapters.0.len());
}

#[test]
fn english_and_a_language_without_names_are_byte_for_byte_as_before() {
    let (tn0, tq0) = read("qxr", &[]);
    let (tn1, tq1) = read("qxr", &[("qxn", "jud", "X"), ("qxn", "rom", "Y")]);
    assert_eq!(verse(&tn0, "03"), verse(&tn1, "03"));
    assert_eq!(verse(&tq0, "03"), verse(&tq1, "03"));
    assert!(verse(&tn0, "03").contains("Jude 1:8") && verse(&tn0, "03").contains("Rom 12:18"));
    let (en, _) = read("en", &[("en", "jud", "Judas"), ("en", "rom", "Romanos")]);
    assert!(verse(&en, "03").contains("(Jude 1:8)") && verse(&en, "03").contains("Rom 12:18"));
    let (en_us, _) = read("en-US", &[("en-US", "jud", "Judas")]);
    assert!(verse(&en_us, "03").contains("(Jude 1:8)"));
}
