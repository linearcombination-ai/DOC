# STET and Passages on the Rust platform: the seams (stage 0)

Status: decided at stage 0 of the conversion (design: `data/doc-rs-stet-passages-design/report.md`, section 6). Branch `exp/platform-rs` only.
This note records what was decided, so that stages 1 to 8 build against it, and what enforces it. Nothing here changes DOC's own path: the Python apps
(`backend/stet`, `backend/passages`, their frontend routes) are untouched, and no existing crate API changed (two modules moved crates and are re-exported).

## 1. What was decided

| # | Question | Decision |
|---|---|---|
| D1 | Where is the verse boundary? | `doc-verse`: **one pure crate** that turns the USFM model into verse *lines* and answers lookups. In: `doc_usfm::usfm::UsfmModel` (and a USFM source string through `source::for_compat`). Out: `BookVerses` / `ChapterVerses` / `VerseText` (lines, headings kept apart), `Compat`, and (step 3 of stage 0) the cross-chapter range over the generated English verse counts. No I/O, no clock, no HTML, no kitchen type in its API. |
| D2 | Is a `doc-usfm` crate cut out of `doc-canon`? | **Yes, done.** `usfm.rs` (the onion model) and `kitchen_gaps.rs` (its workarounds) moved to `crates/doc-usfm` (depends on `doc-model`, `serde_json`, onion). `doc-canon` re-exports both under the old paths (`doc_canon::usfm`, `doc_canon::kitchen_gaps`): no caller changed. Reason: `doc-canon` depends on `doc-interleave` and `bttwriter`; the two apps and `doc-verse` need verses and nothing of the interleaver (core experiment §9.1). A Cargo feature would have kept the file in place, but a feature that removes a dependency is invisible to a dependency check; a crate is not. |
| D3 | What may each later crate depend on? | See section 2 (table), enforced by `ci/check_deps.py`. |
| D4 | How are `as_built` and `fixed` switched? | Per app: `DOC_STET_MODE` and `DOC_PASSAGES_MODE` (**the product default is the corrected set** since the captain's call on the text flags, round 101: Passages unset is `fixed` (all five text flags on); STET unset is the product set (the six text flags, `bridge_aware_lookup`, `bullet_styles` and, since the captain's call of 2026-12-10, the four reading flags on: every flag); `as_built` is Python exactly; since the captain's call of 2026-12-08 it is compiled only into the CI comparison image (Cargo feature `python-parity`) and a product image refuses it; the earlier `as_built` default of Q1 is superseded), single flags by `DOC_STET_COMPAT` / `DOC_PASSAGES_COMPAT` (comma list, `-name` turns one off). The verse layer's flags are part of each app's compat set: `doc_verse::Compat::from_env(mode, var)`. `doc_contract::Mode` is reused; the DOC shell's own `DOC_SHELL_MODE` does not govern the apps. A flag is **named for the fixed behaviour** it switches on: `as_built()` is all off, `fixed()` all on. |
| D5 | What does a document's cache key need? | In `as_built` the key is Python's (the golden `en_mat_1passages_b3cd5734a8fa` still passes). Any other flag set appends a short hash of `Compat::on()` to the stem: the file name is the key, and two modes must not serve each other's file (design §2.6). Not built yet (stage 2 and 5 own the keys). |
| D6 | Who reads a repository into a USFM string? | Not decided at stage 0, recommended for stage 1: move `stitch.rs` and `usfm_fixes*.rs` into `doc-usfm` as well (they use `bttwriter` + `mise` and `fancy-regex`, nothing of the interleaver), so the app crates can read a Writer repository without `doc-canon`. Until then the corpus test reads repositories through `doc-canon` as a **dev-dependency** only, and the service crates (shell level) may use `doc-canon`. **Later (captain's decision): `usfm_fixes` is no longer in the product path; it is a test-only oracle behind the feature `python-parity-oracle`, and DOC reports the defects of a source as findings instead (`docs/L10N.md`, "Findings of the source text").** |

### What moved, exactly

* `crates/doc-canon/src/usfm.rs` to `crates/doc-usfm/src/usfm.rs` and `kitchen_gaps.rs` likewise (`git mv`: history follows).
* `doc-canon/src/lib.rs`: `pub use doc_usfm::kitchen_gaps;` and `pub use doc_usfm::usfm;` replace the two `pub mod` lines.
* One addition to the moved code: `VerseModel.segments` (the verse text cut where a paragraph marker or `\qs` starts inside the verse, from the token stream), and `\b` is not a line start. No existing field or function changed.

## 2. Dependency rules (what `ci/check_deps.py` fails on)

The script reads every `crates/*/Cargo.toml` (normal and build dependencies; dev-dependencies are test support), takes the transitive closure over workspace crates, and checks
the rules below. A crate that does not exist yet is not an error: its rules apply the day it is added. `--self-test` builds synthetic graphs and proves every rule fires.

| Crate | May depend on (direct) | Must not depend on, even transitively |
|---|---|---|
| `doc-usfm`, `doc-verse`, `doc-wordread` (lower) | `doc-model`, `doc-contract`, `doc-usfm`, `doc-verse` (as listed below), external crates | any shell crate, any app crate, `doc-interleave`, `doc-md`, `doc-docx` |
| `doc-verse` | `doc-contract` (`Mode`), `doc-usfm`, `thiserror`; **dev:** `doc-canon`, `doc-lookup`, `flate2`, `serde_json` | as the lower crates |
| `doc-wordtable` (stage 3) | `doc-docx` (container and escaping only), `doc-look`; see docs/WORDTABLE-HELPERS.md | everything else: shells, apps, interleaver, `doc-canon`, `doc-app` |
| `doc-passages`, `doc-stet` (stages 2, 5) | `doc-model`, `doc-contract`, `doc-request`, `doc-lookup`, `doc-ports`, `doc-usfm`, `doc-verse`, `doc-wordread`, `doc-look` (not `doc-wordtable`: it reaches `doc-docx`; the shell crates call the writer, WORDTABLE-HELPERS.md section 3) | **each other**, any shell crate (`doc-shell`, `doc-app`, `doc-jobd`, `doc-jobs`, `doc-e2e`, the `-svc` crates), `doc-interleave`, `doc-md`, `doc-canon`, `doc-docx` |
| `doc-passages-svc`, `doc-stet-svc` | the app crate, the lower crates, `doc-ports`, `doc-jobs`, `doc-canon` (D6) | **each other** |
| `doc-jobd` | both `-svc` crates (the only crate that names both) | n/a |
| DOC's own path (`doc-app`, `doc-shell`, `doc-interleave`, `doc-md`, `doc-request`, `doc-lookup`, `doc-ports`, `doc-model`, `doc-contract`, `doc-canon`, `doc-docx`, `doc-look`) | unchanged | **any new crate** (`doc-verse`, `doc-wordread`, `doc-wordtable`, `doc-passages`, `doc-stet`, `-svc`) |

Empty crates for `doc-passages` and `doc-stet` were **not** created: the check works on whatever exists, and an empty crate would only add a manifest to maintain.

Why `doc-lookup` is allowed to the apps but `doc-canon` is not: `doc-lookup` is the pure catalog / locator / book-list core (it already depends only on `doc-contract` and `doc-model`); `doc-canon` carries the interleaver. `doc-contract` is allowed because it defines `Mode`, the one switch the whole platform shares.

## 3. The verse model (`doc-verse`)

Python's apps see a verse as the sidecar's HTML, re-cleaned and re-parsed (`clean_chapter_html`, `split_into_verses`, then `html4docx`). `doc-verse` holds the same thing as **lines**:

* `VerseText { label, first, last, glued, lines: Vec<Line>, headings: Vec<String> }`; `Line { kind: Prose | Poetry | List, marker, level, text }`. Headings stay apart (captain: headings and verses are separate objects); `Compat::headings_apart` off glues them back as the as-built path does (D34).
* `VerseText::paragraphs(compat)` and `flat(compat)`: what Passages' planner counts and what STET runs together (nothing between paragraphs as built, a space in fixed).
* `ChapterVerses::lookup(verse_ref, compat)`: DOC's `lookup_verse_text` (exact label; a later duplicate wins, as Python's dict does); `bridge_aware_lookup` lets `3` find `3-4`.
* `source::for_compat(source, compat)`: two source-level reproductions of what the sidecar path does to text (the spaces around `\w` words; the break at a note), applied before `parse_book`; off when `tight_word_markup` / `tight_notes` are on. They are source transforms because onion's mask is the one place the text is read, and it does not know the sidecar's habits.
* `oracle::verse_paragraphs`: the Python side's reading of a verse's HTML, **for tests only**.

