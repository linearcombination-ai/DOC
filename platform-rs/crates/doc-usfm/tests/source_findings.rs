#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! What the platform says about the source text of a book (captain, 2026-12-08: DOC does not repair USFM, it reports what is in the source):
//! a clean Bible gives no finding; a defective one is reported with the right place (chapter, verse, line) and its text is not changed.

use doc_usfm::source_findings::{self, findings_json, groups, hits, Context, Producer, SourceSeverity};
use doc_usfm::usfm::parse_book;
use serde_json::Value;

const CTX: Context<'static> = Context { lang: "xx", resource: "reg", repo: Some("https://example.invalid/xx_jud_text_reg"), book: "jud" };

fn found(source: &str) -> Vec<Value> {
    findings_json(source, &parse_book(source), &CTX)
}

fn codes(source: &str) -> Vec<String> {
    found(source).iter().map(|f| f["code"].as_str().unwrap().to_string()).collect()
}

/// Everything a well-kept Bible has and a careless check would trip on: chunk markers (`\s5` is 100,000 hits in ten clean Bibles), notes with numbers inside, verse bridges and
/// segments, headings and chapter labels with numbers, numbers in the text, a psalm title, poetry, a Writer chunk with no paragraph marker, a verse missing on purpose.
const CLEAN: &str = "\\id JUD Jude\n\\ide UTF-8\n\\h Jude\n\\toc1 The Letter of Jude\n\\mt Jude\n\\c 1\n\\cl Chapter 1\n\\s5\n\\p\n\\v 1 Jude, a servant of Jesus Christ and brother of James.\\f + \\ft See 1 2 3 4 5 6.\\f*\n\\v 2 Mercy to you.\n\\s5\n\\q\n\\v 3-4 Beloved, I was very eager to write to you about our common salvation; there were 3 men and 4 more, 5 in all, 6 witnesses.\n\\v 5a Now I want to remind you,\n\\v 5b though you once knew it.\n\\v 6 And angels who did not stay.\n\\c 2\n\\s 1 The Day\n\\p\n\\v 1 In the 2nd year, in 3 months, 4 days, 5 hours: Genesis 1 2 3 and John 3:16 17 18.\n\\v 2 Second.\n\\x - \\xo 2:2 \\xt Gen 1 2 3 4\\x*\n\\v 4 The third verse was left out of the text on purpose (as 17:21 of Matthew is).\n\\c 3\n\\d A psalm of David\n\\q1\n\\v 1 Line one\n\\q2 line two\n\\v 2 Line three 4 5 6 7\n";

#[test]
fn a_clean_book_gives_no_source_finding() {
    let m = parse_book(CLEAN);
    assert!(hits(CLEAN, &m).is_empty(), "{:?}", hits(CLEAN, &m));
    assert!(found(CLEAN).is_empty());
}

#[test]
fn a_writer_chunk_with_no_paragraph_marker_is_clean() {
    // kitchen's `missing-paragraph` fires on every verse of such a book (196 of 204 listed repositories): not reported
    let s = "\\id JUD\n\\c 1\n\\v 1 One\n\\v 2 Two\n\\v 3 Three\n";
    assert!(found(s).is_empty(), "{:?}", found(s));
}

/// A book with the defects of the census, one chapter each, the way the sources have them.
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
);

fn by_code(findings: &[Value], code: &str) -> Value {
    findings.iter().find(|f| f["code"] == code).unwrap_or_else(|| panic!("no {code} in {findings:#?}")).clone()
}

