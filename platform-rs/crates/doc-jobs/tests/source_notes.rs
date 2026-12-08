#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The in-document notes about the chapters whose source text has a problem a reader can see (task `doc-rs-findings-notes-doc`, captain, 2026-12-08): the right note in the
//! right chapter (one note per chapter, effects in the captain's order, none for cosmetic findings), none for a clean Bible, none and no change at all with the findings
//! setting off, the same note in the Word document, the PDF's HTML and DOC's own HTML, and its place in a right-to-left document and a right-to-left label set.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use doc_jobs::core_stage::{run_core_with_readers, CoreResult};
use doc_jobs::pipeline::{label_sets, look_body, note_draft_findings, note_language, parse, prepare, prepare_with, prepare_with_findings, Parsed, RepoInfo};
use doc_l10n::{shipped_store, Approval, LabelSet, Labeler, SourceNoteWords};
use doc_lookup::reader::{MemRepo, RepoReader};
use serde_json::{json, Value};

/// A book with the defects of the census, one chapter each (the same sample `doc-usfm`'s tests report on): chapter 1 an unknown marker, 2 a verse twice and out of order, 3 a
/// verse number glued to its word, 4 no `\v` at all (bare numbers), 5 bare `v 2`, 6 HTML and merge-conflict lines and then chapter 6 again, 7 a glued number and an out-of-order
/// verse in one chapter, 8 clean (seven notes: chapters 2 to 7, the repeated 6 included).
const DEFECTIVE: &str = concat!(
    "\\id JUD\n\\c 1\n\\p\n",
    "\\v 1 First verse.\n",
    "\\2 Second verse.\n",
    "\\v3 Third verse.\n",
    "\\v 4 Fourth verse.\n",
    "\\c 2\n\\p\n",
    "\\v 1 One\n\\v 2 Two\n\\v 2 Two again\n\\v 4 Four\n\\v 3 Three after four\n",
    "\\c 3\n\\p\n",
    "\\v 1 Vaho one\n\\v 2Vaho two\n\\v 3 Three\n",
    "\\c 4\n\\p\n1 First. 2 Second. 3 Third. 4 Fourth.\n",
    "\\c 5\n\\p\n",
    "\\v 1 One.\nv 2 Two.\nv 3 Three.\nv 4 Four.\n",
    "\\c 6\n\\p\n\\v 1 One </br><b>Title</b>\n<<<<<<< HEAD\n\\v 2 Two\n=======\n\\v 2 Deux\n>>>>>>> 4f3c2b1\n",
    "\\c 6\n\\p\n\\v 1 Again\n",
    "\\c 7\n\\p\n\\v 1 One\n\\v 2Vaho two\n\\v 4 Four\n\\v 3 Three after four\n",
    "\\c 8\n\\p\n\\v 1 One\n\\v 2 Two\n\\v 3 Three\n",
);

const CLEAN: &str = "\\id JUD\n\\h Jude\n\\c 1\n\\s5\n\\p\n\\v 1 First verse.\n\\v 2 Second verse.\n\\v 3 Third verse.\n\\c 2\n\\p\n\\v 1 One.\n\\v 2 Two.\n";

const GENERAL: &str = "This comes from the source resource, not from DOC. DOC printed the text as the resource has it.";
const RUN_TOGETHER: &str = "Some verse numbers in this book are not written in the form the text format requires, so some verses are printed run together.";
const NO_NUMBERS: &str = "The verse numbers of this chapter are not marked in the source text, so it is printed without them.";
const IRREGULAR: &str = "Some verses of this chapter are missing, repeated or out of order in the source text.";
const UNCLOSED: &str = "A note in this chapter is not closed in the source text, so the text after it is printed in the note, not in the verse.";

struct Setup {
    raw: Value,
    infos: Vec<RepoInfo>,
    readers: HashMap<String, Arc<dyn RepoReader>>,
}

