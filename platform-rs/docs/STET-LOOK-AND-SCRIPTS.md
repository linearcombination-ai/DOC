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

## Header and footer: the Passages document's

Header: an empty `Header` paragraph, then the phrase, a tab (the style's centre stop is cleared in the paragraph so the tab goes to the right margin), `LANG0/LANG1`. Footer: one
`Footer` paragraph: tab, `PAGE`, tab, "Generated on ..." at 10 pt. No colour of their own (DOC's text colour, no grey), no tab stops of their own: the `Footer` style's stops are half and all
of the text column (4513 and 9026 twips on A4), so the page number is centred and the time sits at the right margin. Python's footer stops are `usable_width / 2` and
`usable_width - 720` in EMU written as twips (3095307 and 6189895): gone.

## The beginning of the double-spaced sample

The stage 6 sample was made from a crafted source whose first table row is a column header (`Terms (Strongs) | Definition`). A row with no reference and no bold list is read as a word by
Python and by the default set (`skip_suspect_rows`, S7, stays off: it is a behaviour of STET), so the document began with a word "Terms (Strongs)", the definition "Definition" and a table
with only its header row, then the next word's heading without space above it (Python's `reduce_spacing_around_tables` zeroed the heading's space). Not a writer defect and not the
double spacing. The stage 7 sample is the real English file; the writer no longer zeroes spacing around tables and the word's heading has 18 pt above it.

## Fonts of non-Latin scripts

Cause of the empty boxes: Word draws a character from the font slot of its class: ASCII `ascii`, other Latin, Greek and Cyrillic `hAnsi`, East Asian `eastAsia`, the complex scripts (Arabic,
Hebrew, the Indic scripts, Thai, Khmer, ...) `cs`. The python-docx template names no `cs` font and DOC's look names Noto Sans in all four slots, a face without Gujarati glyphs; every
run's language was `bidi=ar-SA`. Word on Windows did not fall back to a face with the glyphs. `doc_wordtable::script` gives each run of such text `w:rFonts`, `w:lang` and the `Cs`
twins; the table is in `script.rs` (`SCRIPTS`) and the report lists it. Latin, Greek and Cyrillic runs are written exactly as before. Not done: right-to-left paragraph direction
(`w:bidi`) for Arabic, Hebrew and the other right-to-left scripts, so such a paragraph is aligned left; Word still lays the characters out right to left within the line.

DOC's own writer (`doc-docx`, and DOC's Python) has the same cause for the same text. They are not changed (DOC is production; the Python is untouched); the report says so.

## Open items (stage 7)

* **Right-to-left paragraph direction** (`w:bidi`) and Han variants (Traditional Chinese and Japanese Han use the Simplified-Chinese face): not done.
* **Word rendering** of every sample is unseen: LibreOffice crashes on the build host, so the XML was checked and the captain's Word check is the first look.
* **abu, 1 Thessalonians 1:10 (live data):** in the L-C comparison with DOC's FastAPI stack the real en to abu document differs in exactly one cell: the Rust reader finds the verse's text, Python's
  (the dotnet USFM parser's) answer is an empty cell, with `-bridge_aware_lookup,-bullet_styles`. The comparison names it (`KNOWN_DIFFERENT` in `ci/stet_lc.py`) and fails on any other difference. The
  verse corpus job proves the readers equal on 34 pinned books; this live book is not among them. Not diagnosed.
* **DOC's own e2e test `test_send_email_with_es_419_ulb_jud_pdf`** failed once on DOC's own stack ("No verses found in HTML"): a content fetch of that run, not STET.