#[test]
fn a_defective_book_is_reported_with_the_right_place_and_its_text_is_not_changed() {
    let m = parse_book(DEFECTIVE);
    let f = found(DEFECTIVE);
    // the parser read the text as the source has it: `\2 Second verse.` is not a verse, its text runs on in verse 1, `\v3` runs into verse 1 as well; nothing was repaired
    let verses = |c: usize| -> Vec<(String, String)> { m.chapters[c].verses.iter().map(|v| (v.label.clone(), v.text.clone())).collect() };
    assert_eq!(verses(0).len(), 2, "{:?}", verses(0));
    assert!(verses(0)[0].1.contains("Second verse.") && verses(0)[0].1.contains("Third verse."), "{:?}", verses(0));
    assert_eq!(verses(0)[1].0, "4");

    // `\2 Second verse.`: kitchen's own code and sentence, at chapter 1 verse 1, line 4 of the text
    let um = by_code(&f, "unknown-marker");
    assert_eq!((um["chapter"].as_u64(), um["verse"].as_u64(), um["line"].as_u64(), um["count"].as_u64()), (Some(1), Some(1), Some(5), Some(2)), "{um}");
    assert_eq!(um["samples"][0]["message"], "\\2 is not a known marker");
    assert_eq!(um["samples"][1]["message"], "\\v3 is not a known marker");
    assert_eq!(um["samples"][0]["text"], "\\2 Second verse.");
    assert_eq!(um["producer"], "kitchen/onion");
    assert_eq!(um["tool"], serde_json::json!({"name": "scripture-kitchen", "version": "v0.1.29"}));
    assert_eq!(um["message"], "unknown-marker \u{b7} JUD 1:1 \u{b7} \\2 is not a known marker \u{b7} 2 in this book");

    // chapter 2: a verse twice, then out of order
    let dup = by_code(&f, "verse-duplicate");
    assert_eq!((dup["chapter"].as_u64(), dup["verse"].as_u64()), (Some(2), Some(2)), "{dup}");
    let ooo = by_code(&f, "verse-out-of-order");
    assert_eq!((ooo["chapter"].as_u64(), ooo["verse"].as_u64()), (Some(2), Some(3)), "{ooo}");

    // DOC's own detectors
    let glued = by_code(&f, "verse-number-glued");
    assert_eq!((glued["chapter"].as_u64(), glued["verse"].as_u64(), glued["producer"].as_str()), (Some(3), Some(2), Some("doc/usfm")), "{glued}");
    assert_eq!(glued["message"], "verse-number-glued \u{b7} JUD 3:2 \u{b7} verse number 2 is written together with the first word of the verse (\\v 2Vaho)");
    let nov = by_code(&f, "chapter-without-verse-markers");
    assert_eq!((nov["chapter"].as_u64(), nov["verse"].as_u64()), (Some(4), None), "{nov}");
    let bare = by_code(&f, "verse-number-bare");
    // chapter 4 has `1 First 2 Second 3 Third 4 Fourth` (no \v in the chapter), chapter 5 `v 2`, `v 3`, `v 4` between its verses
    assert_eq!((bare["chapter"].as_u64(), bare["verse"].as_u64(), bare["count"].as_u64(), bare["chapters"].clone()), (Some(4), Some(1), Some(7), serde_json::json!([4, 5])), "{bare}");
    let html = by_code(&f, "html-in-text");
    assert_eq!((html["chapter"].as_u64(), html["verse"].as_u64(), html["count"].as_u64()), (Some(6), Some(1), Some(3)), "{html}");
    let merge = by_code(&f, "merge-conflict-marker");
    assert_eq!((merge["chapter"].as_u64(), merge["verse"].as_u64(), merge["count"].as_u64()), (Some(6), Some(1), Some(3)), "{merge}");
    // the chapter repeated by the merge
    let chd = by_code(&f, "chapter-duplicate");
    assert_eq!(chd["chapter"], 6, "{chd}");

    // the missing-verse and versification checks are silent by decision: chapter 1 has verse 4 after the lost 2 and 3, chapter 3 is full
    assert!(!f.iter().any(|x| x["code"] == "verse-gap" || x["code"] == "missing-verse-one" || x["code"] == "chapter-ends-early"), "{f:#?}");
    // nothing says it repaired anything, and no finding names a tool other than the two that produce them
    assert!(!f.iter().any(|x| x["code"] == "usfm_repaired"));
    for x in &f {
        assert_eq!(x["origin"], "source");
        assert!(["warning", "info"].contains(&x["severity"].as_str().unwrap()), "{x}");
        assert_eq!(x["lang"], "xx");
        assert_eq!(x["resource"], "reg");
        assert_eq!(x["book"], "jud");
        assert_eq!(x["repo"], "https://example.invalid/xx_jud_text_reg");
        assert_eq!(x["message"], x["detail"]);
        assert!(!x.to_string().to_lowercase().contains("sefer"), "{x}");
    }
}

#[test]
fn kitchens_severity_is_kept_and_what_is_shown_is_capped_at_warning() {
    // a verse marker with no number: kitchen's `verse-without-designator` is an error
    let s = "\\id JUD\n\\c 1\n\\p\n\\v 1 One\n\\v\\v 2 Two\n";
    let f = found(s);
    let v = by_code(&f, "verse-without-designator");
    assert_eq!(v["source_severity"], "error");
    assert_eq!(v["severity"], "warning");
    assert_eq!(SourceSeverity::Error.displayed(), "warning");
    assert_eq!(SourceSeverity::Info.displayed(), "info");
}