Flags of the verse layer (register ids in `data/doc-stet-passages-requirements/report.md` §7 and the core experiment §8):

| Flag (fixed behaviour) | As built (flag off) | Register |
|---|---|---|
| `bridge_aware_lookup` | a verse number inside a bridge finds nothing, the verse prints empty | S3, P4 |
| `middle_chapters` | a cross-chapter range skips the chapters between its two ends | P5 |
| `headings_apart` | the section headings after a verse are inside the verse | D34 |
| `spaced_flat_text` | STET runs paragraph texts together with nothing between them | (skipped content test) |
| `tight_word_markup` | `\w` words are set in spaces: `nôtre :`, `qu 'il` | measured (stage 0) |
| `tight_notes` | a note cuts the verse text and leaves a space: `Pai .` | measured (stage 0) |

`doc-verse` itself lands in the next commit; this note is written first so that the check and the crate cut exist before anything depends on them.

## 3a. Generated constants (stage 0, step 3)

`ci/gen_stet_tables.py` writes two files from DOC's Python source, read with `ast` (literals only, nothing of DOC imported), and `--check` (CI job `Static checks`) fails when either is not what the Python source says:

| Python | Generated Rust | Used by |
|---|---|---|
| `backend/doc/domain/bible_books.py` `BOOK_CHAPTER_VERSES` (66 books, English verse count of every chapter; strings in Python, numbers here) | `crates/doc-verse/src/book_chapter_verses_gen.rs`, `BOOK_CHAPTER_VERSES: [(&str, &[u16]); 66]` | `doc_verse::last_verse(book, chapter, compat, scheme)` and `cross_chapter_keys` (Passages' cross-chapter range): with the flag `scheme_counts` (product default) the last verse is the Bible's own scheme's (kitchen's `canon`, through `doc-scheme`; `eng` when none is known), without it (`as_built`, `python-parity` builds only) this table; `english_verse_count` and the generated file exist only under `python-parity` |
| `backend/doc/domain/constants.py` `PREFERRED_RESOURCES` (`fr` to `f10`, `id` to `tbi`) | `crates/doc-lookup/src/preferred_resources_gen.rs`, `doc_lookup::preferred_resource(lang)` | resource-type choice of both apps (stage 2, 5) |

