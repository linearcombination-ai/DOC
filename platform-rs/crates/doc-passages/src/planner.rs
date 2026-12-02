//! The keep-together planner (`passages/domain/document_generator.py:357-434`) as pure data, computed over **the paragraphs the writer emits**.
//!
//! DOC decides, per table row, whether Word may split it (`cantSplit`) or whether it must start a fresh page (`pageBreakBefore`), from an estimate of
//! the height of each cell. The estimate needs the length of every paragraph of the cell. DOC measures them on the Word paragraphs `html4docx` made from
//! the passage's HTML; this planner measures the job's own paragraphs ([`crate::job::JobParagraph`]), which the writer emits as they are, so the estimate
//! and the document cannot disagree. All arithmetic is DOC's, in EMU, with Python's float semantics.

use serde::{Deserialize, Serialize};

const ESTIMATED_FONT_SIZE: i64 = 139_700; // Pt(11)
const ESTIMATED_PARAGRAPH_SPACING: f64 = 127_000.0; // Pt(10)
const ESTIMATED_CELL_PADDING: i64 = 139_700; // Pt(11)
const ESTIMATED_WRAP_WASTE_CHARS: i64 = 3;
const PAGE_FILL_LIMIT: f64 = 0.9;
const EMU_PER_TWIP: f64 = 635.0;

/// The text area a row is estimated on: the width the table's columns share and the height of one page of text, both in EMU.
///
/// Two are known. [`Page::PYTHON`] is what DOC's Python plans with (`Mm(210)` by `Mm(297)` less `Pt(54)` margins: 9746 by 14677 twips); it is what the
/// Python oracle's decisions were made on and is kept for comparing with it. [`Page::DOC_LOOK`] is what the writer really lays the table on: A4 with the DOC
/// look's 1 inch margins, 9026 by 13958 twips (`doc-look`'s usable width; the handler's tests assert the two agree). The job uses `DOC_LOOK`: a Python row
/// estimated on columns 7.4 % wider than Word's was estimated about 7 % short.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page {
    pub text_width: i64,
    pub text_height: i64,
}

impl Page {
    pub const PYTHON: Page = Page { text_width: A4_WIDTH - 2 * MARGIN, text_height: A4_HEIGHT - 2 * MARGIN };
    pub const DOC_LOOK: Page = Page { text_width: DOC_LOOK_TEXT_WIDTH_TWIPS * 635, text_height: DOC_LOOK_TEXT_HEIGHT_TWIPS * 635 };
}

/// A4 and margins as DOC's Python passes them (`Mm(210)`, `Mm(297)`, `Pt(54)`), in EMU.
pub const A4_WIDTH: i64 = 7_560_000;
pub const A4_HEIGHT: i64 = 10_692_000;
pub const MARGIN: i64 = 685_800;

/// The DOC look's A4 text area in twips: 11906 - 2 x 1440 and 16838 - 2 x 1440.
pub const DOC_LOOK_TEXT_WIDTH_TWIPS: i64 = 9026;
pub const DOC_LOOK_TEXT_HEIGHT_TWIPS: i64 = 13958;

/// python-docx stores widths in twips: an EMU width written and read back is rounded (ties to even) to whole twips.
pub fn twips_round_trip(emu: i64) -> i64 {
    ((emu as f64 / EMU_PER_TWIP).round_ties_even() as i64) * 635
}

/// Column widths for one or two languages on `page`, as DOC's `generate_docx` computes them (the text width, halved for two languages), in EMU.
pub fn column_widths_on(page: Page, has_lang1: bool) -> Vec<i64> {
    let printable = page.text_width;
    if has_lang1 {
        let w = (printable as f64 * 0.50) as i64;
        vec![w, w]
    } else {
        vec![printable]
    }
}

/// [`column_widths_on`] the DOC look's page (the columns the writer lays: 4513 + 4513 or 9026 twips).
pub fn column_widths(has_lang1: bool) -> Vec<i64> {
    column_widths_on(Page::DOC_LOOK, has_lang1)
}

/// `estimate_cell_height` over paragraph text lengths.
pub fn estimate_cell_height(width_emu: i64, lengths: &[usize]) -> i64 {
    let chars_per_line = (((width_emu - ESTIMATED_CELL_PADDING) as f64 / (ESTIMATED_FONT_SIZE as f64 * 0.47)) as i64 - ESTIMATED_WRAP_WASTE_CHARS).max(1);
    let line_height = ESTIMATED_FONT_SIZE as f64 * 1.4;
    let mut height = 0.0f64;
    for &len in lengths {
        let lines = ((len as i64 + chars_per_line - 1) / chars_per_line).max(1);
        height += lines as f64 * line_height + ESTIMATED_PARAGRAPH_SPACING;
    }
    height as i64
}