#[test]
fn one_record_per_code_with_the_count_a_few_samples_and_the_chapters() {
    let mut s = String::from("\\id JUD\n");
    for c in 1..=15 {
        s.push_str(&format!("\\c {c}\n\\p\n\\v 1 One\n\\2 two\n"));
    }
    let f = found(&s);
    let um = by_code(&f, "unknown-marker");
    assert_eq!(um["count"], 15);
    assert_eq!(um["samples"].as_array().unwrap().len(), source_findings::MAX_SAMPLES);
    assert_eq!(um["chapters"].as_array().unwrap().len(), source_findings::MAX_CHAPTERS);
    assert_eq!(um["chapters_total"], 15);
    assert_eq!(f.iter().filter(|x| x["code"] == "unknown-marker").count(), 1);
}

#[test]
fn a_book_without_a_known_repository_has_no_repo_field() {
    let ctx = Context { lang: "xx", resource: "reg", repo: None, book: "jud" };
    let m = parse_book(DEFECTIVE);
    let f = findings_json(DEFECTIVE, &m, &ctx);
    assert!(!f.is_empty() && f.iter().all(|x| x.get("repo").is_none()));
}

#[test]
fn groups_come_in_the_order_the_codes_first_appear_and_keep_the_highest_severity() {
    let m = parse_book(DEFECTIVE);
    let g = groups(hits(DEFECTIVE, &m));
    assert_eq!(g[0].code, "unknown-marker");
    assert!(g.iter().all(|x| !x.hits.is_empty()));
    assert!(g.iter().any(|x| x.producer == Producer::Doc) && g.iter().any(|x| x.producer == Producer::Kitchen));
}

#[test]
fn unknown_markers_are_reported_only_when_they_swallow_the_start_of_a_verse() {
    // unfoldingWord chunk markers and user markers are harmless
    assert!(!codes("\\id JUD\n\\c 1\n\\s5\n\\p\n\\v 1 One\n\\zmy-marker\n\\v 2 Two\n").contains(&"unknown-marker".to_string()));
    for bad in ["\\2 Two", "\\13.Thirteen", "\\v3 Three", "\\V 3 Three", "\\n 3 Three"] {
        let s = format!("\\id JUD\n\\c 1\n\\p\n\\v 1 One\n{bad}\n");
        assert!(codes(&s).contains(&"unknown-marker".to_string()), "{bad}: {:?}", codes(&s));
    }
    // `\nb` is a real marker
    assert!(!codes("\\id JUD\n\\c 1\n\\p\n\\v 1 One\n\\nb\n\\v 2 Two\n").contains(&"unknown-marker".to_string()));
}

#[test]
fn the_pinned_kitchen_version_is_the_one_the_fetch_script_pins() {
    let script = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/fetch-kitchen.sh")).unwrap();
    assert!(script.contains(&format!("${{KITCHEN_REF:-{}}}", source_findings::KITCHEN_VERSION)), "KITCHEN_VERSION is not the pin of scripts/fetch-kitchen.sh");
}

#[test]
fn every_code_of_the_pinned_kitchen_is_decided_once() {
    use usfm_onion::lint::LINT_ROWS;
    let rows: Vec<&str> = LINT_ROWS.iter().map(|r| r.name).collect();
    for name in &rows {
        let shipped = source_findings::SHIPPED.contains(name);
        let not_shipped = source_findings::NOT_SHIPPED.iter().any(|(c, _)| c == name);
        assert!(shipped ^ not_shipped, "kitchen's code {name} must be in exactly one of SHIPPED and NOT_SHIPPED (a kitchen upgrade added it, or it is in both)");
    }
    for name in source_findings::SHIPPED.iter().chain(source_findings::NOT_SHIPPED.iter().map(|(c, _)| c)) {
        assert!(rows.contains(name), "{name} is not a code of the pinned kitchen");
    }
    // the DOC codes are never kitchen's
    for c in source_findings::DOC_CODES {
        assert!(!rows.contains(c), "{c}");
    }
}

#[test]
fn the_silent_by_decision_codes_are_never_reported() {
    for c in ["verse-gap", "missing-verse-one", "chapter-ends-early", "verse-beyond-scheme"] {
        assert!(!source_findings::is_shipped(c), "{c}");
    }
    // a chapter with verses 1, 2 and 5 only
    let s = "\\id JUD\n\\c 1\n\\p\n\\v 2 Two\n\\v 5 Five\n";
    assert!(found(s).is_empty(), "{:?}", found(s));
}

// ---- the detectors, one by one: what they find and what they leave alone ----

fn doc_codes(source: &str) -> Vec<String> {
    hits(source, &parse_book(source)).into_iter().filter(|h| h.producer == Producer::Doc).map(|h| h.code).collect()
}

