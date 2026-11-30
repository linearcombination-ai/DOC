# The captain's third round: items 11 and 12 (Rust build)

## 11. No table of contents in the docx
`python/docx/base_docx.py`: the `TOC \o "1-2" \h \z \u` field paragraph, the empty paragraph after it and the page break that only placed it are gone; the section break that ends the front matter now follows the license block. The title strings, the license, the per-resource running headers (previous round) are untouched. Tests: `test_docx_items.py` (`test_no_table_of_contents_anywhere_in_the_package`, the blank-page test now counts the front matter's one hard page break); the header tests of the previous round pass unchanged. `pdfcheck` also fails when the docx has a TOC field or the PDF's text has "table of contents".

## 12. The PDF has the docx's look
Cause: the PDF was made from DOC's own HTML (the HTML output of the request) with DOC's CSS, which has no left indent for translation-note and Bible-commentary blocks; the docx is made from the core's proposed-look markup and the style table `python/docx/profile_look.py`, whose values come from `data/doc-style-requirements/proposed-doc-format.docx` (Heading 4 and Indented definition text: 0.2 in left; List Number 2 / List Bullet 3: 0.5 in; List Number 3: 0.75 in; hanging 0.25 in).

Method: one description of the look. `style_table.css()` writes the PDF stylesheet from the same `Profile` that writes the docx `styles.xml` (font, size, bold, colour, alignment, left and first-line indent, spacing before and after, line height, keep-with-next). Where Word and CSS differ: Word adds a paragraph's space-after and the next one's space-before while CSS margins collapse (space before is written as `padding-top`); contextual spacing in lists; the empty "Line space" paragraph gets one line of height; the chapter number is a two-line drop cap float; list markers hang 0.25 in; the verse number is a character style. `python/pdf_look.py` adds what a PDF page needs that a style table does not say: the front matter (the two title strings, the docx's license text), the running header (book, the resource in force where the page starts, the chapter) at 0.5 in and the footer (logo, "Page n of N") as margin boxes.

How it is wired: for a request with `generate_pdf`, the pipeline builds DOC's HTML as before (unchanged: DOC's tests parse it), then (`DOC_PDF_LOOK=docx`, default) runs the core a second time in the `proposed_look` structure (`pdf_look_parts` in `crates/doc-jobs/src/pipeline.rs`: locate and provision hit the same on-disk clones), writes `look-parts.json`, and hands it to the PDF job (`look_parts`); `python/pdf_worker.py` writes the look HTML and gives it to WeasyPrint or Prince. `DOC_PDF_LOOK=doc` gives the old PDF.

Proof: `python/pdfcheck.py` (glyph positions with pdfplumber, compared with the docx's styles resolved through `basedOn`), `python/tests/test_pdf_look.py` (also shows the check fails on a PDF without the indent), and CI job `pdf-look` (marker `[pdf]`).

## Docx constructs with no exact PDF equivalent
* Header and footer fields (STYLEREF, PAGE, NUMPAGES) are live in Word and fixed text in a PDF; the PDF follows the same rule with CSS strings.
* Line breaking, hyphenation and justification differ between Word, WeasyPrint and Prince; line and page breaks are not identical.
* Heading outline levels are Word navigation; the PDF has bookmarks only if the engine makes them.
* The list marker glyph: Word's Symbol bullet vs a Unicode bullet in the PDF (position equal, shape may differ).

## Evidence
CI run https://github.com/linearcombination-ai/DOC/actions/runs/46525152204 (markers `[pdf] [docx] [e2e]`): static (24 Python tests, mypy --strict), Rust tests, the docx job, the DOC e2e pass table on the Rust stack (334 passed, 0 failed, 132 skipped, the same as before) and the job `pdf-look`: both engines "matches the docx" (Heading 4 and Indented definition text at 14.4 pt = 0.2 in, List Number 2 and List Bullet 3 at 36 pt, List Number 3 at 54 pt, sizes and bold equal). The artifact `pdf-look` holds `luke.docx`, `luke-weasyprint.pdf`, `luke-prince.pdf`, the summary and page images.
