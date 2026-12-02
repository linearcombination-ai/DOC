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

/// A4 and margins as DOC passes them (`Mm(210)`, `Mm(297)`, `Pt(54)`), in EMU.
pub const A4_WIDTH: i64 = 7_560_000;
pub const A4_HEIGHT: i64 = 10_692_000;
pub const MARGIN: i64 = 685_800;

/// python-docx stores widths in twips: an EMU width written and read back is rounded (ties to even) to whole twips.
pub fn twips_round_trip(emu: i64) -> i64 {
    ((emu as f64 / EMU_PER_TWIP).round_ties_even() as i64) * 635
}

/// Column widths for one or two languages, as DOC's `generate_docx` computes them, in EMU.
pub fn column_widths(has_lang1: bool) -> Vec<i64> {
    let printable = A4_WIDTH - 2 * MARGIN;
    if has_lang1 {
        let w = (printable as f64 * 0.50) as i64;
        vec![w, w]
    } else {
        vec![printable]
    }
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
    let page_content_height = (A4_HEIGHT - 2 * MARGIN) as f64;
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

    /// One-language row: the reference line (8 chars) and `paras` passage paragraphs.
    fn one(rows: &[Vec<usize>]) -> Vec<RowPlan> {
        let w = column_widths(false);
        rows.iter().enumerate().map(|(i, p)| plan_row(&[(0, p.as_slice())], &w, i)).collect()
    }
    fn two(rows: &[(Vec<usize>, Vec<usize>)]) -> Vec<RowPlan> {
        let w = column_widths(true);
        rows.iter().enumerate().map(|(i, (a, b))| plan_row(&[(0, a.as_slice()), (1, b.as_slice())], &w, i)).collect()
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
}
