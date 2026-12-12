# Verse numbers in STET and Passages (task `doc-rs-verse-numbering-build`, captain, 2026-12-11/12)

Stet and Passages print the verse number the source writes, DOC's look: a raised number (Word character style `VerseNumber`), in a right-to-left column fenced with U+200F like DOC.
Nothing here changes DOC's output or options (`doc_look::verse_number` is the one piece of code the three apps share; DOC's HTML and Word runs through it and stays byte for byte as it was).

## The decisions (the captain's D1 to D9) and where each is

| # | Decision | Where | Flag (Passages / STET) |
|---|---|---|---|
| D1 | the number is the source's own label, as written: `7The`, `4a`, `8,9`, `8"`; a finding says why the raised number is long | `doc_verse::VerseText.written` (+ `bare_lines`: the text without the glued word); finding `verse_label_not_plain` | `verse_label_as_written` / `verse_label_as_written` |
| D2 | a bridge (or list) asked whole prints once under its own label; asked in part it keeps its note | `print_bridges_once` in `doc-passages/src/build.rs`, `doc-stet/src/build.rs` | `bridge_printed_once` / `bridge_printed_once` |
| D3 | the first verse of a new chapter in a cross-chapter Passages reference shows `4:1` | `number_chapters` | `cross_chapter_number` / - (STET's reference grammar has one chapter) |
| D4 | a verse missing in one language shows its number and the quiet note `not in this Bible` in the reader's language | `fill_missing`, STET `source_verses`/`target_verses`; message `common_verse_missing_note` | `missing_verse_note` / `missing_verse_note` |
| D5 | STET cells show verse numbers too, single-verse cells included | `doc-stet-handler/src/docx.rs` `verse_cell` | - / `verse_numbers_shown` |
| D6 | with 4 asked and `4a`, `4b` in the source both print, each with its label | `ChapterVerses::lookup_all` | `segments_together` / `segments_together` |
| D7 | a leading zero prints as written (`05`) | `written` | (with D1) |
| D8 | right to left: the same fence STET, Passages and DOC already use | `doc_look::verse_number::fenced` (`doc_look::html::fence_verse_number`) | - |
| D9 | the number printed is the **found** verse's own label; nothing depends on the asked number (the key lookup by number is unchanged), so the later versification mapping needs no rework | `PassageVerse.found`, `VerseCell.found` | - |

The notes (the bridge note `Text of the bridge 5-6.`, the missing verse note) stand on **their own line** after the verse text (flag `notes_own_line` in Passages; STET's bridge note was
already its own paragraph). The mapping of verse numbers between two numberings is **not** part of this change (`docs/VERSIFICATION.md`, "What the later mapping slice needs").

## Flags

Every decision is a flag named for the behaviour it turns on, off in `as_built` (Python-compatible, `python-parity` builds only) and on in the product default.

* Passages (`doc-passages/src/compat.rs`, 14 flags now, the last is `note_language_in_context`): `verse_label_as_written`, `segments_together`, `bridge_printed_once`, `cross_chapter_number`, `missing_verse_note`, `notes_own_line`.
* STET (`doc-stet/src/compat.rs`, 18 flags now, the last is `note_language_in_context`): `verse_numbers_shown`, `verse_label_as_written`, `segments_together`, `bridge_printed_once`, `missing_verse_note`.
* `doc-verse` (`Compat`, 9 flags): `label_as_written`, `segments_together` (the two the model needs).
* `DOC_PASSAGES_COMPAT` and `DOC_STET_COMPAT` accept the new names (`-verse_numbers_shown` turns one off).

With the six (five) flags off the documents are byte for byte what they were: `tests/verse_numbers.rs` of both handlers writes the product document and the "before" document of the same cases, and
the `docx_structure` oracle tests (built from Python's parsed entries, where the new fields are empty) are unchanged. A document's key carries a hash of the flags that differ from `as_built`, so
the key of every product-default Passages and STET document changes once (a cache miss and a new file).

## The finding `verse_label_not_plain` (info, STET and Passages)

A label that is not digits (or digits with a dash) gets one record per printed label, with the place of the cell: `In the {lang} text the verse number {label} is printed as the source writes it and is
not a plain number: ...` (`finding_verse_label_not_plain` in `catalog/en.json`, written by `doc_look::verse_number::not_plain_message`). The page shows it in the group "About the Bible text"
with the plain message `common_finding_verse_label_title` / `_explain` (English in `catalog/web/common/en.json`, machine drafts for the drafted languages, none approved; see `docs/L10N.md`) and up to ten
places as examples (`doc_jobs::findings_summary`). Kitchen will add its own lint later; this finding is the product's, for the person who is surprised by what is raised.

Not built: a finding for a segment that Python's `as_built` shadows (it can only appear in a `python-parity` build, and the product prints both segments).

## Evidence

* Goldens: `crates/doc-passages-handler/tests/golden/passages_verse_numbers.txt` and `crates/doc-stet-handler/tests/golden/stet_verse_numbers.txt`: the text of every cell for the cases C01 to C15 (C15 is a Passages
  case) and R1 to R5 (right to left), with the product's flags and with the new flags off (`UPDATE_GOLDEN=1` rewrites them). The books are `tests/numbers_fixtures.rs` (our own words; English, Spanish, Arabic).
* The comparison with DOC's Python: the as_built jobs allow no difference and are byte identical with the new flags off; the product-default jobs name three allowances in `ci/text_allowances.py`:
  `verse-number-shown`, `verse-missing-note`, `verse-bridge-printed-once` (`docs/COMPARISON.md`).