fn setup(lang: &str, direction: &str, usfm: &str, strategy: &str) -> Setup {
    let segment = format!("{lang}_jud_text_reg");
    let infos = vec![RepoInfo { index: 0, url: format!("https://content.example.invalid/nbtt/{segment}"), segment: segment.clone(), resource_type: "reg".into(), lang_name: "Test".into(), localized_lang_name: "Test".into(), direction: direction.into() }];
    let mut readers: HashMap<String, Arc<dyn RepoReader>> = HashMap::new();
    readers.insert(segment, Arc::new(MemRepo::new().with("51-JUD.usfm", usfm)));
    let raw = json!({"assembly_strategy_kind": strategy, "document_request_source": "ui", "resource_requests": [{"lang_code": lang, "resource_type": "reg", "book_code": "jud"}]});
    Setup { raw, infos, readers }
}

fn labels_of(s: &Setup, labeler: &Labeler) -> BTreeMap<String, LabelSet> {
    label_sets(labeler, &prepare(&s.raw).unwrap().valid)
}

fn words(labeler: &Labeler, s: &Setup) -> SourceNoteWords {
    let p = prepare(&s.raw).unwrap();
    labeler.source_note_words(&note_language(&labels_of(s, labeler), &p.valid))
}

fn parse_book(s: &Setup, notes: Option<&SourceNoteWords>) -> Parsed {
    let p = prepare(&s.raw).unwrap();
    parse(&p, &s.infos, &s.readers, true, false, &labels_of(s, &Labeler::shipped()), notes).expect("the parse stage runs")
}

fn notes_by_chapter(parsed: &Parsed) -> Vec<(u64, Option<String>)> {
    parsed.books["usfm"][0]["chapters"].as_array().unwrap().iter().map(|c| (c[0].as_u64().unwrap(), c[1].get("note").and_then(Value::as_str).map(str::to_string))).collect()
}

fn html(text: &str) -> String {
    format!("<p class=\"verse-notice\">{text}</p>")
}

fn en() -> Labeler {
    Labeler::shipped()
}

#[test]
fn a_defective_sample_gets_the_right_note_in_the_right_chapter() {
    let s = setup("xx", "ltr", DEFECTIVE, "lbo");
    let w = words(&en(), &s);
    let parsed = parse_book(&s, Some(&w));
    let got = notes_by_chapter(&parsed);
    let want = |text: Option<String>| text.map(|t| html(&t));
    assert_eq!(
        got,
        vec![
            (1, None), // an unknown marker is a cosmetic finding: no note
            (2, want(Some(format!("{GENERAL} {IRREGULAR}")))), // a verse twice and out of order
            (3, want(Some(format!("{GENERAL} {RUN_TOGETHER}")))), // a number glued to its word
            (4, want(Some(format!("{GENERAL} {NO_NUMBERS}")))), // no verse marker in the chapter
            (5, want(Some(format!("{GENERAL} {NO_NUMBERS}")))), // bare verse numbers
            (6, want(Some(format!("{GENERAL} {IRREGULAR}")))), // the chapter repeated (HTML and the conflict lines are cosmetic)
            (6, want(Some(format!("{GENERAL} {IRREGULAR}")))),
            (7, want(Some(format!("{GENERAL} {RUN_TOGETHER} {IRREGULAR}")))), // two effects: a second sentence, in the captain's order
            (8, None),
        ],
        "{got:#?}"
    );
    // one note per chapter even when several findings touch it: chapter 2 has two findings (duplicate and out of order) and one note
    assert_eq!(parsed.source_notes_shown, 7);
    // the text of every chapter is the source's: the note is in its own field, never in the chapter's content or verses
    let off = parse_book(&s, None);
    let strip = |p: &Parsed| -> Value {
        let mut books = p.books.clone();
        for c in books["usfm"][0]["chapters"].as_array_mut().unwrap() {
            c[1].as_object_mut().unwrap().remove("note");
        }
        books
    };
    assert_eq!(strip(&parsed), off.books, "with the notes taken away the books are exactly the books of the findings setting off");
    assert!(!parsed.books["usfm"].to_string().contains("not from DOC") || parsed.books["usfm"][0]["chapters"].as_array().unwrap().iter().all(|c| !c[1]["content"].as_str().unwrap().contains("source resource")));
}