The check was shown to fail on a stale file (one verse count changed by hand: exit 1) and to pass on the generated one. The generator refuses a chapter list that is not `1..n` in order.

Finding: the *older* tables (`doc-lookup/src/tables_gen.rs`, `doc-model/src/tables.rs`: `GATEWAY_LANGUAGES`, `BOOK_NAMES`, `RESOURCE_TYPE_CODES_AND_NAMES`, ...) say "GENERATED by oracle/gen_tables.py" but that script is not in the repository, so they have **no drift check**. Not changed here (DOC's own path); a `--check` for them is a small follow-up of the same kind.

## 4. The measurement: does onion's model reproduce what the Python apps see?

This was the design's one unproven risk (design §2.2, R1). Method: `crates/doc-verse/tests/corpus.rs`, run by the CI job `verse-corpus` (marker `[verse]`).

* **Oracle**: the verse maps DOC's own Python left on the typed books of the core experiment (`data/doc-rust-core-stet-passages`): 194 typed books of 34 pinned repositories (7 languages: en, es-419, fr, pt-br, sw, tpi, abu, and ur for one book), **2,221 distinct chapters, 63,294 verses** (the experiment counted 4,160 chapter maps because each of its 7 language pairs loads two books). Copied by `ci/gen_verse_oracle.py` to `fixtures/stet-passages/verse_oracle.json.gz` (2.8 MB, deterministic) with `pins.json`. Nothing in it is computed: it is what `clean_chapter_html` + `split_into_verses` returned, defects included.
* **Subject**: the USFM of the same 34 repositories at the same commits (`ci/fetch_pins.sh`), read like the job reads it (a single `.usfm` file, or a Writer repository stitched by kitchen's `bttwriter`; chapter labels removed; the known repairs), then `doc_usfm::usfm::parse_book`, then `doc_verse::BookVerses::from_usfm`, in `Compat::as_built()`.
* **Compared**: not HTML but what the two apps consume, the **paragraphs** of each verse. The Python side is `oracle::verse_paragraphs(html)` (the `html4docx` model the core experiment measured: `div`/`p` start a paragraph, `br` is a line break, whitespace collapses, empty paragraphs vanish; each paragraph stripped, which is what STET does). The model side is `VerseText::paragraphs`. STET's flat text is those paragraphs run together, so flat-text equality is reported too (it is equal whenever the lists are).
* **Join policies** tried as measurements: `every_line` (each source paragraph piece is a paragraph) and `merge_prose` (consecutive prose pieces run together). `every_line` is the as-built join (`model::AS_BUILT_JOIN`).

### Result (as built, 2026-12-01)

| | |
|---|---|
| typed books found in the pinned repositories | **194 / 194** |
| chapters of the oracle present in the model | **2,221 / 2,221** |
| verses compared (label present on both sides) | 63,293 of 63,294 |
| paragraph lists exactly equal (`every_line`) | **63,291 / 63,293 = 99.997 %** |
| STET flat text exactly equal | 63,291 / 63,293 |
| `merge_prose` for comparison | 63,180 (99.821 %): 111 verses split differently, so prose pieces are separate paragraphs |
| chapters whose verse-label list differs | 19 of 2,221 (all in `abu`, section 5) |

How the first run (87.5 %) became 99.997 % is the finding that matters for the design: the verse text is **not** onion's plain text, it is onion's text plus four habits of the sidecar path, each now a named piece of the model:

1. **Lines come from the paragraph markers, cut in the token stream** (`VerseModel.segments`), not from onion's USJ runs. USJ drops the whitespace between adjacent character-styled words, so joining its runs glued words (`Christpar`, 7,841 verses); the mask's text keeps the spaces. Poetry lines (`\q`, `\q2`) and `\qs` (Selah, which the sidecar puts in a `div` of its own) are line starts; `\b` is not (the sidecar writes `<br/><br/>` and the text stays in its paragraph).
2. **`\qa` is not part of the verse** (Psalm 119 `ALEPH`, `BETH`: kitchen's mask keeps it, the sidecar keeps it out; KITCHEN-GAP G2 again). 21 verses.
3. **`\w` words are set in spaces by the sidecar** (`<span class="word-entry"> word </span>`); `_normalize_verse_interior` removes the space before `, ; .`, around hyphens and after an apostrophe, but not before `:` or `!`: French `nôtre :`, `qu 'il`. Reproduced by a source pre-pass (`source::spaced_words`) because onion's mask is where the text is read. Flag `tight_word_markup`. 3,455 verses at that step (the language mix was not tallied; French is the language whose source has Strong's-numbered `\w` words).
4. **A note cuts the verse text**: DOC's cleaning splits the verse at every footnote caller, normalises each piece alone and joins them with a line break, so `Pai\f ...\f*.` reads `Pai .`. Reproduced by `source::note_gaps` and a per-piece normalisation in `build`. Flag `tight_notes`. 10 verses (all pt-br). `\b` (1 verse, `en` Rev 7:15) is the same kind of habit.

### Residual differences (every one; none hidden)

| # | What | Where | Count | Cause (evidence) | Flag that would model it |
|---|---|---|---|---|---|
| F1 | Python's chapter has **no verses**; the model has them | `abu` Writer repositories: 1jn 5, 1th 1, 1ti 6, 2co 7, 2jn 1, 3jn 1, luk 7, 11, 12, mrk 7, 16, rom 7 | 12 chapters (327 verses in the model) | The oracle's map is empty for the chapter. In `abu_1jn_text_reg/05/01.txt` the chunk file begins with its own `\c 5 \v 1 ...` on one line; Python's stitch (`combine_usfm_files`) or the sidecar loses such a chapter; kitchen's `bttwriter::stitch` keeps it. Not isolated beyond that (the Python stitch was not run). | none: this is a Python loss, the model is the fixed behaviour. A flag `lose_chunk_chapters` would have to reproduce a defect in a different layer. |
| F2 | A `\v` with no readable number | `abu` 1co 7 (`\v.` in `07/10.txt`), act 24, 25, 26 | 4 chapters; 1 oracle verse (`1co 7:11`) has no verse of that label in the model | The sidecar numbers the verse (11); onion reports an empty designator, the model labels it `""`. | `numbered_by_position` (as built: the sidecar's counting) |
| F3 | Verse order differs | `abu` 2ti 4, phm 1, tit 3 | 3 chapters (same set of labels) | The oracle's dict order is the stitched file order (`19..22` first in 2ti 4); the model's is the stitch of `bttwriter`. Cause in the chunk ordering not isolated. | `python_chunk_order` |
| F4 | Oracle verse is empty, the model has text | `abu` jhn 12:17 and 12:25 | 2 verses | The sidecar's HTML for the verse is empty (`<span class="verse">\n\n</span>`); the USFM has text. Same class as F1/F2 (malformed Writer markup). | none |

Every difference is in the `abu` Writer repositories (a heart-language Bible stitched from chunk files: 19 chapters, 3 verses compared unequal or unmatched, 327 verses of F1 chapters not compared at all); **every verse of the other languages, including Psalms in `en` (poetry, Selah, acrostic headings) and the New Testament in `fr` (Strong's-numbered `\w` words), is equal.** The residue is the Python stitch and the sidecar misreading malformed Writer chunks, not the verse model. The test keeps it as a ratchet (`>= 63,291` exact, `<= 19` label-list differences, `<= 1` verse without counterpart): a change that makes it worse fails CI.

### What this does not prove

* **Equality of paragraphs, not of bytes.** The strictest level the corpus supports without a docx writer. The spaces at a paragraph's edges are stripped on both sides, so they are **not compared**: the Python converter keeps one at some edges, which only the planner's length estimate sees (the core experiment found 13 of 183 cells one character off for that reason). The model carries no edge space; a flag `paragraph_edge_spaces` would add it if stage 2's planner needs it, and the test would then compare unstripped lists.
* **`\x` cross references**: the corpus has too few to tell whether the sidecar cuts at them as it does at `\f`; `note_gaps` treats `\x` like `\f`, and the result is equal wherever the corpus has one.
* **Two languages absent from the oracle's verse maps**: nothing outside the 8 language codes above, and only the books those pairs loaded (the whole NT, Genesis, Psalms for `en`).
* **The `fixed` mode** is not compared with anything (it differs by design); its flags are unit-tested for presets and overrides only.

## 5. The frontend fence (level L1) and the preparation for the packages (L2)

Scope of stage 0: a fence that holds today, and the facts stage 4 (Passages) and stage 7 (STET) need. **No new frontend package was created, no Svelte or other UI file was changed** (`git diff` of `frontend/` for this task is empty); the fence is a script, not an ESLint rule, because the frontend lint is not run by this CI and a rule in DOC's `.eslintrc.cjs` would also bind DOC's own build.

### 5.1 What is enforced: `ci/check_frontend_fence.py` (job `Static checks`)

For `frontend/src/lib/{stet,passages}` and `frontend/src/routes/{stet,passages}` every static import, re-export and dynamic `import()` is resolved and classified:

| Target | Rule |
|---|---|
| inside the file's own app | allowed |
| the other app | **violation** (cross-app) |
| `lib/stores/**` (DOC's `BooksStore`, `LanguagesStore`, `ResourceTypesStore`, `SettingsStore`, `TaskStore`, ...) | **violation** (DOC store) |
| another file under `lib/` or `src/` | allowed only on the presentational allowlist: `BackButton`, `BookIcon`, `CheckIcon`, `CloseIcon`, `EditIcon`, `ErrorAlertIcon`, `GlobeIcon`, `LeftArrowIcon`, `Modal`, `NextButton`, `ProgressIndicator`, `RightArrowIcon`, `WizardBasketModal` (all `.svelte`), `app.pcss`. Each was checked to hold no store import, no `$env` and no `fetch` |
| a package | only `$app/*`, `$env/*`, `svelte`, `svelte/*`, `logrocket`, `zod` |

Commented-out imports are ignored (two such lines in `lib/stet/utils.ts` name DOC stores; the code does not import them). `--self-test` proves the rules fire (12 classification cases, the import scanner's forms, a new violation, a stale baseline entry); `--report` lists what each app uses, for the stages below.

**Today's baseline: 9 imports outside the fence**, recorded in the script; the check fails on any new one and on any baseline entry that no longer occurs, so the list only shrinks:

| Importing file | Imports | Goes away at |
|---|---|---|
| `routes/stet/source_languages/+page.svelte`, `routes/stet/target_languages/[lang0_code]/+page.svelte` | `lib/LanguageSearch.svelte` (DOC's language picker) | stage 7 |
| `routes/passages/language/+page.svelte` | `lib/Languages.svelte` | stage 4 |
| `lib/passages/PassagesBasket.svelte`, `routes/passages/settings/GenerateDocument.svelte` | `lib/bible-books` (DOC's book list) | stage 4 (generated from the contract) |
| `routes/passages/passages/+page.svelte` | `lib/utils` | stage 4 |
| `routes/passages/settings/GenerateDocument.svelte` | `lib/camel-to-snake-case-util` | stage 4 |
| `routes/passages/language/DesktopLanguageDisplay.svelte`, `MobileLanguageDisplay.svelte` | **`lib/stet/utils`** | stage 4 |

**Finding: Passages imports STET.** The design's census (§3.1) found no cross-app import; the fence's resolution of relative and `$lib` paths finds two (`DesktopLanguageDisplay.svelte`, `MobileLanguageDisplay.svelte` import from `$lib/stet/utils`). They are the one coupling between the apps, and stage 4 must move whatever they use into the Passages package (or the kit). Nothing imports DOC's stores any more.

**Finding: neither app uses browser storage.** `grep` for `localStorage`, `sessionStorage` and `cookie` over `frontend/src` finds nothing, in the two apps or in DOC's own stores: the stores are in-memory Svelte stores. The design's concern (shared `localStorage` keys on one origin) does not arise today; the rule for the packages is to keep it that way, or to prefix every key with the app name.

### 5.2 What stage 4 and stage 7 need (L2, not built)

* **Packages**: `frontend-passages/` (stage 4) and `frontend-stet/` (stage 7), each a SvelteKit package with `adapter-static`, base path `/passages` and `/stet`, its own `package.json`, Playwright tests and generated API client; plus `frontend-kit/` of the presentational files above, consumed as a workspace package. DOC's own `frontend/` stays the unmodified image (P7-PLAN §2). The two apps keep the **current look**: the Tailwind/daisyUI config, `app.pcss` and the component markup are copied, not redesigned (captain's Q3: no framework change, match the DOC UI).
* **Kit candidates** (files both apps import today, `--report`): `BackButton`, `CheckIcon`, `CloseIcon`, `EditIcon`, `ErrorAlertIcon`, `GlobeIcon`, `LeftArrowIcon`, `NextButton`, `ProgressIndicator`, `RightArrowIcon`, `WizardBasketModal`, `app.pcss`; Passages alone adds `BookIcon`; STET alone `Modal`. The language picker (`LanguageSearch`, `Languages`) is not a kit candidate until its store use is checked.
* **Environment**: each app reads `PUBLIC_*` variables from SvelteKit's `$env/static/public` (14 files in Passages, 10 in STET) and `$env/dynamic/public`. STET uses `PUBLIC_BACKEND_API_URL`, `PUBLIC_FILE_SERVER_URL`, `PUBLIC_STET_SOURCE_LANG_CODES_NAMES_URL`, `PUBLIC_STET_TARGET_LANG_CODES_NAMES_URL`, `PUBLIC_MAX_LANGUAGES`, `PUBLIC_LANGUAGE_BOOK_ORDER`, `PUBLIC_CHUNK_SIZE_CHAPTER`, `PUBLIC_PRODUCTION_DOMAIN`, `PUBLIC_TAILWIND_SM_MIN_WIDTH`; Passages uses `PUBLIC_BACKEND_API_URL`, `PUBLIC_FILE_SERVER_URL`, `PUBLIC_BOOK_CODES_FROM_USFM_ONLY_URL`, `PUBLIC_CHAPTERS_IN_BOOKS_URL`, `PUBLIC_NT_SURVEY_RG_PASSAGES_URL`, `PUBLIC_OT_SURVEY_RG*`, `PUBLIC_STET_PASSAGES_URL`, `PUBLIC_MAX_LANGUAGES`, `PUBLIC_PRODUCTION_DOMAIN`, `PUBLIC_TAILWIND_SM_MIN_WIDTH`. Each package keeps the same names it uses (R6 of the design), with one `PUBLIC_<APP>_API_URL` base in place of per-route URL variables where the generated client knows the paths.
* **Fetch call sites to replace by the generated client**: STET 4 (`routes/stet/settings/GenerateDocument.svelte:28,58`, `routes/stet/source_languages/+page.svelte:39`, `routes/stet/target_languages/[lang0_code]/+page.svelte:35`); Passages 10 (`routes/passages/passages/{+page.svelte:30, AddNTComponent.svelte, AddOTComponent.svelte (4), AddSTETComponent.svelte, BibleReferenceSelector.svelte}`, `routes/passages/settings/GenerateDocument.svelte` (2)). `python ci/check_frontend_fence.py --report` prints them with line numbers.

### 5.3 Generated API clients: the plan (nothing generated yet, because the service crates do not exist)

1. Each service crate (`doc-passages-svc`, `doc-stet-svc`, stages 4 and 7) builds its OpenAPI document from its own `OpenApiRouter` and serves it at `/<app>/openapi.json`; the checked-in copy `contract/<app>.openapi.json` is asserted equal to the served one by a contract test (the pattern `platform-rs/contract/` already has for DOC's document).
2. Types are generated with `openapi-typescript` (the tool that makes `contract/api.d.ts`, 7.13.0 as pinned in `docs/COMPARISON.md`) into `frontend-<app>/src/lib/api/schema.d.ts`; a thin typed wrapper (`api.ts`, about 60 lines, `fetch` + the generated paths) replaces the hand-written `fetch` calls. CI regenerates and fails if the checked-in file differs (the `gen_entities.py --check` pattern).
3. The three shared DOC routes Passages reads (`language_codes_and_names`, `book_codes_for_lang_from_usfm_only`, `chapters_in_books`) stay DOC's: the Passages client imports DOC's **generated types** (`contract/api.d.ts`), never DOC's UI code (design §3.2).
4. The contract mismatches the DOC drop-in test found (`contract/frontend-mismatch.ts`: the UI sends a field the contract lacks) are the kind of drift the generated client removes; each app gets the equivalent drop-in test (`tsc --strict` over the app's real call shapes) before its package replaces the route.
