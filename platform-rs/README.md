# DOC platform experiment, P7: the Rust build as a full system

An experiment, not a pull request: nothing here replaces DOC's code. DOC's own backend, frontend and compose files in the repository root are untouched; this directory is a second, complete backend (a Rust shell and core with a job runner, and a Python service for docx and PDF) that runs **instead of** DOC's FastAPI + Celery + .NET sidecar in its own compose file, behind DOC's own UI. The other build (a TypeScript shell around the same Rust core) lives on branch `exp/platform-ts`; the shell choice stays open until you have compared both.

## Run it (shortest path)

```bash
git fetch origin exp/platform-rs && git switch exp/platform-rs     # the fork linearcombination-ai/DOC; nothing is in upstream
cd platform-rs
docker compose up --build        # first build: about 10 to 20 minutes (Rust, fonts, Prince, DOC's UI); later builds use the layer cache
```

Open **http://localhost:8001** (DOC's own UI, unchanged). The services answer on DOC's own ports: UI `:8001`, API `:5005`, generated files `:8089`.

Things to try, in this order:

1. **Make a document.** English, Jude (a short book), Unlocked Literal Bible + Translation Notes, *Generate File*. Watch the status text change ("Locating assets", "Provisioning asset files", "Parsing asset files"...). The link appears when it is done; the same file is also listed at http://localhost:8089 .
2. **Make the same document again** (a cache hit: it answers at once from the 30-minute cache), then change one option (a new document).
3. **PDF.** Choose PDF: the worker runs Prince itself when the package for your CPU architecture installed (`docker compose logs worker` says which engine ran), otherwise WeasyPrint's command line, and the document's findings file says so. Prince's non-commercial licence puts its notice on the first page, exactly as in DOC's own image today.
4. **A bigger request**: two languages, by chapter, with Translation Words. The first request clones the repositories; later ones use the cache.
5. **Break it on purpose** (the point of the build): `docker compose kill -s KILL worker` while a document is in progress, then `docker compose start worker`; the job is picked up again and the document still arrives (a crash *inside* the container is restarted by the engine's policy by itself; `docker kill` counts as a manual stop). `docker compose stop worker` drains the running job first. `docker compose restart valkey`: the stack reconnects, queued work survives (append-only file).
6. **Look inside**: `curl localhost:5005/health/status`, `curl localhost:5005/metrics` (Prometheus text), `docker compose logs -f worker` (one JSON line per stage and attempt, with the request id the UI call carried), `docker stats`, `curl localhost:8089/<key>.findings.json` (what was left out, repaired or substituted, in words, next to each document).

Stop: `docker compose down` (keep documents, clones and queue) or `docker compose down -v` (remove them too).

Optional settings (environment or a `.env` file next to `docker-compose.yml`, see `.env.example`): `DATA_API_URL`, `ASSET_CACHING_PERIOD`, `SEND_EMAIL` with `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASSWORD`, `FROM_EMAIL_ADDRESS`, `API_HOST_PORT`, `FRONTEND_HOST_PORT`, `FILESERVER_HOST_PORT`, `WORKER_MEM`, `WORKER_CONCURRENCY`, `PYWORKER_MEM`, `PYWORKER_CONCURRENCY`. Every setting and what it does: `docs/RUNBOOK.md`.

## Rust on your own machine: a fresh clone

You need `rustup` (any recent one) and, for the stack, Docker. Nothing else. `rust-toolchain.toml` pins Rust **1.95.0**, the oldest version that builds the whole workspace (`rust-version = "1.95"`; scripture-kitchen v0.1.24 does not compile on 1.94 or older). `doc-e2e` alone needs only **1.88** (its own `rust-version`). 1.83 (the version of the first failing run) is below both; rustup installs it the first time you run cargo in `platform-rs/`. The Docker images build with 1.100.0 and do not read that file.

**The native end-to-end suite** (`crates/doc-e2e`) talks HTTP to a running stack and is its own cargo workspace: it needs no other setup, in particular not the kitchen checkout below.

```bash
git fetch origin exp/platform-rs && git switch exp/platform-rs
cd platform-rs
docker compose up -d --wait                       # the stack; the first run builds the images (10 to 20 minutes)

cargo e2e run --catalogue e2e-native/catalogue.json --concurrency 8             # all 454 tests; exit status 1 if any fails
cargo e2e run --catalogue e2e-native/catalogue.json -k test_bjz_reg_eph_lbo_1c_chapter   # one test: -k keeps the ids that contain the text
cargo e2e run --catalogue e2e-native/catalogue.json -k test_api.py --junit /tmp/j.xml --markdown /tmp/t.md   # one file, with reports
cargo e2e all66 --langs ceb,en --docx             # all 66 books (slow)
cargo e2e --help                                  # every option and default (--api, --files, --concurrency, --timeout ...)

docker compose down -v                            # when you are done
```

`cargo e2e ...` is an alias (`.cargo/config.toml`) for `cargo run --release --manifest-path crates/doc-e2e/Cargo.toml -- ...`; from inside `crates/doc-e2e/` the plain `cargo run --release -p doc-e2e -- ...` works too. The tool has its own `Cargo.lock` and `target/` under `crates/doc-e2e/`. `--concurrency` is how many tests run at once (default 16; 8 suits a laptop). The stack is expected at `http://localhost:5005` (API) and `http://localhost:8089` (files); `--api` and `--files` point it elsewhere. Why it is separate: a member of the main workspace makes cargo resolve every member first, including the gitignored path dependency on `_exp/kitchen`, and fail before compiling anything on a fresh clone.

**The whole workspace** (the shell, core and job runner: `cargo build`, `cargo test`, `cargo clippy --workspace`) also needs the scripture-kitchen checkout the Docker build clones. One line:

```bash
bash scripts/fetch-kitchen.sh                     # clones scripture-kitchen v0.1.24 (0090c0be) into _exp/kitchen (gitignored); re-run is safe
cargo check --workspace --all-targets --locked    # then any cargo command of docs/RUNBOOK.md
```

CI proves both on a clean checkout with only the pinned toolchain (commit marker `[e2e-fresh]`, jobs `e2e-fresh` and `workspace-minimum`).

## What is where

| Path | What |
|---|---|
| `docker-compose.yml` | the full system (valkey, api, worker, gateway, frontend; `pyworker` is the profile `python`, not started by default); limits, restart policies, health checks, stop grace periods |
| `docker-compose.e2e.yml` | override for the CI end-to-end runs (DOC's own tests in DOC's own image, pointed at the gateway) |
| `containers/` | `core.Dockerfile` (the Rust shell, core and job runner: one image, roles `api` and `worker`), its `worker` stage (the worker image: Prince, WeasyPrint's command, fonts), `pyworker.Dockerfile` (the Python docx and PDF service, the rollback target and CI reference), `gateway/` (nginx), `valkey.conf` |
| `crates/` | the Rust workspace: contract, core, adapters, job runner, the `doc-jobd` binary |
| `python/` | the Python generator and PDF look: since the docx and the PDF are made in Rust (`crates/doc-docx`, `crates/doc-look`), this is the **rollback path and the CI reference** (goldens, `pdfcheck.py`, tests); `seam_server.py` is the HTTP service of the rollback path |
| `ci/` | scripts used by `.github/workflows/platform-rs.yml`: wait for health, smoke test, operations scenarios, load generator, pass table, stats sampler |
| `e2e/`, `scripts/` | the pytest plugin that points DOC's tests at a URL, and the host-side scripts (the stack as plain processes, benchmarks) |
| `docs/P7-PLAN.md` | the plan, written first |
| `docs/RUNBOOK.md` | operating the containers |
| `docs/COMPARISON.md` | evidence tables, same headings as the TypeScript build's file |
| `README.p6.md` | the P6 readme (running the shell without containers) |

## The captain's second round (branch `exp/platform-rs`, task doc-fb-rs)

Ten items of feedback after trying this build; what was done for each, how to run it, and the CI run that proves it are in the report (`data/doc-fb-rs/report.md`). The parts you can run yourself:

| Item | Where | Run it |
|---|---|---|
| 1. all 66 books, `ceb` + `en`, every resource type | `crates/doc-e2e/src/all66.rs` | stack up, then `cargo e2e all66 --langs ceb,en --docx` (slow: its own CI job, marker `[all66]`) |
| 4. native end-to-end suite | `crates/doc-e2e`, `e2e-native/catalogue.json` (DOC's `tests/e2e/doc` as data), `e2e/record_catalogue.py` (writes it) | stack up, then `cargo e2e run --catalogue e2e-native/catalogue.json --concurrency 8` (fresh clone: see "Rust on your own machine"); DOC's pytest stays runnable as the oracle (`docker-compose.e2e.yml`); CI job `e2e-native` compares the two tables |
| 2, 8, 9, 10. docx title page, blank page, running header, links | `python/docx/`, tests in `python/tests/`, checks in `ci/docx_check.py` | `python -m pytest python/tests`; `python ci/docx_check.py FILE.docx` on any docx; CI job `docx` runs ceb+en Luke with every resource type through the old and the new generator |
| 3. chapter labels option removed | `../frontend/src/routes/settings/` | the API field `use_chapter_labels` is still accepted (default `false`) |
| 6. DOC's Playwright tests, one command | `docker-compose.ui-tests.yml` | `docker compose -f docker-compose.yml -f docker-compose.ui-tests.yml --profile ui run --rm ui-tests` (Linux host networking; see the file) |
| 7. New Testament tab | `../frontend/src/routes/books/+page.svelte`, test `../frontend/tests/e2e/nt_tab_test.ts` | CI job `ui-layout` writes screenshots at 375, 640 and 1280 px |

Items 5 (semicolon-free TypeScript) and the TypeScript side of 6 belong to the other build.

## The captain's third round (task doc-fb2-rs): items 11 and 12

| Item | Where | Run it |
|---|---|---|
| 11. no table of contents in the docx | `python/docx/base_docx.py`, tests `python/tests/test_docx_items.py` | `python -m pytest python/tests`; CI job `docx` |
| 12. the PDF has the docx's look (indents of the notes and commentary blocks, fonts, sizes, spacing, header, footer) | `python/docx/style_table.py` (`css()`: one table, docx styles and PDF CSS), `python/pdf_look.py`, `python/pdf_worker.py` (`look_parts`), `crates/doc-jobs/src/pipeline.rs` (`pdf_look_parts`), setting `DOC_PDF_LOOK` (`docx` default, `doc` = the old PDF) | `python -m pytest python/tests`; CI job `pdf-look` (marker `[pdf]`): ceb and en Luke, docx + PDF by WeasyPrint and by Prince, `python/pdfcheck.py` reads indents, sizes, bold and fonts from the PDF's glyphs and compares them with the docx's own styles; the files and page images are the artifact `pdf-look` |

What was done, the evidence and what has no PDF equivalent: `docs/FEEDBACK-ROUND-2.md` and `data/doc-fb2-rs/report.md`.

## Evidence

CI runs on the fork (`linearcombination-ai/DOC`, workflow `platform-rs`, branch `exp/platform-rs`): images are built on the runner (never pushed), the stack is brought up with `docker compose`, and DOC's own tests run against it next to the same tests on DOC's FastAPI + Celery stack, in the same run:

| DOC's own tests | this build | DOC's FastAPI stack |
|---|---|---|
| `tests/e2e/doc` (pytest, 466 test cases, DOC's CI marker expression) | **334 passed, 0 failed, 132 skipped** | 334 / 0 / 132 (0 tests differ) |
| Playwright `frontend/tests/e2e/doc_test_*.ts` (28) | **17 passed, 1 failed, 10 skipped**; **18 / 0 / 10 with `DOC_BOOK_NAME_RULE=doc`** | 18 / 0 / 10 |

Runs: API tests https://github.com/linearcombination-ai/DOC/actions/runs/45740243168 ; UI tests https://github.com/linearcombination-ai/DOC/actions/runs/45741220207 and the proof for the one UI difference https://github.com/linearcombination-ai/DOC/actions/runs/45744743681 ; the final run with every job https://github.com/linearcombination-ai/DOC/actions/runs/45746933784 ; operations https://github.com/linearcombination-ai/DOC/actions/runs/45744949895 (SIGTERM drain, a crashed worker, API and Python service, Valkey restart, 24 documents at once, rollback to another image tag, a 10-minute soak with 600 requests: all pass). The one UI difference is a decision for you, not a defect: DOC normalises the Amharic book name `2ኛ ቆሮንቶስ` to `2 ኛ ቆሮንቶስ` and its own test reads that; the standing rule keeps the name as the translators wrote it, so the default is `written`. Set `DOC_BOOK_NAME_RULE=doc` in `.env` to get DOC's behaviour. Every number (image sizes, build and CI times, memory per container) is in `docs/COMPARISON.md`; `report.md` (delivered next to this source copy) tells the whole story.

## What it does not do yet

STET and Passages routes and tests are out of this phase (listed as excluded in the comparison). Word was not opened on any output: your visual check of the docx in Word is the open item. Prince runs in its non-commercial mode (as DOC's image does).

## Docx and PDF without Python (default) and the rollback

The docx is made by the Rust writer in the worker process (`crates/doc-docx`, engine `core`), the PDF by Prince (or WeasyPrint's command line as the fallback) run by the worker itself
from the HTML that `crates/doc-look` writes (the docx's style table as CSS). No Python process and no Python service runs in the default stack (`docker compose up` does not start
`pyworker`). Output is unchanged: CI runs the Python generator and the Rust writer on every request and fails on any byte of any part that differs (`DOC_DOCX_ENGINE=compare`), and
checks the PDF against the docx's look (`pdfcheck.py`) on both engines.

**Rollback, no rebuild, no code change** (either one, or both):

```
DOC_DOCX_ENGINE=python DOC_PDF_PATH=python docker compose --profile python up -d     # starts pyworker, restarts api and worker with the old path
```

then `docker compose up -d` (without the variables) returns to the default. The Python generator, `python/tests`, `pdfcheck.py` and the goldens stay in the repository as the CI reference.
