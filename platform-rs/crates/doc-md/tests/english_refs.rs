#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! References in the source text of notes, questions and words (`Rom 12:18`, `(Jude 1:8)`) written with an English book name: found and counted, never changed.
//! (Captain: DOC localizes what it generates, leaves what the resource wrote, and reports the English names in non-English source text.)

use std::collections::BTreeMap;

use doc_md::bookrefs::{find_english_refs, in_english_where_language_has_a_name, BookRef};
use doc_md::links::{ReaderCompat, Req};
use doc_md::readers::{read_books, Dto, EnglishRefs, ReadBooks, ReaderSettings};
use doc_model::model::Direction;
use doc_model::tree::{Tree, TreeData};

fn refs(html: &str) -> Vec<String> {
    find_english_refs(html).into_iter().map(|r| r.reference).collect()
}

fn names(list: &[(&str, &str)]) -> BTreeMap<String, String> {
    list.iter().map(|(c, n)| ((*c).to_string(), (*n).to_string())).collect()
}

// ---- detection

#[test]
fn full_names_abbreviations_and_codes_followed_by_chapter_and_verse_are_found() {
    assert_eq!(refs("<p>See Romans 12:18 and Rom 12:18 and Rom. 12:18; ROM 12:18, rom 12:18-19.</p>"), ["Romans 12:18", "Rom 12:18", "Rom. 12:18", "ROM 12:18", "rom 12:18"]);
    assert_eq!(refs("<p>(Jude 1:8)</p>"), ["Jude 1:8"]);
    assert_eq!(refs("<p>MAT 5:3 and Matt 5:3 and Matthew 5:3</p>"), ["MAT 5:3", "Matt 5:3", "Matthew 5:3"]);
    assert_eq!(refs("<p>Psalm 23:1, Ps 23:1, Psalms 23:1</p>"), ["Psalm 23:1", "Ps 23:1", "Psalms 23:1"]);
    assert_eq!(refs("<p>Song of Solomon 2:1</p>"), ["Song of Solomon 2:1"]);
    assert_eq!(refs("<p>Song of Songs 2:1 and song of solomon. 2:1</p>"), ["Song of Songs 2:1", "song of solomon. 2:1"]);
    let r = find_english_refs("<p>Song of Solomon. 2:1</p>");
    assert_eq!((r[0].code, r[0].written.as_str()), ("sng", "Song of Solomon"), "both names are full names: the full stop is not part of the name");
    let r = find_english_refs("<p>Rom. 12:18</p>");
    assert_eq!((r[0].code, r[0].written.as_str()), ("rom", "Rom"), "the full stop of an abbreviation is not part of the name written");
}

#[test]
fn numbered_books_are_one_reference_to_the_numbered_book_not_the_other_book() {
    let r = find_english_refs("<p>1 John 3:4 and 1John 3:4 and 1 Jn 3:4, then John 3:16 and 2 John 1:3</p>");
    let got: Vec<(&str, &str)> = r.iter().map(|r| (r.code, r.reference.as_str())).collect();
    assert_eq!(got, [("1jn", "1 John 3:4"), ("1jn", "1John 3:4"), ("1jn", "1 Jn 3:4"), ("jhn", "John 3:16"), ("2jn", "2 John 1:3")]);
}

#[test]
fn digits_spacing_and_the_three_scripts_of_digits_are_read() {
    assert_eq!(refs("<p>Rom 12 : 18</p>"), ["Rom 12 : 18"]);
    assert_eq!(refs("<p>Rom ١٢:١٨ and Rom ۱۲: ۱۸</p>"), ["Rom ١٢:١٨", "Rom ۱۲: ۱۸"]);
    assert_eq!(refs("<p>Rom\u{a0}12:18</p>"), ["Rom\u{a0}12:18"]);
}

#[test]
fn only_references_are_found_not_every_occurrence_of_a_name() {
    assert!(refs("<p>John the Baptist; the book of Jude; Mark my words; a job to do; Acts of kindness; Rom 12 alone; Romans.</p>").is_empty());
    // inside a word
    assert!(refs("<p>Prom 12:18 and xRom 12:18 and Romans12:18</p>").is_empty());
}

