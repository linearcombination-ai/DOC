#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! DOC's 16 keep-together tests (`tests/unit/test_passages_docx_keep_together.py`) as Rust tests over the produced document's XML: the same passages, the
//! same assertions on `keepLines`, `keepNext`, `cantSplit` and `pageBreakBefore`, read from `word/document.xml` of the docx the Rust writer makes (the planner's
//! decisions come from `doc-passages`, the properties from the writer).

mod support;

use doc_passages_handler::docx::passages_docx;
use roxmltree::{Document, Node};
use support::*;

fn generate(lang0: &[P], lang1: &[P]) -> String {
    let docx = passages_docx(&job(lang0, lang1)).unwrap();
    let xml = part(&docx, "word/document.xml");
    Document::parse(&xml).unwrap();
    xml
}

fn rows<'a, 'b>(doc: &'a Document<'b>) -> Vec<Node<'a, 'b>> {
    let tbl = doc.descendants().find(|n| is(*n, "tbl")).unwrap();
    kids(tbl, "tr")
}

fn cells<'a, 'b>(row: Node<'a, 'b>) -> Vec<Node<'a, 'b>> {
    kids(row, "tc")
}

/// Paragraphs from the reference line to the end of the cell.
fn passage_paragraphs<'a, 'b>(cell: Node<'a, 'b>, reference: &str) -> Vec<Node<'a, 'b>> {
    let ps = kids(cell, "p");
    let i = ps.iter().position(|p| text(*p) == reference).unwrap();
    ps[i..].to_vec()
}

fn assert_kept(cell: Node, reference: &str) {
    let ps = passage_paragraphs(cell, reference);
    assert_eq!(text(ps[0]), reference);
    for p in &ps {
        assert!(has(*p, "keepLines"));
    }
    for p in &ps[..ps.len() - 1] {
        assert!(has(*p, "keepNext"));
    }
    assert!(!has(ps[ps.len() - 1], "keepNext"));
}

fn page_break_before(cell: Node) -> bool {
    has(kids(cell, "p")[0], "pageBreakBefore")
}

#[test]
fn single_language_multi_paragraph_passage() {
    let xml = generate(&[passage("Psalm 1:1-2", poetry(3))], &[]);
    let doc = Document::parse(&xml).unwrap();
    let row = rows(&doc)[0];
    assert!(cant_split(row));
    let cell = cells(row)[0];
    assert_kept(cell, "Psalm 1:1-2");
    assert!(passage_paragraphs(cell, "Psalm 1:1-2").len() >= 4);
}

#[test]
fn leading_empty_paragraph_untouched() {
    let xml = generate(&[passage("Gen 1:1", verse(1))], &[]);
    let doc = Document::parse(&xml).unwrap();
    let cell = cells(rows(&doc)[0])[0];
    let first = kids(cell, "p")[0];
    assert_eq!(text(first), "");
    assert!(!has(first, "keepLines") && !has(first, "keepNext"));
}

#[test]
fn short_multi_passage_rows_each_kept_but_not_chained() {
    let passages: Vec<P> = (1..=5).map(|n| passage(&format!("Gen 1:{n}"), verse(n))).collect();
    let xml = generate(&passages, &[]);
    let doc = Document::parse(&xml).unwrap();
    let rows = rows(&doc);
    assert_eq!(rows.len(), 5);
    for (n, row) in rows.iter().enumerate() {
        assert!(cant_split(*row));
        assert_kept(cells(*row)[0], &format!("Gen 1:{}", n + 1));
        let ps = kids(cells(*row)[0], "p");
        assert!(!has(ps[ps.len() - 1], "keepNext"), "the last paragraph is not glued to the next row");
    }
}

#[test]
fn two_language_rows_track_each_cell_separately() {
    let lang0 = [passage("Psalm 1:1-2", poetry(2)), passage("Gen 1:1", verse(1))];
    let lang1 = [passage("Psaume 1:1-2", poetry(4)), passage("Gen 1:1 fr", verse(1))];
    let xml = generate(&lang0, &lang1);
    let doc = Document::parse(&xml).unwrap();
    for (row, (r0, r1)) in rows(&doc).iter().zip([("Psalm 1:1-2", "Psaume 1:1-2"), ("Gen 1:1", "Gen 1:1 fr")]) {
        assert!(cant_split(*row));
        assert_kept(cells(*row)[0], r0);
        assert_kept(cells(*row)[1], r1);
    }
}

