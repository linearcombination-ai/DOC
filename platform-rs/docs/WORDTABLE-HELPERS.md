# doc-wordtable: the helper surface it takes from doc-docx, what it owns, and the dependency direction

Stage 3 of the STET and Passages conversion (captain's call Q2: a new crate `doc-wordtable`, the `doc-docx` helper surface agreed first). Written before the writer, so
the check and the cut exist before anything depends on them. Short on purpose.

## What `doc-wordtable` is

A pure writer for **table documents**: a package (zip of WordprocessingML parts), a minimal styles table, one table, header and footer with fields, two character
styles, keep-together properties. `fn write(&Document) -> Result<Vec<u8>, WordTableError>`: no I/O, no clock, no panics on input. Passages is its first user (the
Passages mapping from `PassagesDocJob` lives in `doc-passages-handler`, section 3); STET (stage 6) extends it (`Table Grid`, header row repeat, a second section).

It is **not** DOC's writer: DOC's HTML-parts-to-docx path (`doc-docx::body`, the interleaver's output, `doc-look`'s style table) is not used. The look is the one the
Python Passages output has today (python-docx's default template: borderless table, Cambria body text at 11 pt, `Header` and `Footer` styles, the two reference
character styles), because the captain's rule (Q4, Q7) is that DOC's style rules are not applied to tables and Passages stays as it is.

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
* `doc_look::docx::styles_xml`, `numbering_xml`, the `Look` table: DOC's style rules (Q7: not applied to tables).
* anything of `body`, `html`, `entities`, `unescape`: the HTML-to-WordprocessingML path.

`doc-wordtable` therefore depends on `doc-docx` for the container and escaping only, and on nothing else of the workspace (`doc-look` is not needed: the Passages look is
python-docx's, not DOC's).

## 2. What `doc-wordtable` owns

Package parts (`[Content_Types].xml`, `_rels/.rels`, `word/document.xml`, `word/_rels/document.xml.rels`, `word/styles.xml`, `word/settings.xml`, `word/header1.xml`,
`word/footer1.xml`, `docProps/core.xml`), the styles table, `Paragraph`/`Run`/`Cell`/`Row`/`Table` serialisation with the property order the schema requires
(`pStyle, keepNext, keepLines, pageBreakBefore, tabs, spacing, jc` and `rStyle, i, color, sz, vertAlign`), the page set-up (`pgSz`, `pgMar`, `cols`, `docGrid`), the
fields, and its own typed error. Nothing of it is shared back into `doc-docx`.

## 3. Dependency direction (enforced by `ci/check_deps.py`)

```
doc-look  <-  doc-docx  <-  doc-wordtable  <-  doc-passages-handler (shell)  ->  doc-passages (logic, pure)
                                           <-  doc-stet-svc (stage 6, shell)
```

* `doc-wordtable` may depend on `doc-docx` (and, if STET needs fonts, `doc-look`); **never** on a shell, an app crate, the interleaver, the markdown engine, `doc-canon`
  or `doc-app`. New rule `wordtable depends only on doc-docx and doc-look`.
* DOC's own crates (`doc-docx`, `doc-look`, `doc-app`, `doc-shell`, `doc-interleave`, ...) **must not depend on `doc-wordtable`** (already the rule: it is in `NEW`).
* **Correction to the seams table** (`docs/STET-PASSAGES-SEAMS.md`, section 3 listed `doc-wordtable` as allowed for `doc-passages` and `doc-stet`): that cannot hold,
  because `doc-wordtable -> doc-docx` and the same table forbids the apps `doc-docx` (transitively). Resolution: the logic crates stay pure data (`PassagesDocJob`,
  later `StetDocJob`); the **mapping from a job to a `doc_wordtable::Document` and the call to `write` live in the shell crates** (`doc-passages-handler` now,
  `doc-stet-svc` later). `doc-wordtable` leaves `APP_ALLOWED`; `check_deps.py` gets the new rule and a self-test case for each way it can break.