#[test]
fn a_clean_bible_gets_no_note_and_no_source_finding() {
    let s = setup("xx", "ltr", CLEAN, "lbo");
    let w = words(&en(), &s);
    let parsed = parse_book(&s, Some(&w));
    assert!(notes_by_chapter(&parsed).iter().all(|(_, n)| n.is_none()), "{:?}", notes_by_chapter(&parsed));
    assert_eq!(parsed.source_notes_shown, 0);
    assert!(parsed.findings.iter().all(|f| f["origin"] != "source"), "{:?}", parsed.findings);
    assert!(!parsed.books.to_string().contains("\"note\""));
    // and no part of the assembled document carries a notice
    let out = run_core_with_readers(&s.raw, &s.infos, &[], &s.readers, "proposed_look", true, false, &labels_of(&s, &en()), Some(&w), true).unwrap();
    assert!(!out.parts.to_string().contains("verse-notice"));
}

#[test]
fn with_the_findings_setting_off_there_is_no_note_no_source_finding_and_the_same_documents() {
    let s = setup("xx", "ltr", DEFECTIVE, "lbo");
    let labels = labels_of(&s, &en());
    let off = run_core_with_readers(&s.raw, &s.infos, &[], &s.readers, "proposed_look", true, false, &labels, None, true).unwrap();
    assert!(!off.parts.to_string().contains("verse-notice"));
    assert_eq!(off.source_notes_shown, 0);
    assert!(off.findings.as_array().unwrap().iter().all(|f| f["origin"] != "source"), "nothing about the source text is collected with the setting off");
    // the parts with the setting on are the parts with it off, plus the note parts and nothing else
    let w = words(&en(), &s);
    let on = run_core_with_readers(&s.raw, &s.infos, &[], &s.readers, "proposed_look", true, false, &labels, Some(&w), true).unwrap();
    let without_notes: Vec<&Value> = on.parts.as_array().unwrap().iter().filter(|p| !p["content"].as_str().unwrap().contains("verse-notice")).collect();
    assert_eq!(on.parts.as_array().unwrap().len() - without_notes.len(), 7);
    assert_eq!(Value::Array(without_notes.into_iter().cloned().collect()), off.parts, "the setting adds the notes to the document and changes nothing else");
    // the findings setting is part of the key: on with English words is DOC's own key (the golden keys, the Python stack's), off is told apart by `_nf`
    let own = prepare(&s.raw).unwrap().key;
    let key_off = prepare_with_findings(&en(), false, &s.raw).unwrap().key;
    let key_on = prepare_with_findings(&en(), true, &s.raw).unwrap().key;
    assert_eq!(key_on, own, "the product's default key is DOC's own for English notes");
    assert_eq!(key_off, format!("{own}_nf"), "a document made without the notes never shares a key with one made with them");
    // a draft language's notes are another key (read only under the approval switch)
    let draft = Labeler::with_store(shipped_store(Approval::Draft));
    let fr = setup("fr", "ltr", DEFECTIVE, "lbo").raw;
    let required = prepare_with_findings(&Labeler::with_store(shipped_store(Approval::Required)), true, &fr).unwrap().key;
    let drafted = prepare_with_findings(&draft, true, &fr).unwrap().key;
    assert_ne!(required, drafted);
    let plain = prepare_with(&draft, &fr).unwrap().key;
    assert!(drafted.starts_with(&plain) && drafted[plain.len()..].starts_with("_n") && drafted.len() == plain.len() + 10, "{plain} {drafted}");
    assert!(prepare_with_findings(&draft, false, &fr).unwrap().key.ends_with("_nf"));
}

/// The parts of the document in `structure`, and the contents of the parts that are notes.
fn note_parts(out: &CoreResult) -> Vec<(usize, Value)> {
    out.parts.as_array().unwrap().iter().enumerate().filter(|(_, p)| p["content"].as_str().unwrap().contains("verse-notice")).map(|(i, p)| (i, p.clone())).collect()
}

