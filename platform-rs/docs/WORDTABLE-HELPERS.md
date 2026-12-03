# doc-wordtable: the helper surface it takes from doc-docx, what it owns, and the dependency direction

Stage 3 of the STET and Passages conversion (captain's call Q2: a new crate `doc-wordtable`, the `doc-docx` helper surface agreed first). Written before the writer, so
the check and the cut exist before anything depends on them. Short on purpose.

## What `doc-wordtable` is

A pure writer for **table documents**: a package (zip of WordprocessingML parts), the styles table of a look, one table, header and footer with fields, the caller's
character styles, keep-together properties. `fn write(&Document) -> Result<Vec<u8>, WordTableError>`: no I/O, no clock, no panics on input. Passages is its first user (the
Passages mapping from `PassagesDocJob` lives in `doc-passages-handler`, section 3); STET (stage 6) extends it (`Table Grid`, header row repeat, a second section).

It is **not** DOC's writer: DOC's HTML-parts-to-docx path (`doc-docx::body`, the interleaver's output) is not used, and DOC's paragraph rules are not applied to the table
(captain's Q7). **The look is a choice of the document** (`Document::look`, stage 3b):

* `Look::Doc`: DOC's look, from `doc-look`. Passages uses it (the captain's call after the stage 3 Word check: Passages mimics DOC, from "Proposed DOC format.docx").
  `styles.xml` is `doc_look::docx::styles_xml(&LOOK)`, the function DOC's own writer calls (document defaults 12 pt Noto Sans, 4 pt after, single spacing; the 27 styles
  with their fonts, sizes and colours: headings, `Header`, `Footer`, `VerseNumber`, ...), the caller's character styles appended; `numbering.xml` is
  `doc_look::docx::numbering_xml()` (the list styles point at it); `settings.xml` is DOC's; the page is `LOOK.page` (A4, 1 inch margins, header and footer 0.5 inch: usable width 9026 twips).
* `Look::PythonDocx { page, fonts, header_size_half_points }`: the look of python-docx's default template (Cambria body text, the page the caller says), which the stage 3
  Passages output had. Kept so a table document that must not take DOC's look can still be written; **STET stays as it was** (stage 6 chooses).

The footer's tab stops are the style's (`Footer`: centre at half and right at all of the usable width, `LOOK` for DOC's, computed from the page for python-docx's), so a
paragraph that only has `Tab, PAGE, Tab, text` puts the number in the centre and the text at the right. Adding stops of its own at other positions would give the style's
and its own (the stage 3 defect: the text landed on a second centre stop next to the number); `ci/passages_docx_compare.py` and a Rust test check the effective stops.

## 1. What it takes from `doc-docx` (public today; no change to `doc-docx`)

| item | used for | status |
|---|---|---|
| `doc_docx::package::zip_files(&[(String, Vec<u8>)]) -> Result<Vec<u8>, DocxError>` | the zip container, every part deflated, in the order given | `pub` already |
| `doc_docx::package::read_parts(&[u8])` | tests only (open the produced zip, read a part) | `pub` already |
| `doc_docx::base::escape`, `escape_attr` | XML text and attribute escaping | `pub` already |
| `doc_docx::DocxError` (`DocxError::render`) | the one error type of the zip layer, wrapped in `WordTableError::Package` | `pub` already |

That is the whole surface: four items, all already `pub`, so **`doc-docx` is not edited by this stage** and DOC's output is byte-identical by construction (the existing
goldens, `DOC_DOCX_ENGINE=compare` and the Python oracle compare run unchanged in the `[docx]` jobs). If a later stage needs a fifth item (for example the private
`base::field`, which writes a complex field), it is made `pub` in its own commit with the goldens as proof; this stage writes its fields itself (`fldSimple`).

Deliberately not taken:

* `base::para`, `base::runs_for`, `base::sect`, `build_base`: they write DOC's cover, license, hyperlinks to the BibleInEveryLanguage URLs and logo; a table document has
  none of them, and they take DOC's `Look`.
