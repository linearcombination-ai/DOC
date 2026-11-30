# The captain's feedback round 2 on the TypeScript build (items 11 and 12)

Evidence tags: RAN, READ, INFERRED as in `FEEDBACK-ROUND.md`. The run URLs are in the report `data/doc-fb2-ts/report.md`.

## 11. No table of contents in the docx

`python/docxgen/base_docx.py` no longer writes the `TOC \o "1-2" \h \z \u` field, its two paragraphs, or the hard page break that only placed it. The front matter is now
cover page, license page, then the section break that ends it; the body's first section starts on a new page as before. Nothing else in the front matter moved: the title
strings, the license block, and the per-resource running-header sections (previous round, item 9) are untouched and their tests (`test_docx_running_header.py`,
`test_docx_links.py`) pass unchanged. `test_docx_front_matter.py` had a test that located the TOC to check there was no blank page; it now asserts there is no TOC
anywhere in the package (no field instruction, no text, no `docPartGallery`, no `updateFields`) and that the front matter ends with the license block and one section break.

## 12. The PDF has the docx's look

What was different: the PDF was DOC's own HTML (`as_built` markup) and DOC's own CSS (`header_enclosing.html`), which has no indents for the notes and commentary blocks;
the docx is built from the proposed-look markup and the style table in `python/docxgen/profile_look.py` (from `proposed-doc-format.docx`).

What it is now (`PDF_LOOK=docx`, the default; `PDF_LOOK=doc` gives the old PDF):

* The PDF is made from the same markup the docx generator reads (the core's `proposed_look` structure: `h1.resource-title`, `h2.tn-verse-ref`, `h4.tn-note`, `h4.bc-question`,
  `p.indented`, `li.num-2`, ...). A document job that asks for a PDF assembles twice: as built for the HTML file (DOC's tests parse that markup, it does not change) and
  in the proposed look for the PDF (`src/jobs/pipeline.ts`).
* The stylesheet is generated from the same style table that writes the docx's `styles.xml` (`style_table.css(LOOK)`): font, size, bold, colour, alignment, left and first-line
  indent, space before and after, line height, keep-with-next, per Word style. Differences between Word and CSS handled in `python/pdf_look.py` and `style_table.css`:
  Word adds space-after and the next space-before while CSS margins collapse (the space before is written as padding); contextual spacing for the lists; the empty
  "Line space" paragraph (a one-line-high block); the chapter number drop cap (a two-line float); list markers hanging 0.25 in before the text; the verse number character style.
* The front matter (the two title strings in `Title`, the license text in `License Text` 10 pt from the docx's own text) and the page furniture are the docx's: the header
  "book, resource, chapter" at 0.5 in from the top (the resource in force where the page starts, the chapter number first on the page, else the last before it: Word's STYLEREF)
  and the footer with the logo and "Page n of N" at 0.5 in from the bottom.
* Where the docx has a construct with no PDF equivalent, it is listed in the report (the editable fields: Word updates `STYLEREF`, `PAGE` and `NUMPAGES` itself, a PDF has fixed text;
  Word's compatibility line breaking and hyphenation differ from the PDF engines; heading outline levels are PDF bookmarks only where the engine makes them).

The HTML file (what DOC's tests parse) is unchanged.

## How it is proved

* `python/pdfcheck.py` reads a docx's styles and paragraphs and a PDF's glyphs (pdfplumber) and checks, for every paragraph style the docx uses, that the paragraphs found in the PDF start at
  the margin plus the style's indent, centred where the style is centred, and have its size, weight and the font family. `python/tests/test_pdf_look.py` runs it on a sample (and shows it fails
  on a PDF without the indent: it is not vacuous). That test runs in the `static` job on every push.
* The `pdf-look` job (commit marker `[pdf]`, also `[all]`) starts the stack, requests ceb and en Luke with every resource type offered (translation notes and Bible commentary among them) as a
  docx, a WeasyPrint PDF and a Prince PDF, runs `pdfcheck` on both PDFs against the docx, and attaches the docx, both PDFs, the summary table and page images (the first four pages and the
  first page of each resource) as the artifact `pdf-look`.