#[test]
fn the_note_is_a_part_of_its_own_after_the_sections_heading_and_before_the_chapters_text() {
    let s = setup("xx", "ltr", DEFECTIVE, "lbo");
    let w = words(&en(), &s);
    let out = run_core_with_readers(&s.raw, &s.infos, &[], &s.readers, "proposed_look", true, false, &labels_of(&s, &en()), Some(&w), true).unwrap();
    let parts = out.parts.as_array().unwrap();
    let notes = note_parts(&out);
    assert_eq!(notes.len(), 7);
    for (i, p) in &notes {
        assert_eq!(p["content"].as_str().unwrap().matches("<p ").count(), 1, "one paragraph");
        assert!(parts[i - 1]["content"].as_str().unwrap().contains("resource-title"), "the heading of the section comes right before the note: {}", parts[i - 1]["content"]);
        let next = parts[i + 1]["content"].as_str().unwrap();
        assert!(next.starts_with("<p class=\"ulb-chapter-num\">"), "the chapter's own part (its drop cap number) comes right after: {next}");
        assert_eq!(p["is_rtl"], false);
    }
    // the chapter that follows the second note (chapter 2's is the first) is chapter 3
    let (at, _) = &notes[1];
    assert!(parts[at + 1]["content"].as_str().unwrap().contains(">3</p>") && parts[at + 1]["content"].as_str().unwrap().contains("2Vaho"));
    // a chapter with no note has no note part before it: chapter 1 follows its section heading directly
    let first_chapter = parts.iter().position(|p| p["content"].as_str().unwrap().starts_with("<p class=\"ulb-chapter-num\">1</p>")).unwrap();
    assert!(parts[first_chapter - 1]["content"].as_str().unwrap().contains("resource-title"), "{}", parts[first_chapter - 1]["content"]);
}

#[test]
fn the_verse_layouts_put_the_note_before_the_first_verse_of_the_chapter() {
    for strategy in ["lvo", "bvo"] {
        let s = setup("xx", "ltr", DEFECTIVE, strategy);
        let w = words(&en(), &s);
        let out = run_core_with_readers(&s.raw, &s.infos, &[], &s.readers, "proposed_look", true, false, &labels_of(&s, &en()), Some(&w), true).unwrap();
        let parts = out.parts.as_array().unwrap();
        let notes = note_parts(&out);
        // chapters 4 and 5 have verses of their own in the model (bare numbers are not verses); chapter 4 has none, so no part exists for it to start
        assert!(!notes.is_empty(), "{strategy}");
        for (i, p) in &notes {
            let content = p["content"].as_str().unwrap();
            assert!(content.contains(GENERAL), "{strategy}: {content}");
            assert!(parts[i + 1]["content"].as_str().unwrap().contains("verse"), "{strategy}: the first verse of the chapter follows the note: {}", parts[i + 1]["content"]);
            assert!(parts[i - 1]["content"].as_str().unwrap().contains("resource-title"), "{strategy}: after the section heading");
        }
        // the first note is chapter 2's, before its verse 1
        let (first_at, _) = &notes[0];
        assert!(parts[*first_at + 1]["content"].as_str().unwrap().contains("One"), "{strategy}");
    }
}

#[test]
fn the_by_chapter_layout_puts_one_note_before_each_affected_chapter_of_the_language() {
    let s = setup("xx", "ltr", DEFECTIVE, "blo");
    let w = words(&en(), &s);
    let out = run_core_with_readers(&s.raw, &s.infos, &[], &s.readers, "proposed_look", true, false, &labels_of(&s, &en()), Some(&w), true).unwrap();
    // by chapter the book is walked from chapter 1 to its last number: a repeated chapter number is one chapter there (its first), so the repeat has no part of its own
    let notes = note_parts(&out);
    assert!(notes.len() >= 5 && notes.len() <= 7, "{}", notes.len());
    let parts = out.parts.as_array().unwrap();
    for (i, _) in &notes {
        assert!(parts[i + 1]["content"].as_str().unwrap().contains("ulb-chapter-num"));
    }
}