#[test]
fn tags_are_never_read_but_the_text_of_a_link_is() {
    let s = "<p><a href=\"../../rom/12/17.md\" title=\"Rom 12:18\" id=\"jud 1:8\">Rom 12:18</a> and <a href=\"https://x.org/Jude 1:8\">Jude 1:8</a> <!-- Rom 1:1 --></p>";
    assert_eq!(refs(s), ["Rom 12:18", "Jude 1:8"]);
    assert!(refs("<p>rc://*/ta/man/translate/figs-metaphor and #jud-1-8</p>").is_empty());
}

fn hit(code: &'static str, written: &str, reference: &str) -> BookRef {
    BookRef { code, written: written.into(), reference: reference.into() }
}

#[test]
fn a_book_the_language_has_no_name_for_and_a_reference_in_its_own_name_are_not_reported() {
    let found = vec![hit("rom", "Rom", "Rom 12:18"), hit("jud", "Jude", "Jude 1:8"), hit("jud", "jude", "jude 1:9")];
    let ur = names(&[("rom", "रोमियों"), ("jud", "यहूदाह")]);
    assert_eq!(in_english_where_language_has_a_name(&found, &ur).len(), 3);
    // no name for Romans: only the two Jude references
    let only_jude = names(&[("jud", "यहूदाह")]);
    let got: Vec<&str> = in_english_where_language_has_a_name(&found, &only_jude).iter().map(|r| r.reference.as_str()).collect();
    assert_eq!(got, ["Jude 1:8", "jude 1:9"]);
    // no names at all, or a blank one
    assert!(in_english_where_language_has_a_name(&found, &BTreeMap::new()).is_empty());
    assert!(in_english_where_language_has_a_name(&found, &names(&[("jud", "  ")])).is_empty());
    // the language's own name that happens to be the written one (case ignored; a fenced name) is its own name, not English
    assert!(in_english_where_language_has_a_name(&found, &names(&[("jud", "JUDE")])).is_empty());
    assert!(in_english_where_language_has_a_name(&found, &names(&[("jud", "Jude\u{200F}")])).is_empty());
}

// ---- through the readers: tn, tq, tw; tnc, English and a language with no names stay silent

const NOTE: &str = "# Note title\n\nSee [Rom 12:18](../../rom/12/17.md) and (Jude 1:8) in the text. Rom 12:18 is not Romans.\n";

fn tree(lang: &str) -> Tree {
    let mut tree = Tree::default();
    for t in ["tn", "tn-condensed", "tq"] {
        let dir = format!("{lang}_{t}");
        let files: Vec<String> = ["jud/01/03.md", "jud/01/01.md", "jud/01/intro.md", "jud/front/intro.md"].iter().map(|f| (*f).to_string()).collect();
        let texts = files.iter().map(|f| (f.clone(), Some(NOTE.to_string()))).collect();
        tree.add_dir(&dir, &TreeData { files, texts });
    }
    // two articles, one with a reference in its text, one with a link
    let dir = format!("{lang}_tw");
    let files: Vec<String> = ["bible/kt/god.md", "bible/names/paul.md"].iter().map(|f| (*f).to_string()).collect();
    let mut texts = BTreeMap::new();
    texts.insert(files[0].clone(), Some("# God\n\nA word about God. See Jude 1:8.\n".to_string()));
    texts.insert(files[1].clone(), Some("# Paul\n\n* [Rom 1:1](rc://*/tn/help/rom/01/01)\n".to_string()));
    tree.add_dir(&dir, &TreeData { files, texts: texts.into_iter().collect() });
    tree
}

