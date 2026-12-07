# The augmented repositories and the `bg` language row

What DOC adds to the data API's "Primary" answer, and how the Rust platform gets it (task `doc-rs-augmented-languages`, 2026-12-04; the scout report is
`data/doc-augmented-languages-scout/report.md`). Python is untouched.

## What DOC adds

* Six repositories by hand (`add_data_not_supplied_by_data_api`, `backend/doc/domain/resource_lookup.py`; the Rust platform adds a seventh of its own, `zh_cuv`: see the last sections): `bg_bpb`, `en_tn_condensed` (as `tn-condensed`), `id_tbi`, `id_ayt`,
  `id_tq`, `id_tw`, each only when its (language code, resource type) pair is not already in the Primary rows.
* One language, `bg`, by a second query (`fetch_non_primary_source_data`) for the language lists only; `bg` has no Primary content.

The main query (`status = "Primary"`) is **unchanged**: the offered languages are the 1,031 Primary ones plus `bg` (1,032), and no other language may be brought in.

## What the platform does

`crates/doc-lookup/catalog/augmented_repos.json` (written by `ci/refresh_augmented_repos.py`) holds

* `wanted`: DOC's policy, six repository URLs (the only literal list; a seventh, `zh_cuv`, is marked `rust_only`), the one type the API names differently (`en_tn_condensed` is `tn` in the API, DOC says `tn-condensed`:
  a `resource_type` override on that entry) and which row also feeds the language lists (`language_row`: `bg_bpb`);
* `_query` and `_date`: the exact query and the day of the read; the query asks for those URLs and nothing else (`repo_url: {_in: [...]}`, no status filter);
* `rows`: what the API answered that day (language name, national name, direction, type), in the order of `wanted`.

At runtime (`doc_lookup::augment`, used by `doc-app`): one extra query of that text (cached like the other, 180 s); its rows for the wanted URLs (and **only** those: a row of any other
URL is ignored) replace the copied metadata; the Primary data is served as before. A request waits at most 20 s for it (`AppConfig::augmented_wait`).

**Failure.** If the query fails (unavailable, malformed, errors, timeout), or the API does not answer one of the wanted URLs, the snapshot rows stand in, a finding
(`catalog_served_stale`, "the committed snapshot of 2026-12-04 stands in") is logged and, in `fixed` mode, returned; the failure is remembered for 60 s so a broken small query costs no waiting. **The language list
is never emptied by it** (DOC returns `[]` for the whole list when the `bg` query comes back empty; the platform does not).

## Deliberate differences from DOC (both modes)

1. **The small query's failure does not blank the main list** (above). `as_built` still gives `[]` when the *Primary* answer is empty or invalid, as DOC does.
2. **Indonesian's national name is the API's "Bahasa Indonesia"**, not DOC's literal "Bahasa Indonesian" (the other three Indonesian repositories' rows and the Primary rows
   already say "Bahasa Indonesia"). Where it shows: the title page of a document whose first resource is `id_ayt` (`own_name`), and DOC's `as_built` language list after a
   book-list request (DOC's cached list then holds a second Indonesian entry, "Bahasa Indonesian": 1,033 entries; the platform has the one entry, 1,032).
   The cache key of a document is DOC's request hash (no mode suffix exists for DOC's own documents, `key_golden.rs` holds it equal to DOC's `request_key.py`), so a
   document of that kind generated before this change keeps its old title until it expires; nothing else changes.

Nothing else differs: same six entries in the same order, the same (language, type) rule, `AsBuilt` still reproduces DOC's cached-list pollution, `Fixed` still does not.

## The refresh and the checks

* `python ci/refresh_augmented_repos.py --live --date YYYY-MM-DD` (a person, with `USER_AGENT_STR` and `X_REQUESTED_WITH_VALUE` in the environment; one read-only request) rewrites the file.
  `--pages FILE --date ...` does the same from a saved answer (what the tests use); `--check` with `--pages` verifies a file against an answer.
* CI's static job runs `python ci/refresh_augmented_repos.py --check` (offline): the query is the one the wanted list gives, `wanted` is the script's `WANTED`, every wanted URL has
  a row, and **the list equals Python's** (`add_data_not_supplied_by_data_api` and the `bg` query read with `ast`): same URLs in the same order, same language code, English name,
  direction and type for each; the national name too, except the named difference. A change to Python's list fails it. `python/tests/test_augmented_repos.py` tests it on a saved
  answer (`crates/doc-lookup/tests/fixtures/augmented/`), including that each kind of change to Python's source is reported. **CI never calls the live API.**
* `doc_lookup::augment` tests: the committed query is what the code sends; the rows are what DOC adds today; the wanted rows are all that comes out of any answer.
* `crates/doc-app/tests/languages.rs` against DOC's own functions (`ci/languages_oracle.py` runs DOC's `lang_codes_and_names`, `add_data_not_supplied_by_data_api` and `unique_tuples`,
  cut out of the source with `ast`, on a read of the live data API): the list is DOC's, entry for entry, in both modes; the small query failing, garbage, empty or answering more than it
  was asked changes nothing; no language outside the Primary ones and `bg` appears.

