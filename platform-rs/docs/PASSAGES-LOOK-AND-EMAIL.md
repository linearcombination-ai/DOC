# Passages Word document: look, footer and email (stage 3b)

What changed after the captain's Word check of the stage 3 sample, and the rule each change keeps. Short on purpose; `WORDTABLE-HELPERS.md` has the crate surface.

## Look: DOC's

`doc-passages-handler/src/docx.rs` builds the `doc_wordtable::Document` with `Look::Doc`. The writer then takes from `doc-look` (the table the converged DOC writer reads): the styles table
(`styles_xml`: 12 pt Noto Sans, 4 pt after, single spacing, headings, `Header`, `Footer`, `VerseNumber`, ...), `numbering.xml`, DOC's `settings.xml`, and the page (A4, 1 inch margins,
header and footer 0.5 inch). What stays Passages' own: the borderless fixed table (columns share the page's usable width in the planner's proportions), the empty first paragraph of
every cell, the reference styles (`AvailableReference`, `UnavailableReference` italic `C8C8C8`), the keep-together properties, `Normal` cell paragraphs
(DOC's paragraph rules are not applied to the table: captain's Q7). Verse numbers are runs of DOC's `VerseNumber` style. Header text, page number and the footer's time carry no colour of their own: DOC's text colour, as in DOC's own header and footer (no grey chrome; the 10 pt size of the time stays). STET is not touched (`Look::PythonDocx` keeps the python-docx look).

The planner (`doc-passages`, keep-together estimates) is unchanged: it still estimates row heights for the A4 columns the Python code had, so the `cantSplit` and `pageBreakBefore`
decisions are Python's, identical (16 tests, 15 documents). DOC's A4 page has 1 inch margins (usable width 9026 twips, 6.27 in) where Python's had 54 pt (9746): the columns are about 7 % narrower, so a row's real height is a little more than estimated.

## Footer

One paragraph: tab, `PAGE` field, tab, "Generated on ...". The `Footer` style carries a centre stop at half and a right stop at all of the usable width; the paragraph adds none. The page
number is centred and the time sits at the right margin. (Stage 3, like Python, added a second pair of stops at A4 positions on the paragraph, so the time landed on a second centre stop
next to the number.) Checked by `crates/doc-passages-handler/tests/look.rs` (effective stops) and by `ci/passages_docx_compare.py` (`rust_look_problems`).

## Email

`PassagesHandler::email_step` runs for a document just made and for one served from the cache: whenever the payload has `email_address`, the mail is sent (Python sent none on a cache hit).
It is DOC's task-idempotent step (`doc_jobs::email`): one record per *task id* (`none -> sending -> sent`), so a retry or a redelivery of the same job never sends twice, while a second
request for the same cached document is another task and sends again. A refused send on a non-final attempt fails the job for a retry; the document stays, the retry finds it fresh and comes
back to the step. The result is an `email_*` finding in the findings file (replaced, not accumulated, on each run).

## Comparison with Python's document

`ci/passages_docx_compare.py` keeps the 15-document comparison. The differences from Python's documents that are the look are an explicit allow-list (`ALLOWANCES`, a reason each); the
table, keep-together properties, paragraphs, runs and reference styles are compared as before and stay identical. The Rust side must have exactly DOC's look (read from the doc-look golden).