fn read_with(lang: &str, types: &[&str], own: &[(&str, &str, &str)]) -> ReadBooks {
    let dtos: Vec<Dto> = types
        .iter()
        .map(|t| Dto { lang_code: lang.into(), lang_name: "Test".into(), resource_type: (*t).into(), resource_type_name: String::new(), book_code: "jud".into(), lang_direction: Direction::Ltr, dir: format!("{lang}_{t}") })
        .collect();
    let reqs: Vec<Req> = dtos.iter().map(|d| Req { lang_code: d.lang_code.clone(), resource_type: d.resource_type.clone(), book_code: "jud".into() }).collect();
    let own_names = own.iter().map(|(l, b, n)| (((*l).to_string(), (*b).to_string()), (*n).to_string())).collect();
    let settings = ReaderSettings { generate_docx: true, show_tn_book_intro: true, compat: ReaderCompat::fixed(), xref_links: false, heading_names: BTreeMap::new(), own_names };
    read_books(&dtos, &reqs, &tree(lang), &settings).expect("reads")
}

const UR: &[(&str, &str, &str)] = &[("qxr", "rom", "रोमियों"), ("qxr", "jud", "यहूदाह")];

fn entry<'a>(rb: &'a ReadBooks, resource: &str) -> Option<&'a EnglishRefs> {
    rb.english_refs.iter().find(|e| e.resource_type == resource)
}

fn verse(b: &doc_model::model::NoteBook, label: &str) -> String {
    b.chapters.0[0].1.verses.iter().find(|v| v.label.raw == label).unwrap().html.clone()
}

#[test]
fn a_non_english_tn_and_tq_are_counted_per_resource_and_book_and_their_text_is_untouched() {
    let rb = read_with("qxr", &["tn", "tq"], UR);
    // tn: verse 03, verse 01, chapter intro and book intro, three references each; tq: its two verses
    let tn = entry(&rb, "tn").expect("tn finding");
    assert_eq!((tn.lang.as_str(), tn.book.as_deref(), tn.count), ("qxr", Some("jud"), 12));
    assert_eq!(tn.samples, ["Rom 12:18", "Jude 1:8"]);
    let tq = entry(&rb, "tq").expect("tq finding");
    assert_eq!((tq.lang.as_str(), tq.book.as_deref(), tq.count), ("qxr", Some("jud"), 6));
    assert_eq!(rb.english_refs.len(), 2, "one per (language, resource type, book), not one per reference: {:?}", rb.english_refs);
    // the text is exactly what it is with no names to compare with
    let plain = read_with("qxr", &["tn", "tq"], &[]);
    assert!(plain.english_refs.is_empty());
    for label in ["01", "03"] {
        assert_eq!(verse(&rb.tn[0], label), verse(&plain.tn[0], label));
        assert_eq!(verse(&rb.tq[0], label), verse(&plain.tq[0], label));
    }
    assert_eq!(rb.tn[0].book_intro, plain.tn[0].book_intro);
    assert_eq!(rb.tn[0].chapters.0[0].1.intro_html, plain.tn[0].chapters.0[0].1.intro_html);
    let h = verse(&rb.tn[0], "03");
    // the words of the reference stay as the note wrote them; a link to a note of a book that is not in the document is its text (captain, 2026-12-08: a link is written only when its target
    // is in the document), so the file path the markdown pointed at is not an `href` of the document
    assert!(h.contains("(Jude 1:8)") && h.contains("Rom 12:18") && !h.contains("href=\"../../rom/12/17.md\""), "{h}");
}

#[test]
fn only_the_books_the_language_has_a_name_for_count() {
    let rb = read_with("qxr", &["tn"], &[("qxr", "jud", "यहूदाह")]);
    let tn = entry(&rb, "tn").unwrap();
    assert_eq!(tn.count, 4, "Jude 1:8 once in each of the four texts; Rom has no name");
    assert_eq!(tn.samples, ["Jude 1:8"]);
}

#[test]
fn translation_words_are_read_too_once_per_language_and_without_a_book() {
    let rb = read_with("qxr", &["tw", "tw"], UR);
    let tw = entry(&rb, "tw").expect("tw finding");
    assert_eq!((tw.lang.as_str(), tw.book.as_deref(), tw.count), ("qxr", None, 2), "one article names Jude, the other links Rom: {tw:?}");
    assert_eq!(tw.samples, ["Jude 1:8", "Rom 1:1"]);
    assert_eq!(rb.english_refs.len(), 1);
}

