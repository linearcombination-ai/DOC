# STET Word document: DOC's look, the flush-left table, the footer and the fonts of non-Latin scripts (stage 7, part A)

What changed after the captain's Word check of the stage 6 samples (round 9), and the rule each change keeps. `WORDTABLE-HELPERS.md` has the crate surface.

## Look: DOC's, as Passages has it

`doc-stet-handler/src/docx.rs` maps the job to `doc_wordtable::stet::StetDocument`; the writer takes the styles table, numbering and page of `doc-look`: A4 (11906 x 16838), 1 inch
margins, header and footer 0.5 inch, Noto Sans 12 pt, 4 pt after, single spacing. The word is `Heading 2` (DOC's `Heading 1` is the centred resource title), the definition `Normal` and
`List Bullet`, the table `Table Grid`. The content is Python's, to the letter (`ci/stet_docx_compare.py`).

## The heading, the definition and the table share the left edge

Cause of the stage 6 defect: python-docx's table was 6.77 inches wide, centred, on a text column of 6.27 inches, so the outline stood a quarter inch outside the text column, and
the cell text three quarters of a cell margin outside the heading. Now the table is as wide as the text column plus one cell margin (108 twips) on each side (9242 twips, columns
4159 / 4159 / 924), left aligned with `tblInd` -108, and the settings set Word's compatibility mode 15 (in which `tblInd` places the outline; older modes put the text there): the
**cell text of the first column starts at the left margin**, where the heading and the definition start, and the last column's text ends at the right margin. The grid's outline
stands one cell margin (0.075 inch) outside it, as in Word 2010's tables. If the captain prefers the outline on the margin and the text 0.075 inch inside, it is `CELL_MARGIN`
and `tblInd` 0 in `docx.rs`.

## The Status header fits its column (stage 8)

Cause of the defect the captain saw in round 10 ("Statu" / "s" in en-es-419, tpi-en and the double-spaced sample): the third column was 10 % of the table, 924 twips, 708 of
text between the cell margins, and the word "Status" in bold 12 pt Noto Sans is 761 twips wide (Word breaks a word only when the word alone is wider than the cell). Now the
third column is 10 % **or as wide as the widest word of its two cells (the status header and the OK) needs, whichever is more**, and the first two columns share the rest: English
(and Indonesian, Portuguese) 1070 twips, Cebuano ("Kahimtang", the widest) 1700. The measure is `doc-stet-handler/src/header_fit.rs`: the bold advance widths of Noto Sans Bold
(Gujarati: Noto Sans Gujarati Bold) at 12 pt from `header_metrics_gen.rs` (made by `ci/gen_header_metrics.py`), plus 12 % for kerning, a substituted face (Word on Windows draws
Gujarati in Nirmala UI) and hinting. `tests/header_fit.rs` measures every header word of every one of the 13 languages against its column, and shows that the old 924 twips fail for
"Status". Passages has no header row (its table is the borderless text table; its running header is a paragraph) and DOC's own Rust writer writes no table, so neither has the defect.
Not done: a header of several words that does not fit one line (Bulgarian "Текущо състояние", 2291 twips) wraps between its words, which Word does anyway.

## Header and footer: the Passages document's

Header: an empty `Header` paragraph, then the phrase, a tab (the style's centre stop is cleared in the paragraph so the tab goes to the right margin), `LANG0/LANG1`. Footer: one
`Footer` paragraph: tab, `PAGE`, tab, "Generated on ..." at 10 pt. No colour of their own (DOC's text colour, no grey), no tab stops of their own: the `Footer` style's stops are half and all
of the text column (4513 and 9026 twips on A4), so the page number is centred and the time sits at the right margin. DOC's own Bible documents have the same shape since 2026-12-08 (tab, "Page n of N", tab, "Generated on ..." at 10 pt; `docs/RUNBOOK.md`, "The footer's Generated on line"). Python's footer stops are `usable_width / 2` and
`usable_width - 720` in EMU written as twips (3095307 and 6189895): gone.

## The beginning of the double-spaced sample

The stage 6 sample was made from a crafted source whose first table row is a column header (`Terms (Strongs) | Definition`). A row with no reference and no bold list is read as a word by
Python and, until 2026-12-10, by the default set (`skip_suspect_rows`, S7: the captain then made it a default, so such a row is still an entry but a `source_header_row` warning names it), so the document began with a word "Terms (Strongs)", the definition "Definition" and a table
with only its header row, then the next word's heading without space above it (Python's `reduce_spacing_around_tables` zeroed the heading's space). Not a writer defect and not the
double spacing. The stage 7 sample is the real English file; the writer no longer zeroes spacing around tables and the word's heading has 18 pt above it.

## The bridge note in a cell (stage 8)

When a cell's text is a bridge's (`bridge_aware_lookup` found the verse inside `19-20`, finding `verse_from_bridge`) the cell shows the text and, on a paragraph of its own under it,
a small (9 pt) italic note in the source language's words, "Text of the bridge 19-20." (`doc-stet` `BRIDGE_NOTES`, 13 languages; the job carries the template as `bridge_note`, the
passage the labels as `source_bridges` / `target_bridges`). Several bridges of one reference are named together. Passages carries the same note in its cells (English only: Passages
has no localised strings, its footer is English as built). The translations are the worker's and need a native reader.

## Fonts of non-Latin scripts

Cause of the empty boxes: Word draws a character from the font slot of its class: ASCII `ascii`, other Latin, Greek and Cyrillic `hAnsi`, East Asian `eastAsia`, the complex scripts (Arabic,
Hebrew, the Indic scripts, Thai, Khmer, ...) `cs`. The python-docx template names no `cs` font and DOC's look names Noto Sans in all four slots, a face without Gujarati glyphs; every
run's language was `bidi=ar-SA`. Word on Windows did not fall back to a face with the glyphs. `doc_wordtable::script` gives each run of such text `w:rFonts`, `w:lang` and the `Cs`
twins; the table is in `script.rs` (`SCRIPTS`) and the report lists it. Latin, Greek and Cyrillic runs are written exactly as before. Not done: right-to-left paragraph direction
(`w:bidi`) for Arabic, Hebrew and the other right-to-left scripts, so such a paragraph is aligned left; Word still lays the characters out right to left within the line.

DOC's own writer (`doc-docx`) had the same cause for the same text; since stage 8 it uses the same mechanism (`script.rs` moved from `doc-wordtable` to `doc-docx`, which `doc-wordtable`
re-exports): body runs, titles and running headers; the Python generator is untouched. In DOC's goldens (written by the Python generator) only the `edge` fixture changes (its Japanese
line): `tests/golden.rs` removes what the mechanism adds (the script elements in run properties, the font table part with its content type and relationship) and joins the runs it splits
before comparing, and asserts that every other fixture has nothing to remove.