#[test]
fn unavailable_passage_reference_only() {
    let xml = generate(&[unavailable("Gen 1:1")], &[]);
    let doc = Document::parse(&xml).unwrap();
    let row = rows(&doc)[0];
    assert!(cant_split(row));
    let ps = passage_paragraphs(cells(row)[0], "Gen 1:1");
    assert_eq!(ps.len(), 1);
    assert!(has(ps[0], "keepLines") && !has(ps[0], "keepNext"));
    // and the reference line is in the style that says so
    assert!(xml.contains(r#"<w:rStyle w:val="UnavailableReference"/>"#) && !xml.contains("AvailableReference\"/></w:rPr><w:t xml:space=\"preserve\">Gen"));
}

#[test]
fn passage_longer_than_a_page_is_not_cant_split() {
    let xml = generate(&[passage("Exodus 14:1-31", poetry(400)), passage("Gen 1:1", verse(1))], &[]);
    let doc = Document::parse(&xml).unwrap();
    let rows = rows(&doc);
    assert_eq!(rows.len(), 2);
    assert!(!cant_split(rows[0]));
    assert!(cant_split(rows[1]));
    for (row, r) in rows.iter().zip(["Exodus 14:1-31", "Gen 1:1"]) {
        assert_kept(cells(*row)[0], r);
    }
    assert!(passage_paragraphs(cells(rows[0])[0], "Exodus 14:1-31").len() > 400);
}

#[test]
fn long_single_paragraph_passage_is_not_cant_split() {
    let html: Vec<_> = (1..400).flat_map(verse).collect();
    // one paragraph: every verse's marker and text in it
    let one = vec![doc_passages::JobParagraph { runs: html.into_iter().flat_map(|p| p.runs).collect() }];
    let xml = generate(&[passage("Exodus 32:1-35", one)], &[]);
    let doc = Document::parse(&xml).unwrap();
    assert!(!cant_split(rows(&doc)[0]));
}

#[test]
fn tall_passage_in_either_language_leaves_row_splittable() {
    let xml = generate(&[passage("Gen 1:1", verse(1))], &[passage("Gen 1:1 fr", poetry(400))]);
    let doc = Document::parse(&xml).unwrap();
    assert!(!cant_split(rows(&doc)[0]));
}

#[test]
fn passage_filling_most_of_a_page_stays_cant_split() {
    let xml = generate(&[passage("Genesis 2:4-25", prose(2000)), passage("Genesis 3:1-24", prose(3500))], &[]);
    let doc = Document::parse(&xml).unwrap();
    assert!(rows(&doc).iter().all(|r| cant_split(*r)));
}

#[test]
fn page_filling_passage_in_two_language_row_stays_cant_split() {
    let lang0 = [passage("Genesis 2:4-25", prose(1000)), passage("Gen 3", prose(1600))];
    let lang1 = [passage("Ukubala 2:4-25", prose(1000)), passage("Uku 3", prose(1600))];
    let xml = generate(&lang0, &lang1);
    let doc = Document::parse(&xml).unwrap();
    assert!(rows(&doc).iter().all(|r| cant_split(*r)));
}

#[test]
fn over_a_page_passage_after_short_one_starts_on_fresh_page() {
    let xml = generate(&[passage("Ukufuma 12:21-42", prose(800)), passage("Ukufuma 14:1-31", prose(8000))], &[]);
    let doc = Document::parse(&xml).unwrap();
    let rows = rows(&doc);
    assert!(cant_split(rows[0]) && !page_break_before(cells(rows[0])[0]));
    assert!(!cant_split(rows[1]) && page_break_before(cells(rows[1])[0]));
    assert_kept(cells(rows[1])[0], "Ukufuma 14:1-31");
}

#[test]
fn over_a_page_passage_in_either_language_breaks_before_both_cells() {
    let lang0 = [passage("A", prose(300)), passage("B", prose(300))];
    let lang1 = [passage("A fr", prose(300)), passage("B fr", poetry(400))];
    let xml = generate(&lang0, &lang1);
    let doc = Document::parse(&xml).unwrap();
    let second = rows(&doc)[1];
    assert!(!cant_split(second));
    assert!(page_break_before(cells(second)[0]) && page_break_before(cells(second)[1]));
}

#[test]
fn over_a_page_first_passage_has_no_page_break_before() {
    let xml = generate(&[passage("Exodus 14:1-31", prose(8000))], &[]);
    let doc = Document::parse(&xml).unwrap();
    let row = rows(&doc)[0];
    assert!(!cant_split(row) && !page_break_before(cells(row)[0]));
}

#[test]
fn short_passages_have_no_page_break_before() {
    let xml = generate(&[passage("A", verse(1)), passage("B", verse(1))], &[]);
    let doc = Document::parse(&xml).unwrap();
    assert!(rows(&doc).iter().all(|r| !page_break_before(cells(*r)[0])));
}

#[test]
fn passage_not_fitting_after_near_full_page_passage_starts_fresh_page() {
    let xml = generate(&[passage("Ukufuma 12:21-42", prose(3500)), passage("Ukufuma 14:1-31", prose(3500)), passage("Ukufuma 20:1-30", prose(8000))], &[]);
    let doc = Document::parse(&xml).unwrap();
    let rows = rows(&doc);
    assert!(cant_split(rows[0]) && cant_split(rows[1]));
    assert!(!page_break_before(cells(rows[0])[0]));
    assert!(!cant_split(rows[2]) && page_break_before(cells(rows[2])[0]));
    for (row, r) in rows.iter().zip(["Ukufuma 12:21-42", "Ukufuma 14:1-31", "Ukufuma 20:1-30"]) {
        assert_kept(cells(*row)[0], r);
    }
}

#[test]
fn passage_just_over_the_fill_limit_starts_fresh_page() {
    let xml = generate(&[passage("Ukufuma 12:21-42", prose(3500)), passage("Ukufuma 14:1-31", prose(3700))], &[]);
    let doc = Document::parse(&xml).unwrap();
    let rows = rows(&doc);
    assert!(cant_split(rows[0]));
    assert!(!cant_split(rows[1]) && page_break_before(cells(rows[1])[0]));
}

/// The planner's page (stage 5): a passage Python's page keeps whole is estimated over the fill limit on the real A4 columns, so the writer leaves its row
/// splittable and starts it on a fresh page. DOC's 16 tests above run on Python's page; this is the same document planned on the DOC look's.
#[test]
fn a_passage_between_the_two_pages_limits_is_whole_on_pythons_page_and_split_on_the_real_one() {
    use doc_passages::planner::{column_widths_on, plan_row_on, Page};
    let fits = |page: Page, n: usize| plan_row_on(page, &[(0, &[12, n])], &column_widths_on(page, false), 1).cant_split;
    let python_limit = (1..40_000).rev().find(|n| fits(Page::PYTHON, *n)).unwrap();
    let look_limit = (1..40_000).rev().find(|n| fits(Page::DOC_LOOK, *n)).unwrap();
    assert_ne!(python_limit, look_limit);
    // the middle of the gap: robust against the few characters the paragraph's text differs from the number asked for
    let n = (python_limit + look_limit) / 2;
    assert!(python_limit.abs_diff(look_limit) > 100, "the two pages' limits are far enough apart: {python_limit} and {look_limit}");
    let (shorter, longer) = if python_limit > look_limit { (Page::DOC_LOOK, Page::PYTHON) } else { (Page::PYTHON, Page::DOC_LOOK) };
    let passages = [passage("Genesis 1:1", prose(800)), passage("Genesis 2:4-25", prose(n))];
    let xml_of = |page: Page| {
        let docx = passages_docx(&job_on(page, &passages, &[])).unwrap();
        part(&docx, "word/document.xml")
    };
    let (xml_short, xml_long) = (xml_of(shorter), xml_of(longer));
    let (short_doc, long_doc) = (Document::parse(&xml_short).unwrap(), Document::parse(&xml_long).unwrap());
    let (short_rows, long_rows) = (rows(&short_doc), rows(&long_doc));
    // the narrower limit is the real page's (fewer characters fit): there the second row may split and starts a fresh page
    assert_eq!(shorter, Page::DOC_LOOK, "the real page is the one that holds fewer characters");
    assert!(!cant_split(short_rows[1]) && page_break_before(cells(short_rows[1])[0]));
    assert!(cant_split(long_rows[1]) && !page_break_before(cells(long_rows[1])[0]));
    assert!(cant_split(short_rows[0]) && cant_split(long_rows[0]));
}
