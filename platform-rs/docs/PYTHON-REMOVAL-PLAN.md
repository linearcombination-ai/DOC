# Removing the Python apps (Passages, STET): plan only, nothing here has been done

Status after stage 8: the Rust stack serves Passages and STET by default (gateway `/passages`, `/stet`, kinds `passages.docx` and `stet.docx` on the `worker-apps` lane). DOC's Python app files and DOC's frontend files are untouched. This list says what a removal would touch. Do it only after the captain's Word check and a decision on fallback (see the last section).

## What would move or go (Python side, `backend/`)

| Path | What it is | Depends on it |
|---|---|---|
| `backend/passages/` (domain, entrypoints, reviewers_guide, utils, data) | Python Passages app | `backend/doc/entrypoints/app.py:10,73` mounts its router; `backend/doc/utils/url_utils.py:12` imports `passages.domain.survey_files.EN_RG_DIR`; 15 modules of passages and stet import `doc.*` |
| `backend/stet/` (domain, entrypoints, utils, `stet_cli_client.py`, data) | Python STET app | `backend/doc/entrypoints/app.py:11,72` mounts its router |
| `backend/passages/data`, `backend/stet/data` | **Data the Rust stack still reads**: `containers/core.Dockerfile` lines 58 and 59 copy them to `/app/data/{stet,passages}`; `core.Dockerfile.dockerignore` lines 7 and 8; `ci/wordread_oracle.py` defaults | Move these to `platform-rs/data/` first (a `git mv` with the Dockerfile edits in one commit); the Rust generators `ci/gen_stet_tables.py`, `ci/gen_header_metrics.py` read them too |
| `backend/stet/domain/strings.py` | source of the Rust `strings_gen.rs` (13 languages) | `ci/gen_stet_tables.py` (CI check that the generated file is current) |

## Imports and wiring to cut

* `backend/doc/entrypoints/app.py` lines 10, 11, 72, 73: remove the two `include_router` calls and imports. DOC's production API then no longer serves `/passages` or `/stet`; the gateway must already route them (it does).
* `backend/doc/utils/url_utils.py:12`: `EN_RG_DIR` moves into DOC or is read from the data directory.
* Root `Dockerfile` lines 95 to 102 (copies `stet_*.docx` and the verse list) and 133, 134 (`mypy --strict` on both packages); `Makefile` lines 198 to 245 (mypy, radon, vulture on both); `pyproject.toml` markers `stet` and `passages` (lines 88, 89).
* `.github/workflows/docker-publish.yml`: no direct reference found; check the image build still copies what DOC needs.

## Tests that go with them

* `tests/e2e/passages/`, `tests/e2e/stet/`: the Rust stack runs these **unmodified** as its acceptance suite (`docker-compose.e2e.yml` lines 43 to 45, `ci/baseline-e2e.yml`, `ci/docker-compose.doc-baseline.yml`). Do not delete; they are what proves the Rust stack. They need the Python app only for the L-C comparisons, not for the acceptance run.
* `tests/unit/`: `test_passages_document_request_key.py`, `test_passages_docx_keep_together.py`, `test_stet_request_key.py`, `test_stet_routes.py`, `test_survey_parse_cache.py`, `test_removed_request_options.py`, `test_resource_lookup_api.py` (the last three touch both).
* `tests/shared/utils.py` is used by the e2e tests: stays.

## CI that depends on the Python apps (the oracles)

All of these run DOC's Python stack as the reference and would lose it:
`ci/stet_lc.py`, `ci/passages_lc.py` (live comparison against DOC's FastAPI stack: jobs `stet-lc`, `passages-lc`), `ci/stet_docx_oracle.py`, `ci/passages_docx_oracle.py` and the compare scripts built on them (`ci/stet_docx_compare.py`, `ci/passages_docx_compare.py`), `ci/gen_stet_oracle.py`, `ci/wordread_oracle.py`, `bench/bench_apps.py` (Python half of the Rust-vs-Python table), and the DOC-own-stack e2e shards.
These need the Python code at a **pinned ref**, not in the tree: either a `platform-python` branch (below) or a checkout of a tag.

## Frontend (do not touch under the current rule)

`frontend/src/routes/{passages,stet}/`, `frontend/src/lib/{passages,stet}/` and the Playwright tests `frontend/tests/e2e/{passages,stet}*_test*.ts` are DOC's own UI; the Rust stack has its own `frontend-passages` and `frontend-stet` packages and runs DOC's Playwright tests against them. Removing DOC's copies is a separate decision.

## Order I would use

1. Move the two `data/` directories into `platform-rs/` (one commit with the Dockerfile, dockerignore and oracle-default edits).
2. Create the pinned Python reference (below) and point the oracles and L-C jobs at it.
3. Remove the router mounts and the `url_utils` import in DOC's API; run DOC's own unit and e2e tests.
4. Remove `backend/passages`, `backend/stet`, their unit tests, Makefile and Dockerfile lines.
5. Last, and only if wanted, DOC's frontend routes.

## About a `platform-python` branch

Good idea for the apps, with one change: keep it as a **tag or branch of the whole repository at the last commit that has the Python apps**, never edit it, and have the oracle jobs check out that ref (`OLD_REF` already does the same for the docx baseline in `platform-rs.yml`). A branch that is only a copy of the folder would drift from DOC's shared `doc.*` modules that the apps import. Rolling back production then means deploying that tag's image, which already works (the `rollback-image-tag` ops scenario proves a worker can run a previous image on the same volumes).