* (stage 3 listed `doc_look::docx::styles_xml`, `numbering_xml` and the `Look` table here as DOC's style rules; stage 3b takes them: see "What it takes from `doc-look`" below. What
  is still not taken: DOC's *paragraph rules*, i.e. which style a paragraph gets: cell paragraphs are `Normal`, the table, the keep-together properties and the reference
  styles are Passages' own.)
* anything of `body`, `html`, `entities`, `unescape`: the HTML-to-WordprocessingML path.

`doc-wordtable` therefore depends on `doc-docx` for the container and escaping, on `doc-look` for the look (below), and on nothing else of the workspace.

## 1b. What it takes from `doc-look` (stage 3b; the rule in `check_deps.py` already allowed it)

| item | used for |
|---|---|
| `doc_look::table::LOOK` (`LOOK.page`, `LOOK.style(id)`) | the page (twips), whether a paragraph or character style id is declared by the look (the validator) |
| `doc_look::docx::styles_xml(&LOOK)`, `numbering_xml()`, `tw` | `word/styles.xml`, `word/numbering.xml`, inches to twips: the functions DOC's own writer calls, so the table cannot disagree with DOC's |

`doc-look` is the bottom of the graph (it depends on nothing of the workspace) and is already allowed to `doc-docx`; `doc-wordtable -> doc-look` adds no path to DOC's writer,
interleaver, shells or apps. DOC's output is untouched: `doc-look` and `doc-docx` are not edited, and the goldens and the Python oracle run unchanged.

## 2. What `doc-wordtable` owns

Package parts (`[Content_Types].xml`, `_rels/.rels`, `word/document.xml`, `word/_rels/document.xml.rels`, `word/styles.xml`, `word/numbering.xml` (DOC look), `word/settings.xml`,
`word/header1.xml`, `word/footer1.xml`, `docProps/core.xml`), the styles table, `Paragraph`/`Run`/`Cell`/`Row`/`Table` serialisation with the property order the schema requires
(`pStyle, keepNext, keepLines, pageBreakBefore, tabs, spacing, jc` and `rStyle, i, color, sz, vertAlign`), the page set-up (`pgSz`, `pgMar`, `cols`, `docGrid`), the
fields, and its own typed error. Nothing of it is shared back into `doc-docx`.

## 2b. The STET writer (stage 6, DOC's look since stage 7): `doc_wordtable::stet`, and `script`

A second, pure writer beside the Passages one: `StetDocument` to the bytes of a `.docx` (`parts` and `write`). Since stage 7 (the captain's call, round 9) it has **DOC's look**,
like the Passages document: the styles table, numbering, settings base and A4 page of `doc-look`, the same `Header` and `Footer` styles, a word as `Heading 2`, `List Bullet`,
`Table Grid` (one table per word, borders; the style is the one addition to DOC's table), a repeating header row (`tblHeader`), `cantSplit` text rows, a vertically centred
checkbox cell, runs with explicit bold or not-bold, a section break to a ruled closing page. The table is `tblW` its grid, `tblInd` one cell margin outside the margin, with
Word 2013's compatibility mode written in the settings, so the **cell text starts on the left margin** like the headings and the definitions (`docs/STET-LOOK-AND-SCRIPTS.md`).
It makes no content decision (the handler's `docx.rs` maps the job to it) and reads no clock. Tested in `tests/stet.rs`; its content against DOC's Python is compared in CI by
`ci/stet_docx_compare.py` (11 of 11 documents; the allow-list names every look difference).

`script.rs` (both writers): the script of a piece of text, and for the scripts Word draws from another font slot than the Latin one (Indic, Arabic, Hebrew, Thai, Khmer,
Burmese, Tibetan; CJK; Ethiopic, Georgian, Armenian) the face, the language and the slot (`w:rFonts`, `w:lang`, the `Cs` twins of bold, italic and size); a `word/fontTable.xml` with
each face and its macOS alternative as `w:altName` is added when a document names one. A Latin document is unchanged.

## 3. Dependency direction (enforced by `ci/check_deps.py`)

```
doc-look  <-  doc-docx  <-  doc-wordtable  <-  doc-passages-handler (shell)  ->  doc-passages (logic, pure)
                                           <-  doc-stet-svc (stage 6, shell)
```

* `doc-wordtable` may depend on `doc-docx` and `doc-look` (it does both since stage 3b); **never** on a shell, an app crate, the interleaver, the markdown engine, `doc-canon`
  or `doc-app`. The rule `wordtable depends only on doc-docx and doc-look` (stage 3) is unchanged; stage 3b adds self-test cases for the markdown engine and for `doc-look` depending on the writer.
* DOC's own crates (`doc-docx`, `doc-look`, `doc-app`, `doc-shell`, `doc-interleave`, ...) **must not depend on `doc-wordtable`** (already the rule: it is in `NEW`).
* **Correction to the seams table** (`docs/STET-PASSAGES-SEAMS.md`, section 3 listed `doc-wordtable` as allowed for `doc-passages` and `doc-stet`): that cannot hold,
  because `doc-wordtable -> doc-docx` and the same table forbids the apps `doc-docx` (transitively). Resolution: the logic crates stay pure data (`PassagesDocJob`,
  later `StetDocJob`); the **mapping from a job to a `doc_wordtable::Document` and the call to `write` live in the shell crates** (`doc-passages-handler` now,
  `doc-stet-svc` later). `doc-wordtable` leaves `APP_ALLOWED`; `check_deps.py` gets the new rule and a self-test case for each way it can break.