#[test]
fn dochs_own_html_carries_the_same_note_with_its_look_written_on_the_paragraph() {
    let s = setup("xx", "ltr", DEFECTIVE, "lbo");
    let w = words(&en(), &s);
    let labels = labels_of(&s, &en());
    let p = prepare(&s.raw).unwrap();
    let parsed = parse(&p, &s.infos, &s.readers, false, true, &labels, Some(&w)).unwrap();
    let notes = notes_by_chapter(&parsed);
    let note3 = notes[2].1.clone().unwrap();
    assert!(note3.starts_with("<p class=\"verse-notice\" style=\"font-size:9pt;font-style:italic;color:#767676\">"), "{note3}");
    assert!(note3.contains(GENERAL) && note3.contains(RUN_TOGETHER));
    // the same sentences as the Word document's note, whatever the shape
    let docx_note = notes_by_chapter(&parse_book(&s, Some(&w)))[2].1.clone().unwrap();
    assert_eq!(note3.replace(" style=\"font-size:9pt;font-style:italic;color:#767676\"", ""), docx_note);
    // through the interleaver and the HTML structure the note is a part of the document, before the chapter's div
    let out = run_core_with_readers(&s.raw, &s.infos, &[], &s.readers, "as_built", false, true, &labels, Some(&w), true).unwrap();
    let hit = note_parts(&out);
    assert_eq!(hit.len(), 7);
    let parts = out.parts.as_array().unwrap();
    assert!(parts[hit[0].0 + 1]["content"].as_str().unwrap().contains("class=\"chapter\""));
}

#[test]
fn the_pdfs_html_carries_the_notes_the_word_document_is_made_from() {
    // the PDF in the docx's look is made from the very parts the Word document is made from (the Word writer's own tests are in `doc-docx/tests/chapter_note.rs`)
    let s = setup("xx", "ltr", DEFECTIVE, "lbo");
    let w = words(&en(), &s);
    let out = run_core_with_readers(&s.raw, &s.infos, &[], &s.readers, "proposed_look", true, false, &labels_of(&s, &en()), Some(&w), true).unwrap();
    let body = look_body(&out.parts, false);
    assert_eq!(body.matches("class=\"verse-notice\"").count(), 7, "{body}");
    assert_eq!(body.matches(GENERAL).count(), 7);
    let html = doc_look::html::pdf_document_dir(&body, "Jude", "A", "B", 2026, None, None, false);
    assert!(html.contains("p.verse-notice"), "the look's rule for the notice is in the PDF's CSS");
}

fn rtl_labeler() -> Labeler {
    Labeler::with_store(shipped_store(Approval::Draft))
}

#[test]
fn a_right_to_left_book_has_its_note_in_a_right_to_left_part_and_an_arabic_label_set_writes_arabic_words() {
    // an Arabic Bible (heart language right to left), English labels: English words in a part of the chapter's own direction
    let s = setup("arb", "rtl", DEFECTIVE, "lbo");
    let english = Labeler::with_store(shipped_store(Approval::Required));
    let w = words(&english, &s);
    assert_eq!(w.language, "en");
    let out = run_core_with_readers(&s.raw, &s.infos, &[], &s.readers, "proposed_look", true, false, &labels_of(&s, &english), Some(&w), true).unwrap();
    let notes = note_parts(&out);
    assert_eq!(notes.len(), 7);
    assert!(notes.iter().all(|(_, p)| p["is_rtl"] == true), "the note is a part of the chapter's own direction");
    // the PDF wraps those parts right to left
    let body = look_body(&out.parts, false);
    assert!(body.contains(GENERAL));
    // the same document with an Arabic label set (a draft, read under the switch): Arabic words, the note's part is still the chapter's own, and the PDF's page is right to left
    // with the upright notice
    let labeler = rtl_labeler();
    let w = words(&labeler, &s);
    assert_eq!(w.language, "arb");
    assert!(w.draft);
    let labels = labels_of(&s, &labeler);
    assert_eq!(labels["arb"].language, "arb");
    let out = run_core_with_readers(&s.raw, &s.infos, &[], &s.readers, "proposed_look", true, false, &labels, Some(&w), true).unwrap();
    let notes = note_parts(&out);
    assert_eq!(notes.len(), 7);
    assert!(notes.iter().all(|(_, p)| p["is_rtl"] == true && p["content"].as_str().unwrap().contains(&w.general)));
    let body = look_body(&out.parts, true);
    assert!(body.contains(&w.general));
    let page = doc_look::html::pdf_document_dir(&body, "Jude", "A", "B", 2026, None, Some("ar"), true);
    assert!(page.contains("dir=\"rtl\"") || page.contains("dir=rtl"), "{}", &page[..page.len().min(300)]);
    assert!(page.contains("html[dir=rtl] p.verse-notice { font-style: normal; }"));
}