/// What the writer must apply to one row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowPlan {
    /// `w:trPr/w:cantSplit`
    pub cant_split: bool,
    /// `pageBreakBefore` on the first paragraph of every cell that has content
    pub page_break_before: bool,
    /// Estimated row height in EMU (the maximum over cells), for the report.
    pub estimated_height: i64,
}

/// `keep_passage_on_one_page`'s decision for a row. `cells` holds, for each cell that has content, the character lengths of its paragraphs (the reference
/// line first); `widths` the column widths in EMU. `row_index == 0` means no previous row, so no page break is requested.
pub fn plan_row(cells: &[(usize, &[usize])], widths: &[i64], row_index: usize) -> RowPlan {
    plan_row_on(Page::DOC_LOOK, cells, widths, row_index)
}

/// [`plan_row`] against the text height of `page`.
pub fn plan_row_on(page: Page, cells: &[(usize, &[usize])], widths: &[i64], row_index: usize) -> RowPlan {
    let page_content_height = page.text_height as f64;
    let mut row_height = 0i64;
    for (col, lengths) in cells {
        let w = widths.get(*col).copied().unwrap_or(0);
        row_height = row_height.max(estimate_cell_height(twips_round_trip(w), lengths));
    }
    let tall = row_height as f64 > page_content_height * PAGE_FILL_LIMIT;
    RowPlan { cant_split: !tall, page_break_before: tall && row_index > 0, estimated_height: row_height }
}

/// DOC's own keep-together unit tests (`tests/unit/test_passages_docx_keep_together.py`) re-expressed against the planner's decisions (the XML assertions
/// about `keepLines`/`keepNext` belong to the writer, stage 3).
#[cfg(test)]
mod tests {
    use super::*;

    // DOC's own tests were written for Python's page (their lengths sit on its limits), so they run on [`Page::PYTHON`];
    // the same shapes on the real page are asserted at the lengths that page's limits give (`on_the_real_page_...` below).
    /// One-language row: the reference line (8 chars) and `paras` passage paragraphs.
    fn one(rows: &[Vec<usize>]) -> Vec<RowPlan> {
        let w = column_widths_on(Page::PYTHON, false);
        rows.iter().enumerate().map(|(i, p)| plan_row_on(Page::PYTHON, &[(0, p.as_slice())], &w, i)).collect()
    }
    fn two(rows: &[(Vec<usize>, Vec<usize>)]) -> Vec<RowPlan> {
        let w = column_widths_on(Page::PYTHON, true);
        rows.iter().enumerate().map(|(i, (a, b))| plan_row_on(Page::PYTHON, &[(0, a.as_slice()), (1, b.as_slice())], &w, i)).collect()
    }
    /// a verse of `n` characters in one paragraph, after the reference line
    fn prose(n: usize) -> Vec<usize> {
        vec![8, n]
    }
    fn poetry(lines: usize) -> Vec<usize> {
        let mut v = vec![8];
        v.extend(std::iter::repeat(14).take(lines));
        v
    }

    #[test]
    fn short_rows_are_kept_whole_with_no_page_break() {
        let p = one(&(1..=5).map(|_| prose(20)).collect::<Vec<_>>());
        assert!(p.iter().all(|r| r.cant_split && !r.page_break_before));
    }
    #[test]
    fn passage_longer_than_a_page_is_not_cant_split() {
        let p = one(&[poetry(400), prose(20)]);
        assert!(!p[0].cant_split && p[1].cant_split);
        assert!(!p[0].page_break_before, "first row never breaks before");
    }
    #[test]
    fn long_single_paragraph_prose_is_not_cant_split() {
        assert!(!one(&[prose(400 * 20)])[0].cant_split);
    }
    #[test]
    fn tall_passage_in_either_language_leaves_row_splittable() {
        assert!(!two(&[(prose(20), poetry(400))])[0].cant_split);
    }
    #[test]
    fn page_filling_passages_stay_cant_split() {
        assert!(one(&[prose(2000), prose(3500)]).iter().all(|r| r.cant_split));
        assert!(two(&[(prose(1000), prose(1000)), (prose(1600), prose(1600))]).iter().all(|r| r.cant_split));
    }
    #[test]
    fn over_a_page_passage_after_short_one_starts_fresh_page() {
        let p = one(&[prose(800), prose(8000)]);
        assert!(p[0].cant_split && !p[0].page_break_before);
        assert!(!p[1].cant_split && p[1].page_break_before);
    }
    #[test]
    fn either_language_over_a_page_breaks_before_the_row() {
        let p = two(&[(prose(300), prose(300)), (prose(300), poetry(400))]);
        assert!(!p[1].cant_split && p[1].page_break_before);
    }
    #[test]
    fn first_row_over_a_page_has_no_break_and_short_rows_none() {
        let p = one(&[prose(8000)]);
        assert!(!p[0].cant_split && !p[0].page_break_before);
    }
    #[test]
    fn near_full_then_more_than_a_page() {
        let p = one(&[prose(3500), prose(3500), prose(8000)]);
        assert!(p[0].cant_split && p[1].cant_split && !p[0].page_break_before);
        assert!(!p[2].cant_split && p[2].page_break_before);
    }
    #[test]
    fn just_over_the_fill_limit_starts_a_fresh_page() {
        let p = one(&[prose(3500), prose(3700)]);
        assert!(p[0].cant_split && !p[1].cant_split && p[1].page_break_before);
    }
    #[test]
    fn a_row_with_one_empty_side_is_planned_from_the_side_that_has_content() {
        let w = column_widths(true);
        let p = plan_row(&[(1, prose(8000).as_slice())], &w, 3);
        assert!(!p.cant_split && p.page_break_before);
    }