#[test]
fn english_a_language_with_no_names_a_blank_name_and_condensed_notes_are_silent() {
    assert!(read_with("qxr", &["tn", "tq", "tw"], &[]).english_refs.is_empty(), "no names");
    assert!(read_with("qxr", &["tn", "tq", "tw"], &[("qxr", "jud", "  ")]).english_refs.is_empty(), "blank name");
    assert!(read_with("qxr", &["tn", "tq"], &[("qxn", "jud", "X"), ("qxn", "rom", "Y")]).english_refs.is_empty(), "another language's names");
    assert!(read_with("en", &["tn", "tq", "tw"], &[("en", "jud", "Judas"), ("en", "rom", "Romanos")]).english_refs.is_empty(), "English");
    assert!(read_with("en-US", &["tn", "tq", "tw"], &[("en-US", "jud", "Judas")]).english_refs.is_empty(), "en-US");
    // tnc is English only
    assert!(read_with("qxr", &["tn-condensed"], UR).english_refs.is_empty(), "tnc");
}

#[test]
fn a_reference_already_in_the_languages_own_name_is_silent() {
    let mut t = Tree::default();
    let dir = "qxr_tn";
    let own = "# Note\n\nSee (यहूदाह 1:8) and रोमियों 12:18 and Jude 1:9.\n";
    let files: Vec<String> = ["jud/01/03.md".to_string()].to_vec();
    t.add_dir(dir, &TreeData { files: files.clone(), texts: files.iter().map(|f| (f.clone(), Some(own.to_string()))).collect() });
    let dtos = vec![Dto { lang_code: "qxr".into(), lang_name: "Test".into(), resource_type: "tn".into(), resource_type_name: String::new(), book_code: "jud".into(), lang_direction: Direction::Ltr, dir: dir.into() }];
    let reqs = vec![Req { lang_code: "qxr".into(), resource_type: "tn".into(), book_code: "jud".into() }];
    let own_names = UR.iter().map(|(l, b, n)| (((*l).to_string(), (*b).to_string()), (*n).to_string())).collect();
    let settings = ReaderSettings { generate_docx: true, show_tn_book_intro: false, compat: ReaderCompat::fixed(), xref_links: false, heading_names: BTreeMap::new(), own_names };
    let rb = read_books(&dtos, &reqs, &t, &settings).expect("reads");
    let tn = entry(&rb, "tn").expect("the one English reference is found");
    assert_eq!((tn.count, tn.samples.clone()), (1, vec!["Jude 1:9".to_string()]));
}

#[test]
fn samples_are_at_most_two_distinct_and_short() {
    let long = format!("<p>Rom 1:1 Rom 1:1 Rom 1:2 Rom 1:3 Rom {}:1</p>", "9".repeat(80));
    let found = find_english_refs(&long);
    assert_eq!(found.len(), 5);
    // through a reader: the sample is cut
    let mut t = Tree::default();
    let md = format!("# N\n\nRom 1:1 Rom 1:1 Rom 1:2 Rom {}:1\n", "9".repeat(80));
    t.add_dir("qxr_tn", &TreeData { files: vec!["jud/01/03.md".into()], texts: [("jud/01/03.md".to_string(), Some(md))].into_iter().collect() });
    let dtos = vec![Dto { lang_code: "qxr".into(), lang_name: "T".into(), resource_type: "tn".into(), resource_type_name: String::new(), book_code: "jud".into(), lang_direction: Direction::Ltr, dir: "qxr_tn".into() }];
    let reqs = vec![Req { lang_code: "qxr".into(), resource_type: "tn".into(), book_code: "jud".into() }];
    let own_names = UR.iter().map(|(l, b, n)| (((*l).to_string(), (*b).to_string()), (*n).to_string())).collect();
    let settings = ReaderSettings { generate_docx: true, show_tn_book_intro: false, compat: ReaderCompat::fixed(), xref_links: false, heading_names: BTreeMap::new(), own_names };
    let rb = read_books(&dtos, &reqs, &t, &settings).unwrap();
    let e = &rb.english_refs[0];
    assert_eq!(e.count, 4);
    assert_eq!(e.samples.len(), 2);
    assert_eq!(e.samples[0], "Rom 1:1");
    assert_eq!(e.samples[1], "Rom 1:2");
}