## `zh_cuv`: a Rust-only addition (task `doc-rs-zh-cuv-impl`, 2026-12-07)

**What.** The Rust platform offers one repository more than DOC does: `https://content.bibletranslationtools.org/WA-Catalog/zh_cuv`, the Chinese Union Version (resource type `cuv`, 66 USFM books,
language `zh`, "中文 - Zhōngwén", left to right). It is the seventh entry of `wanted` (after DOC's six, marked `"rust_only": true`) and the seventh row of the snapshot (read from the data API on
2026-12-07; the other six rows were unchanged on that day). It is handled exactly like the others: the query asks for it by URL, the API's row wins, the committed row stands in when the
query fails, and a (language, type) pair the Primary catalog already has is not added a second time (so a day the catalog promotes `zh_cuv` to Primary changes nothing). `zh` is a Primary
language already (Primary has `zh_tn`, `zh_tq`, `zh_tw`), so the row adds a repository and no language: the language list is unchanged (1,032 entries).

**Why.** In the data API `zh_cuv` has the status `Active`, not `Primary`, and both stacks read only Primary rows. For `zh` that left notes, questions and word lists and no Bible text, so a Passages
document with Chinese had an empty Chinese column (scout report `data/doc-rs-passages-empty-lang/report.md`). The captain decided to add it, the way `bg_bpb` and the `id_*` repositories
were added, for visibility.

**Deliberate, and may be pulled back.** This is a decision about visibility, not a statement about the catalog's own status: the licence or review state that made `zh_cuv` non-Primary
is **not confirmed**, and the captain accepted that. To pull it back: delete the `zh_cuv` line of `RUST_ONLY` in `ci/refresh_augmented_repos.py`, run `python ci/refresh_augmented_repos.py --live --date YYYY-MM-DD`
(or `--pages`), commit the file and the test fixture; `zh` then has no Bible text again and a document says so (the notice and the line of the next section).

**Rust only, and how the check allows it.** Python is untouched: its `add_data_not_supplied_by_data_api` still has six entries, so a Python document for `zh` still has no Chinese text. `ci/refresh_augmented_repos.py --check`
used to hold the whole list equal to Python's; now `WANTED` is `PYTHON_WANTED` (Python's six, compared as before) followed by `RUST_ONLY` (a named, commented tuple, here `zh_cuv` with its expected
type and language). The check verifies the Rust-only rows separately: they are the last rows, each has the type, language code, English name and direction `RUST_ONLY` names, each is marked
`rust_only` in `wanted`, and **none is in Python's list** (the day Python adds one, the check fails and says to move it into the compared list). `python/tests/test_augmented_repos.py` tests each of these.
`AsBuilt` and `Fixed` both offer it: the augmentation is not a mode difference.

**What was checked of the content** is in the task's report (`data/doc-rs-zh-cuv-impl/report.md`): the raw file host is behind a challenge from the build host, so the verse tables were checked against what could be read, and CI's
verse-model job reads the real corpus.

**For the pull request description:**

> `zh_cuv` (WA-Catalog, resource type `cuv`, 66 USFM books) is added to the Rust platform's augmented repositories as a deliberate, Rust-only visibility addition, the same kind as `bg_bpb` and the `id_*` repositories.
> In the data API it has the status `Active`, not `Primary`, so neither stack saw it and a Passages document with Chinese had an empty Chinese column. Python is not changed (its list stays six entries);
> `ci/refresh_augmented_repos.py --check` verifies the Rust-only entry separately (`RUST_ONLY`) and fails if Python ever lists it too. Licensing of the Chinese Union Version in this catalog is not confirmed; the
> captain accepted that. Pulling it back is one line (`RUST_ONLY`) and a refresh of the snapshot.

## A language, or a passage, with no Bible text (same task)

Whatever the catalog offers, some languages have no Bible text (`pmy`), and some have it for some books only. A document now says so in three places, all in the words of the column's label language (English unless
an approved translation exists; the machine drafts of the drafted languages are read only under the approval switch `draft` and are unreviewed):

1. **The notice above the table** (Passages, STET, DOC) for a language with no text at all: "No Bible text is available for {language} in the source catalog, so its verse cells are empty." (message `common_stet_no_verse_text`, reworded; the draft translations were redone and are unreviewed).
2. **The line under the reference of one passage with no text** (Passages: an available passage whose cell has no text; STET: a source or target cell with no text; message `common_no_passage_text`, "No text is available for this passage."): 9 pt, grey, italic, upright and right to left in an Arabic, Persian or Urdu label set. A cell with text and a passage that is not available (its reference is already light grey italic) have none.
3. **The findings file** is as before (`no_usfm_resource`, `book_not_available`, `verse_not_found`, `no_verse_text_notice`).

A document with text in every cell is byte for byte what it was (the oracle compares, left to right and right to left, are unchanged); a document with an empty cell differs from Python's, which says nothing.