#[test]
fn an_arabic_label_set_over_a_left_to_right_book_puts_its_note_in_a_left_to_right_part() {
    let s = setup("arb", "ltr", DEFECTIVE, "lbo");
    let labeler = rtl_labeler();
    let w = words(&labeler, &s);
    let out = run_core_with_readers(&s.raw, &s.infos, &[], &s.readers, "proposed_look", true, false, &labels_of(&s, &labeler), Some(&w), true).unwrap();
    let notes = note_parts(&out);
    assert_eq!(notes.len(), 7);
    assert!(notes.iter().all(|(_, p)| p["is_rtl"] == false && p["content"].as_str().unwrap().contains(&w.general)));
}

#[test]
fn notes_written_from_a_draft_are_disclosed_by_the_one_finding_every_machine_drafted_label_has() {
    // `fr` has approved labels; under the approval switch the five sentences of the notes come from its machine draft. The label set is not marked draft (its own words are
    // approved text), so the document says it itself, once, and only when a note was written
    let labeler = rtl_labeler();
    let s = setup("fr", "ltr", DEFECTIVE, "lbo");
    let valid = prepare(&s.raw).unwrap().valid;
    let labels = labels_of(&s, &labeler);
    let w = words(&labeler, &s);
    assert!(w.draft && w.language == "fr");
    let marked_already = labels["fr"].draft;
    let f = note_draft_findings(&labels, &valid, Some(&w), 3);
    if marked_already {
        assert!(f.is_empty(), "a label set that is already marked says it itself: {f:?}");
    } else {
        assert_eq!(f.len(), 1, "{f:?}");
        assert_eq!((f[0]["code"].as_str(), f[0]["severity"].as_str(), f[0]["lang"].as_str()), (Some("labels_used_draft"), Some("info"), Some("fr")));
    }
    // no note written: nothing to disclose; English words: nothing to disclose; the setting off: no words at all
    assert!(note_draft_findings(&labels, &valid, Some(&w), 0).is_empty());
    assert!(note_draft_findings(&labels, &valid, None, 3).is_empty());
    let english = words(&Labeler::with_store(shipped_store(Approval::Required)), &s);
    assert!(note_draft_findings(&labels, &valid, Some(&english), 3).is_empty());
}

/// The shape of Mark 15:28 with verse text after the missing `\\f*` in the same verse (chapter 1), a clean chapter (2), and a chapter that is run together, out of order and has an
/// unclosed note (3): footnotes print in Bible documents and the parser ends a note at the next verse or chapter marker, so what follows the missing `\\f*` in its verse is in the note.
const UNCLOSED_NOTE: &str = concat!(
    "\\id JUD\n\\c 1\n\\p\n",
    "\\v 27 They crucified two robbers with him.\n",
    "\\v 28 He was counted among them. \\f + \\ft The best ancient copies do not have this verse, \\fqa The scripture was fulfilled that says, 'He was counted with the lawless ones.' And this is the rest of the verse, after the note.\n",
    "\\v 29 Those passing by mocked him.\n",
    "\\v 30 Save yourself, and come down.\n",
    "\\c 2\n\\p\n\\v 1 One.\n\\v 2 Two.\n",
    "\\c 3\n\\p\n\\v 1 One\n\\v 2Vaho two \\f + \\ft Open note and its text\n\\v 4 Four\n\\v 3 Three after four\n",
);

const REST_OF_THE_VERSE: &str = "And this is the rest of the verse, after the note.";