**Round 10, markup change.** The captain's Word still drew boxes with the `cs` slot only. Word reads the `cs` face for a character it counts as complex-script, and whether it counts an
Indic character as complex depends on the editing languages enabled in the installation; when it does not, it reads the `hAnsi` face (Noto Sans: no Gujarati). A script run now names
its face in **all four slots** (`ascii`, `hAnsi`, `eastAsia`, `cs`) with the hint, and complex scripts carry the `w:cs` flag; so a piece of a script is a run of its own (Latin letters
beside it keep the default font). `fonts-diagnostic.docx` lists each script's line in several candidate faces and in the three markups (A: the stage 7 markup, B: all slots, C: all
slots and the flag) for the captain to say which render. This is the likely cause; it is unverified until the captain's Word check.

## abu, 1 Thessalonians 1:10: diagnosed, a deliberate difference (stage 8)

In the L-C comparison with DOC's FastAPI stack the real en to abu document differs in one cell: the Rust reader finds the verse's text, Python's cell is empty. Diagnosis, from CI runs against the live abu USFM (`ci/abu_diag.py`, `ci/abu_sidecar.py`):

* The USFM DOC's worker split for the chapter (`abu_reg_1th_1.usfm`) holds verse 10 in full, as the last verse of the chapter.
* The chapter's text starts straight after `\c 1`, with no paragraph marker (`\p`), and verse 1 has no `\v 1`.
* DOC's dotnet USFM sidecar, given that file, answers **HTTP 500 "An error occurred during processing"** and writes no HTML. Controls through the same sidecar and volume: a trivial chapter converts (200); the same chapter with a `\p` added before its text converts (200, 2104 bytes); the chapter without its first lines converts (200).
* So in DOC's Python app the whole chapter 1 of that book is empty, whatever verse is asked; in the document the other chapter-1 cell, 1:1, is empty on both sides (the verse has no `\\v 1` marker, the Rust job reports `verse_missing`), so 1:10 is the only chapter-1 cell where the two differ. (DOC's code ignores the failed conversion and reads no verses.)
* The Rust reader is lenient: it reads that text and verse 10. This is the correct content, so **the Rust side is not changed**; the difference is deliberate and named in `KNOWN_DIFFERENT` (`ci/stet_lc.py`), which still fails on any other difference. Not touched: DOC's sidecar (production).

## Open items

* **Right-to-left paragraph direction** (`w:bidi`) and Han variants (Traditional Chinese and Japanese Han use the Simplified-Chinese face): not done.
* **Word rendering** of every sample is unseen: LibreOffice crashes on the build host, so the XML was checked and the captain's Word check is the first look.
* **DOC's own e2e test `test_send_email_with_es_419_ulb_jud_pdf`** failed once on DOC's own stack ("No verses found in HTML"): a content fetch of that run, not STET.
