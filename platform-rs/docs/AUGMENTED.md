# The augmented repositories and the `bg` language row

What DOC adds to the data API's "Primary" answer, and how the Rust platform gets it (task `doc-rs-augmented-languages`, 2026-12-04; the scout report is
`data/doc-augmented-languages-scout/report.md`). Python is untouched.

## What DOC adds

* Six repositories by hand (`add_data_not_supplied_by_data_api`, `backend/doc/domain/resource_lookup.py`): `bg_bpb`, `en_tn_condensed` (as `tn-condensed`), `id_tbi`, `id_ayt`,
  `id_tq`, `id_tw`, each only when its (language code, resource type) pair is not already in the Primary rows.
* One language, `bg`, by a second query (`fetch_non_primary_source_data`) for the language lists only; `bg` has no Primary content.

The main query (`status = "Primary"`) is **unchanged**: the offered languages are the 1,031 Primary ones plus `bg` (1,032), and no other language may be brought in.

## What the platform does

`crates/doc-lookup/catalog/augmented_repos.json` (written by `ci/refresh_augmented_repos.py`) holds

* `wanted`: DOC's policy, six repository URLs (the only literal list), the one type the API names differently (`en_tn_condensed` is `tn` in the API, DOC says `tn-condensed`:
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
