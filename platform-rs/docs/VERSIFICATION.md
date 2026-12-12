# Verse numbering (versification): `doc-scheme`, slice A (detect and flag)

Task `doc-rs-versification-slice-a` (captain, 2026-12-11). kitchen's `canon` (pin v0.1.29, `KITCHEN_REF`) is the one versification engine for DOC, STET and Passages. This slice
**detects and flags**: no cell, Word or PDF output of any app changes on a real input; the numbering of each Bible is found and written as findings, and Passages' cross-chapter
range reads a chapter's last verse from the Bible's own scheme instead of DOC's English table. Applying a mapping to cells (the notes "Asked 3:1; this Bible numbers it 2:28." and
"Not numbered in this Bible.") is a later slice. There is no versification option in DOC's page.

## The crate, and why it sits where it does

`crates/doc-scheme` is the only crate that names kitchen's versification types (`canon::Scheme`, `map`, `pairs`, `Inventory`, `sniff`). It holds:

* `SchemeId` (our id: kitchen's seven built-in schemes `org eng lxx vul rsc rso ulb`, by name), with `chapters`, `last_verse`, `verse_counts`; `SchemeId::fallback()` is `eng`, used for counts only when nothing at all is known;
* `Mapping` (`Same | Moved | Merged | Split | Absent`) and `map(from, to, &VerseRef)`; `PairUnit {here, there}` and `pair_units` / `differing_units` (kitchen's whole-book `canon::pairs`, as plain data); `unpaired`, the walk of two Bibles' verses over a pairing;
* `BibleFacts`: the chapters and verses of a Bible built from the product's parsed USFM (`add_book(&UsfmModel)`; a stitched Writer book is the same model), and `sniff(&BibleFacts)` returning the best scheme, `Confidence` (`Decided | Leaning | Undetermined`), the votes per scheme, the dissent list (rule names are kitchen's, TVTMS notation) and what matched no rule;
* the declared-scheme table (`data/declared.tsv`, below) and `resolve(lang, resource_type, &BibleFacts) -> Standing`.

The scheme belongs to a **resource** (language plus Bible type: `en/ulb`, `fr/f10`, `abu/reg`), not to a language: French has two Bibles and they differ.

Layering (`ci/check_deps.py`): `doc-scheme` needs `doc-books`, `doc-usfm` (the model it reads verses from) and what those need, nothing else of the workspace (`SCHEME_ALLOWED`); it is below the shells, the apps and the interleaver (`LOWER`); it may not go through `doc-canon`, `doc-kitchen` or `doc-lookup` (`doc-canon`, `doc-kitchen` and `doc-books` name `canon` for other reasons; a crate not in `CANON_DIRECT` that names `canon` is refused). It is **not** in `NEW`, so DOC's own path may use it later (a `parse` stage that sniffs per resource) while `doc-interleave` may not (it stays kitchen-free: guard rail 5; the verse pairing will reach it as plain data resolved by the shell). `doc-verse` re-exports `SchemeId`, so the apps (`doc-passages`, `doc-stet`) name no new crate. Why not grow `doc-kitchen` or `doc-books`: `doc-books` must stay a leaf; `doc-kitchen` is DOC's name adapter and depends on `doc-lookup`'s world, which the apps and the verse layer may not reach.

## How a Bible's scheme is found

`resolve` orders the evidence: a **Decided** sniff wins (it is what the Bible's own verses say; if the table says otherwise `declared_disagrees` is set); else the **declared table** entry for (language, resource type); else a **Leaning** sniff (used for counts, not settled, an info finding); else none (counts from `eng`, a warning). The sniff needs the whole Bible: a New Testament alone votes only on a few rules, so the jobs read **every book** of an acquired whole-Bible repository (`doc_jobs::scheme_findings::bible_facts`), not only the books the document asks for. A Writer Bible (one repository per book) has only the books the document asks for, so it falls to the table or a Leaning sniff.

### The declared table `crates/doc-scheme/data/declared.tsv`

Tab separated, `#` starts a comment line: `lang  resource_type  scheme  basis  evidence`. `basis` is `sniffed-evidence` (a whole-Bible sniff of the pinned repository, named in `evidence` with its commit and votes) or `declared` (a person's decision, `evidence` says whose and why). No guesses are entered. A row is parsed by `parse_table` (an error names the line); the tests read the real file. Seven rows today, all `sniffed-evidence`: `en/ulb = ulb`, `es-419/ulb`, `pt-br/ulb`, `sw/ulb`, `tpi/ulb`, `zh/cuv`, `fr/f10` = `eng`. The manifests' `versification: ufw` is not used (it is on every repository and true of none).

## Findings (STET and Passages; DOC's findings do not change)

`doc_jobs::scheme_findings`, called by both handlers once the books are loaded: `scheme_undetermined`, `schemes_differ`, `scheme_dissent` (severities and wording: `docs/L10N.md`). The STET handler writes findings only. The Passages handler also gives each language's scheme to `LangInput.scheme`.

## The flag `scheme_counts` (Passages: `scheme_verse_counts`)

`doc_verse::last_verse(book, chapter, compat, scheme)` replaces `english_verse_count`. **On** (the product default, `fixed`): the Bible's own scheme's last verse (`eng` when none is known). **Off** (`as_built`, `python-parity` builds only): DOC's English table `BOOK_CHAPTER_VERSES`, byte for byte as before; that table and `english_verse_count` exist only under `python-parity`. The table is wrong against every real Bible somewhere (REV 12: 17 against 18 in `ulb`, ACT 19 and 2CO 13 against `ulb`), and the scheme answers per Bible (Acts 19, 2 Corinthians 13 and Revelation 12 each by the Bible's own scheme, not by swapping to `ulb`). STET reads no verse counts (its flag is off in its own set).

Passages' document key carries a hash of the flags that differ from `as_built` (`_c<8hex>`), so adding a flag changes the key of every product-default Passages document once (a cache miss and a new file; the document itself is the same bytes on every real input; the 18 oracle requests and the real pins pass with 0 differences). STET's flag set is unchanged, so its keys are too.

## Guard rails of the interleave scout (4.6), and where each stands

1 `lvo`/`bvo`, `docx_verse.py`: untouched. 2 `Verse`, `VerseLabel`, `label_doc`: untouched. 3 source order, no dedupe: untouched (`BibleFacts` records what the model has). 4 `ChapterModel.title`: untouched. 5 interleaver kitchen-free: now a CI rule (`ci/check_deps.py`). 6 no hard-coded `ulb`: the scheme is per resource, `eng` only as a stand-in when nothing is known. 7 no request field: none added. 8 the pin: `KITCHEN_TAG` in `doc-scheme` is checked against `scripts/fetch-kitchen.sh` by a test. 9 `fixed` is the product mode, `as_built` behind `python-parity`: yes. 10 goldens: `crates/doc-scheme/tests/goldens.rs` (Acts 19, 2 Corinthians 13, Psalms 3/51/52/54/60 titles, Joel 2-3, Malachi 3-4, Numbers 16-17, 1 Kings 4-5, 3 John, Revelation 12), pinned to v0.1.29.

## What the later mapping slice needs

Apply `map`/`pairs` to cells with the two notes; decide what the pair does when a scheme is Leaning (the scout's rule: pair by scheme only when both sniffs are Decided and without dissent, else by label plus the finding); the French 3 John and Revelation 12 numbering has no built-in scheme in kitchen (see the report's kitchen notes).

## Verse numbers printed (slice B', `docs/VERSE-NUMBERS.md`)

The printed number is the found verse's own label (`PassageVerse.found`, `VerseCell.found`), not the asked number, so applying `map`/`pairs` to cells later changes which verse is found and not how a
number is printed. The mapping is not applied: no cell moves, no verse is renumbered.