#[test]
fn verse_number_glued_asks_for_a_word_not_a_segment() {
    assert_eq!(doc_codes("\\id JUD\n\\c 1\n\\p\n\\v 14\u{258a}eka x\n"), Vec::<String>::new(), "not a letter");
    assert_eq!(doc_codes("\\id JUD\n\\c 1\n\\p\n\\v 14\u{190}deka x\n"), vec!["verse-number-glued"]);
    assert_eq!(doc_codes("\\id JUD\n\\c 1\n\\p\n\\v 3The word\n"), vec!["verse-number-glued"]);
    for ok in ["\\v 5a Text", "\\v 5b Text", "\\v 5-6 Text", "\\v 5,6 Text", "\\v 5a-6b Text", "\\v 5 Text", "\\v 5\u{200f} Text", "\\v 5. Text"] {
        assert!(!doc_codes(&format!("\\id JUD\n\\c 1\n\\p\n{ok}\n")).contains(&"verse-number-glued".to_string()), "{ok}");
    }
}

#[test]
fn verse_number_bare_needs_a_chain() {
    // three in a row after a \v, or two in a chapter with no \v at all
    assert_eq!(doc_codes("\\id JUD\n\\c 1\n\\p\n\\v 1 One. 2 Two. 3 Three. 4 Four.\n").len(), 3);
    assert_eq!(doc_codes("\\id JUD\n\\c 1\n\\p\n1 One. 2 Two. 3 Three.\n").iter().filter(|c| *c == "verse-number-bare").count(), 3);
    // two in a chapter with no \v at all; one is not a chain
    assert_eq!(doc_codes("\\id JUD\n\\c 1\n\\p\n1 One. 2 Two.\n").iter().filter(|c| *c == "verse-number-bare").count(), 2);
    assert_eq!(doc_codes("\\id JUD\n\\c 1\n\\p\n1 One.\n").iter().filter(|c| *c == "verse-number-bare").count(), 0);
    // inside a sentence a count is not a verse number
    assert!(!doc_codes("\\id JUD\n\\c 1\n\\p\n\\v 3-4 There were 3 men and 4 more, 5 in all, 6 witnesses.\n").contains(&"verse-number-bare".to_string()));
    assert_eq!(doc_codes("\\id JUD\n\\c 1\n\\p\n\\v 1 One.\nv 2 Two.\nv 3 Three.\nv 4 Four.\n").len(), 3);
    // a lone pair inside a chapter full of \v is a list, a reference or a date
    assert!(!doc_codes("\\id JUD\n\\c 1\n\\p\n\\v 1 One\n\\v 2 Two 3 men and 4 women\n\\v 3 Three\n").contains(&"verse-number-bare".to_string()));
    // numbers in notes, in headings, in references and decimals are not verse numbers
    assert!(doc_codes("\\id JUD\n\\c 1\n\\s 2 3 4 5\n\\p\n\\v 1 One\\f + \\ft see 2 3 4 5\\f* and John 3:16 17 18 19 or 2.3 4.5 6.7 and 1,2 3,4\n").is_empty());
    // a number that does not continue the sequence starts nothing
    assert!(doc_codes("\\id JUD\n\\c 1\n\\p\n\\v 1 One 5 six 6 seven 7 eight\n").is_empty());
}

#[test]
fn a_chapter_without_verse_markers_needs_text() {
    assert_eq!(doc_codes("\\id JUD\n\\c 1\n\\p\nOnce upon a time there was no verse marker at all.\n\\c 2\n\\p\n\\v 1 One\n"), vec!["chapter-without-verse-markers"]);
    // an empty chapter, a heading, a chapter label and a note are not text
    assert!(doc_codes("\\id JUD\n\\c 1\n\\p\n\\c 2\n\\cl Chapter 2\n\\s A heading of some length\n\\p\n\\c 3\n\\p\n\\v 1 One\n").is_empty());
}

#[test]
fn html_and_merge_conflict_lines_are_found_only_in_their_exact_shape() {
    assert_eq!(doc_codes("\\id JUD\n\\c 1\n\\p\n\\v 1 He said <b>no</b>.<br/>\n"), vec!["html-in-text", "html-in-text", "html-in-text"]);
    // not tags
    assert!(doc_codes("\\id JUD\n\\c 1\n\\p\n\\v 1 a < b and b > a, <<quoted>> and <Name> and <a1>\n").is_empty());
    assert_eq!(doc_codes("\\id JUD\n\\c 1\n\\p\n\\v 1 One\n<<<<<<< HEAD\n=======\n>>>>>>> abc123\n").len(), 3);
    // too short, too long, text after the run of marks
    assert!(doc_codes("\\id JUD\n\\c 1\n\\p\n\\v 1 One\n======\n========\n<<<<<<<<\n=======x\n").is_empty());
}