    // ---- the page the estimate is made on (stage 5) ----

    #[test]
    fn the_job_is_planned_on_the_real_a4_look_columns() {
        assert_eq!(column_widths(true), vec![4513 * 635, 4513 * 635]);
        assert_eq!(column_widths(false), vec![9026 * 635]);
        assert_eq!(twips_round_trip(column_widths(true)[0]), 4513 * 635, "twips already: nothing to round");
        // Python's page, kept for the oracle: 9746 twips of text, two columns of 4873
        assert_eq!(column_widths_on(Page::PYTHON, true), vec![3_094_200, 3_094_200]);
        assert_eq!(twips_round_trip(3_094_200), 4873 * 635);
        assert_eq!(Page::DOC_LOOK.text_height, 13958 * 635);
    }

    #[test]
    fn narrower_columns_estimate_taller_rows_by_about_seven_percent() {
        let lens: Vec<usize> = vec![8, 400, 400, 400];
        let py = estimate_cell_height(twips_round_trip(column_widths_on(Page::PYTHON, true)[0]), &lens);
        let look = estimate_cell_height(column_widths(true)[0], &lens);
        let growth = look as f64 / py as f64 - 1.0;
        assert!(look > py && (0.04..0.12).contains(&growth), "{py} -> {look}");
        // one language: the whole text width
        assert!(estimate_cell_height(column_widths(false)[0], &lens) < look);
    }

    /// A row the Python page keeps whole (cantSplit) and the real page does not: the estimate crosses 90 % of the page's text height between the two.
    #[test]
    fn a_borderline_row_that_python_keeps_whole_is_not_kept_whole_on_the_real_page() {
        // find the longest single paragraph Python keeps whole, then show the real page splits it
        let one_py = |n: usize| plan_row_on(Page::PYTHON, &[(0, &[8, n])], &column_widths_on(Page::PYTHON, false), 1);
        let one_look = |n: usize| plan_row(&[(0, &[8, n])], &column_widths(false), 1);
        let n = (1..20_000).rev().find(|n| one_py(*n).cant_split).expect("some length fits");
        assert!(one_py(n).cant_split && !one_py(n + 1).cant_split);
        let m = (1..20_000).rev().find(|n| one_look(*n).cant_split).expect("some length fits");
        // a longer page holds more lines but the columns are narrower: both effects are in the numbers, stated here so a change of either shows up
        println!("longest one-paragraph one-language row kept whole: {n} characters on Python's page, {m} on the real A4 page");
        assert!(one_look(n).cant_split == (n <= m));
        assert_ne!(n, m);
    }

    /// DOC's keep-together shapes on the real page: with `n` the longest one-paragraph row the page keeps whole, a row of `n` stays together, one of
    /// `n + 1` may split and (not first) starts a fresh page, and a short row after it is unaffected.
    #[test]
    fn on_the_real_page_the_same_shapes_hold_at_that_pages_limits() {
        let w = column_widths(false);
        let plan = |rows: &[usize]| -> Vec<RowPlan> { rows.iter().enumerate().map(|(i, n)| plan_row(&[(0, &[8, *n])], &w, i)).collect() };
        let n = (1..40_000).rev().find(|n| plan(&[*n])[0].cant_split).expect("a length fits");
        let p = plan(&[n, n]);
        assert!(p.iter().all(|r| r.cant_split && !r.page_break_before), "page-filling passages stay cant_split");
        let p = plan(&[800, n + 1]);
        assert!(p[0].cant_split && !p[1].cant_split && p[1].page_break_before, "just over the fill limit starts a fresh page");
        let p = plan(&[n + 1, 20]);
        assert!(!p[0].cant_split && !p[0].page_break_before && p[1].cant_split, "first row over a page: no break; the next is whole");
        // two languages: either side over the limit splits the row; the narrower columns reach it at a shorter text
        let w2 = column_widths(true);
        let m = (1..40_000).rev().find(|n| plan_row(&[(0, &[8, *n]), (1, &[8, 20])], &w2, 1).cant_split).expect("a length fits");
        assert!(m < n, "half-width columns hold fewer characters per page: {m} < {n}");
        assert!(!plan_row(&[(0, &[8, 20]), (1, &[8, m + 1])], &w2, 2).cant_split);
    }
}
