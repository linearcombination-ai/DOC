#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The Word side of the Translation Words backlinks: a word link's `<span id='use-...'>` in a chapter's list is a bookmark at the start of that list's paragraph, written
//! only when a link points at it (a "Used in" link, `href="#use-..."`, is a `w:hyperlink w:anchor` to it); the bookmark's name is the writer's name for the id, 35
//! characters, under Word's 40; a link to an id nothing has is plain text and a warning; no id a link does not point at has a bookmark.

use doc_docx::body::{bookmark_name, build};
use doc_docx::Job;

fn document(parts: &[&str], rtl: &[bool]) -> (String, Vec<String>) {
    let job = Job { book: "Mark", title1: "One", title2: "Two", year: 2026, parts, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl };
    let built = build(&job).unwrap();
    let xml = String::from_utf8(built.files.iter().find(|(n, _)| n == "word/document.xml").unwrap().1.clone()).unwrap();
    (xml, built.warnings.clone())
}

fn list(chapter: u32, stem: &str) -> String {
    format!("<p class=\"tw-list\"><span id='use-en-mrk-{chapter}-{stem}'><a href='#en-{stem}'>{stem}</a></span>, <span id='use-en-mrk-{chapter}-other'><a href='#en-other'>other</a></span></p>")
}

const ENTRY: &str = "<h2 id=\"en-grace\">grace</h2><h4>Used in</h4><p class=\"indented\">Mark <a href=\"#use-en-mrk-1-grace\">1</a>, <a href=\"#use-en-mrk-2-grace\">2</a></p>";

#[test]
fn a_use_link_is_a_hyperlink_to_the_bookmark_at_the_start_of_the_list_it_points_at() {
    let (one, two) = (list(1, "grace"), list(2, "grace"));
    let (xml, warnings) = document(&["<h1 class=\"resource-title\">Translation Words</h1>", &one, &two, "<h1 class=\"resource-title page-break-before\">Translation Words</h1>", ENTRY], &[]);
    for chapter in [1, 2] {
        let name = bookmark_name(&format!("use-en-mrk-{chapter}-grace"));
        assert!(name.chars().count() <= 40, "{name}");
        assert_eq!(xml.matches(&format!("w:name=\"{name}\"")).count(), 1, "one bookmark for chapter {chapter}");
        assert_eq!(xml.matches(&format!("<w:hyperlink w:anchor=\"{name}\" w:history=\"1\">")).count(), 1, "one link to it");
        // the bookmark is in the list's paragraph, before its text
        let at = xml.find(&format!("w:name=\"{name}\"")).unwrap();
        let para = &xml[xml[..at].rfind("<w:p>").unwrap()..];
        assert!(para.starts_with("<w:p><w:pPr><w:pStyle w:val=\"TranslationWordsList\"/>") || para.contains("w:bookmarkStart"), "{}", &para[..200.min(para.len())]);
        assert!(para.find("w:bookmarkStart").unwrap() < para.find("<w:r>").unwrap_or(usize::MAX), "the bookmark is before the paragraph's text");
    }
    assert!(!warnings.iter().any(|w| w.contains("#use-")), "{warnings:?}");
}

#[test]
fn only_the_ids_a_link_points_at_have_a_bookmark() {
    // the list has ids for grace and other in each chapter; the entry links to grace in chapter 1 only
    let (one, two) = (list(1, "grace"), list(2, "grace"));
    let entry = "<h2 id=\"en-grace\">grace</h2><p><a href=\"#use-en-mrk-1-grace\">1</a></p>";
    let (xml, _) = document(&[&one, &two, entry], &[]);
    let names: Vec<&str> = xml.split("<w:bookmarkStart ").skip(1).map(|s| s.split("w:name=\"").nth(1).unwrap().split('"').next().unwrap()).collect();
    assert!(names.contains(&bookmark_name("use-en-mrk-1-grace").as_str()));
    assert!(!names.contains(&bookmark_name("use-en-mrk-2-grace").as_str()), "no link to it: no bookmark");
    assert!(!names.contains(&bookmark_name("use-en-mrk-1-other").as_str()));
}

#[test]
fn a_link_to_an_id_nothing_has_is_plain_text_and_a_warning() {
    let (xml, warnings) = document(&["<p>go to <a href=\"#use-en-mrk-9-grace\">9</a></p>"], &[]);
    assert!(!xml.contains("w:anchor=\"b_use_"), "{xml}");
    assert!(xml.contains(">9</w:t>"));
    assert!(warnings.iter().any(|w| w.contains("no target")), "{warnings:?}");
}

#[test]
fn the_longest_ids_of_a_document_are_short_enough_for_a_word_bookmark_and_stay_unique() {
    // a verse layout id with a long stem: `use-{lang}-{book}-{chapter}-v-{verse}-{stem}`
    let a = "use-es-419-mrk-16-v-20-a-very-long-translation-words-file-stem-one";
    let b = "use-es-419-mrk-16-v-20-a-very-long-translation-words-file-stem-two";
    assert_eq!(bookmark_name(a).chars().count(), 35, "`b_`, 24 characters, `_` and 8 hex digits");
    assert_ne!(bookmark_name(a), bookmark_name(b), "the same first 24 characters, told apart by the hash");
    assert_eq!(bookmark_name(a), bookmark_name(a));
}

#[test]
fn twenty_four_links_are_twenty_four_bookmarks_and_the_rest_of_the_ids_have_none() {
    let mut lists = String::new();
    for n in 1..=30 {
        lists += &format!("<p class=\"tw-list\"><span id='use-en-mrk-{n}-grace'><a href='#en-grace'>grace</a></span></p>");
    }
    let links: String = (1..=24).map(|n| format!("<a href=\"#use-en-mrk-{n}-grace\">{n}</a>")).collect::<Vec<_>>().join(", ");
    let entry = format!("<h2 id=\"en-grace\">grace</h2><p>Mark {links}, and 6 more</p>");
    let (xml, warnings) = document(&[&lists, &entry], &[]);
    let marks = xml.matches("<w:bookmarkStart ").count();
    // 24 use bookmarks and the entry's own (the lists link to it)
    assert_eq!(marks, 25, "{marks}");
    assert_eq!(xml.matches("w:anchor=\"b_use_").count(), 24);
    assert!(!warnings.iter().any(|w| w.contains("no target")), "{warnings:?}");
}

#[test]
fn in_a_right_to_left_part_the_paragraph_is_bidi_and_the_links_are_hyperlinks_all_the_same() {
    let one = list(1, "grace");
    let entry = "<h2 id=\"en-grace\">grace</h2><h4>Used in</h4><p class=\"indented\">\u{645}\u{631}\u{642}\u{633} \u{200F}(Mark)\u{200F} <a href=\"#use-en-mrk-1-grace\">\u{200F}1\u{200F}</a></p>";
    let (xml, warnings) = document(&[&one, entry], &[true, true]);
    assert!(xml.contains(&format!("<w:hyperlink w:anchor=\"{}\" w:history=\"1\">", bookmark_name("use-en-mrk-1-grace"))));
    let at = xml.find("w:anchor=\"b_use_").unwrap();
    let para = &xml[xml[..at].rfind("<w:p>").unwrap()..xml[at..].find("</w:p>").unwrap() + at];
    assert!(para.contains("<w:bidi/>"), "{para}");
    assert!(!warnings.iter().any(|w| w.contains("#use-")), "{warnings:?}");
}
