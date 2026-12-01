# STET and Passages on the Rust platform: the seams (stage 0)

Status: decided at stage 0 of the conversion (design: `data/doc-rs-stet-passages-design/report.md`, section 6). Branch `exp/platform-rs` only.
This note records what was decided, so that stages 1 to 8 build against it, and what enforces it. Nothing here changes DOC's own path: the Python apps
(`backend/stet`, `backend/passages`, their frontend routes) are untouched, and no existing crate API changed (two modules moved crates and are re-exported).

## 1. What was decided

| # | Question | Decision |
|---|---|---|
| D1 | Where is the verse boundary? | `doc-verse`: **one pure crate** that turns the USFM model into verse *lines* and answers lookups. In: `doc_usfm::usfm::UsfmModel` (and a USFM source string through `source::for_compat`). Out: `BookVerses` / `ChapterVerses` / `VerseText` (lines, headings kept apart), `Compat`, the cross-chapter range. No I/O, no clock, no HTML, no kitchen type in its API. |
| D2 | Is a `doc-usfm` crate cut out of `doc-canon`? | **Yes, done.** `usfm.rs` (the onion model) and `kitchen_gaps.rs` (its workarounds) moved to `crates/doc-usfm` (depends on `doc-model`, `serde_json`, onion). `doc-canon` re-exports both under the old paths (`doc_canon::usfm`, `doc_canon::kitchen_gaps`): no caller changed. Reason: `doc-canon` depends on `doc-interleave` and `bttwriter`; the two apps and `doc-verse` need verses and nothing of the interleaver (core experiment §9.1). A Cargo feature would have kept the file in place, but a feature that removes a dependency is invisible to a dependency check; a crate is not. |
| D3 | What may each later crate depend on? | See section 2 (table), enforced by `ci/check_deps.py`. |
| D4 | How are `as_built` and `fixed` switched? | Per app: `DOC_STET_MODE` and `DOC_PASSAGES_MODE` (`as_built` default, captain's Q1), single flags by `DOC_STET_COMPAT` / `DOC_PASSAGES_COMPAT` (comma list, `-name` turns one off). The verse layer's flags are part of each app's compat set: `doc_verse::Compat::from_env(mode, var)`. `doc_contract::Mode` is reused; the DOC shell's own `DOC_SHELL_MODE` does not govern the apps. A flag is **named for the fixed behaviour** it switches on: `as_built()` is all off, `fixed()` all on. |
| D5 | What does a document's cache key need? | In `as_built` the key is Python's (the golden `en_mat_1passages_b3cd5734a8fa` still passes). Any other flag set appends a short hash of `Compat::on()` to the stem: the file name is the key, and two modes must not serve each other's file (design §2.6). Not built yet (stage 2 and 5 own the keys). |
| D6 | Who reads a repository into a USFM string? | Not decided at stage 0, recommended for stage 1: move `stitch.rs` and `usfm_fixes*.rs` into `doc-usfm` as well (they use `bttwriter` + `mise` and `fancy-regex`, nothing of the interleaver), so the app crates can read a Writer repository without `doc-canon`. Until then the corpus test reads repositories through `doc-canon` as a **dev-dependency** only, and the service crates (shell level) may use `doc-canon`. |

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
| `doc-wordtable` (stage 3) | `doc-model`, `doc-look`, the small public helpers of `doc-docx` (design Q2) | shells, apps |
| `doc-passages`, `doc-stet` (stages 2, 5) | `doc-model`, `doc-contract`, `doc-request`, `doc-lookup`, `doc-ports`, `doc-usfm`, `doc-verse`, `doc-wordread`, `doc-wordtable`, `doc-look` | **each other**, any shell crate (`doc-shell`, `doc-app`, `doc-jobd`, `doc-jobs`, `doc-e2e`, the `-svc` crates), `doc-interleave`, `doc-md`, `doc-canon`, `doc-docx` |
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