#[test]
fn an_unclosed_note_has_its_own_fourth_sentence_and_the_document_prints_what_it_says() {
    let s = setup("xx", "ltr", UNCLOSED_NOTE, "lbo");
    let w = words(&en(), &s);
    assert_eq!(w.unclosed_note, UNCLOSED);
    let parsed = parse_book(&s, Some(&w));
    let got = notes_by_chapter(&parsed);
    assert_eq!(
        got,
        vec![
            (1, Some(html(&format!("{GENERAL} {UNCLOSED}")))), // the finding `unclosed-note`: one effect, one sentence after the general one
            (2, None),
            (3, Some(html(&format!("{GENERAL} {RUN_TOGETHER} {IRREGULAR} {UNCLOSED}")))), // three findings, three effects, ONE note with three sentences, in the order of the code
        ],
        "{got:#?}"
    );
    assert_eq!(parsed.source_notes_shown, 2);
    // the claim of the sentence, checked on the document: the rest of verse 28 is in the note (the notes part of the chapter), not in the verse's paragraph, and the verses
    // after the unclosed note (29, 30) are in their own place, whole
    let out = run_core_with_readers(&s.raw, &s.infos, &[], &s.readers, "proposed_look", true, false, &labels_of(&s, &en()), Some(&w), true).unwrap();
    let parts = out.parts.as_array().unwrap();
    let chapter_one = parts.iter().map(|p| p["content"].as_str().unwrap()).find(|c| c.contains("They crucified two robbers")).expect("chapter 1 is in the document");
    let (verses, notes) = chapter_one.split_once("class=\"doc-note\"").unwrap_or_else(|| panic!("the chapter has its note part: {chapter_one}"));
    assert!(!verses.contains(REST_OF_THE_VERSE), "the rest of verse 28 is not in the verse: {verses}");
    assert!(notes.contains(REST_OF_THE_VERSE), "it is printed in the note: {notes}");
    assert!(verses.contains("He was counted among them."), "the verse's own text before the note stays in the verse: {verses}");
    for (n, text) in [(29, "Those passing by mocked him."), (30, "Save yourself, and come down.")] {
        assert!(verses.contains(text) && !notes.contains(text), "verse {n} is in the verses and not in the note: {chapter_one}");
    }
    // the same in the verse layouts, where the note stands under its verse: the verse's paragraph has not the rest of it, the note has it
    for strategy in ["lvo", "bvo"] {
        let s = setup("xx", "ltr", UNCLOSED_NOTE, strategy);
        let out = run_core_with_readers(&s.raw, &s.infos, &[], &s.readers, "proposed_look", true, false, &labels_of(&s, &en()), Some(&words(&en(), &s)), true).unwrap();
        let all: String = out.parts.as_array().unwrap().iter().map(|p| p["content"].as_str().unwrap()).collect::<Vec<_>>().join("\n");
        assert_eq!(all.matches(REST_OF_THE_VERSE).count(), 1, "{strategy}: the rest of the verse is printed once");
        let before = &all[..all.find(REST_OF_THE_VERSE).unwrap()];
        let (note_at, verse_at) = (before.rfind("doc-note"), before.rfind("class=\"verse\""));
        assert!(note_at.is_some() && note_at > verse_at, "{strategy}: it is in a note, after the last verse paragraph before it: {before}");
        assert!(all.contains(UNCLOSED), "{strategy}: the note of the chapter says so");
    }
}

#[test]
fn the_unclosed_note_is_the_last_effect_and_a_chapter_with_several_effects_has_one_note() {
    use doc_jobs::source_notes::{chapter_effects, effect_of, Effects};
    let mut e = Effects::default();
    effect_of("unclosed-note", &mut e);
    assert_eq!(e, Effects { unclosed_note: true, ..Effects::default() });
    // every code of the four effects, in one chapter, is one entry
    for code in ["verse-number-glued", "verse-number-bare", "verse-duplicate", "unclosed-note"] {
        effect_of(code, &mut e);
    }
    assert!(e.run_together && e.no_verse_numbers && e.irregular && e.unclosed_note && e.any());
    // a cosmetic finding is still no effect
    let mut none = Effects::default();
    for code in ["unknown-marker", "html-in-text", "merge-conflict-marker", "unclosed-char", "designator-malformed"] {
        effect_of(code, &mut none);
    }
    assert!(!none.any());
    // the words: all four effects make one note: the general sentence once, then run together, no numbers, irregular, unclosed in that order
    let w = en().source_note_words("en");
    let text = w.note(e.run_together, e.no_verse_numbers, e.irregular, e.unclosed_note).unwrap();
    assert_eq!(text, format!("{GENERAL} {RUN_TOGETHER} {NO_NUMBERS} {IRREGULAR} {UNCLOSED}"));
    assert_eq!(text.matches(GENERAL).count(), 1);
    assert!(chapter_effects(&[]).is_empty());
}
