# DOC platform experiment, P7: the TypeScript build as a full system

An experiment, not a pull request: nothing here replaces DOC's code. DOC's own backend, frontend and compose files in the repository root are untouched; this directory is a second, complete backend (Rust core compiled to wasm, TypeScript shell, Python docx/PDF seam) that runs **instead of** DOC's FastAPI + Celery in its own compose file, behind DOC's own UI. The other build (Rust shell) lives on branch `exp/platform-rs`; the shell choice stays open until you have compared both.

## Fresh clone (develop and test without Docker for the build, Docker for the stack)

Exact commands, in order, from a clone with nothing installed but git. CI proves the build part on every commit that carries the marker `[e2e-fresh]` (job `fresh-clone`: clean checkout, only node 24 and rustup installed, `vendor/kitchen` asserted absent first, then these commands).

<!-- fresh-clone:begin -->
```bash
cd platform-ts
node --version                                     # must print v24 or newer (package.json "engines")
npm ci                                             # the dependencies, from package-lock.json (typecheck, format:check, test and the e2e runners need them)
bash scripts/fetch-kitchen.sh                      # scripture-kitchen at the pinned commit into vendor/kitchen (gitignored); `npm run core:wasm` runs it too when vendor/kitchen is missing
(cd core && rustup target add wasm32-unknown-unknown)   # needs rustup (https://rustup.rs); run in core/ so it applies to the toolchain core/rust-toolchain.toml pins: Rust 1.95.0, the oldest that builds kitchen v0.1.24 (rustup installs it, and this target, by itself on the first cargo call in core/, so this line is the explicit form)
cargo install wasm-bindgen-cli --version 0.2.130 --locked   # the CLI version Cargo.lock pins; core:wasm stops with this very command if the CLI is missing or another version
npm run core:wasm                                  # builds core/pkg, core/pkg-api (and, with FAULT=1, core/pkg-fault): the wasm core
npm run typecheck                                  # no Docker needed from here to e2e:doc -- --list
npm run format:check
npm run e2e:doc -- --list                          # lists the end-to-end cases without calling a service
docker compose up -d --wait                        # the stack: UI :8001, API :5005, files :8089 (the first build takes 10 to 20 minutes)
npm run e2e:doc                                    # DOC's own end-to-end tests, all of them (needs the stack)
npm run e2e:doc -- --filter 'jude' --concurrency 4 # one test or a few (a regex on the test id), 4 requests at a time (default 8)
npm run e2e:all-books                              # one request for all 66 books (slow; see the testing table below for the compose override it likes)
pip install -r python/requirements.txt pytest pdfplumber   # the docx and PDF checks: weasyprint, jinja2, pytest, pdfplumber
(cd python/tests && PYTHONPATH=../docxgen:.. python -m pytest -q .)   # the docx and PDF checks
(cd ../frontend && npm ci && npx playwright install chromium && CI=true npx playwright test doc_test)   # DOC's Playwright tests against the running stack
```
<!-- fresh-clone:end -->

No Docker is needed up to and including `npm run e2e:doc -- --list`. The docx and PDF checks also need Pango and a Noto font (`sudo apt-get install -y fonts-noto-core libpango-1.0-0 libpangoft2-1.0-0` on Debian or Ubuntu). `npm test` additionally needs a `valkey-server` or `redis-server` binary. The Docker images do not use `rust-toolchain.toml`: they build with their own pinned toolchain (`RUSTUP_TOOLCHAIN` in `docker/Dockerfile.*`), and so does CI.

Files that default to the developer lab directory `_exp/` (gitignored, not part of a clone): `tools/doc-celery/env.sh` and `tools/e2e/run-doc-e2e.sh` (DOC's own FastAPI + Celery stack, for the comparison with DOC; both stop with a message that names the setup step), and `test/formats.test.ts` (`DOC_VENV_PYTHON`).

## Run it (shortest path)

```bash
cd platform-ts
docker compose up --build        # first build: roughly 10 to 20 minutes (Rust core, node, fonts, Prince, DOC's UI); later builds use the layer cache
```

Open **http://localhost:8001** (DOC's own UI). The services answer on DOC's own ports: UI `:8001`, API `:5005`, generated files `:8089`.

Things to try, in this order:

1. **Make a document.** English, Jude (a short book), Unlocked Literal Bible + Translation Notes, *Generate File*. Watch the status text change ("Receiving request", "Locating assets", "Assembling content", "Converting to Docx"...). The link appears when it is done; the same file is listed at http://localhost:8089 .
2. **Make the same document again** (cache hit in about 50 ms), then change one option (a new document).
3. **PDF.** Choose PDF: the worker uses Prince when the Prince package installed for your CPU architecture (the log says which engine ran), otherwise WeasyPrint. Prince's non-commercial licence puts its notice on the first page, as in DOC today.
4. **A bigger request**: two languages, by chapter, with Translation Words (a first request clones the repositories; later ones use the 30-minute cache).
5. **Break it on purpose** (the point of the build): `docker compose kill -s KILL worker` while a document is in progress. The job is picked up again after the lock expires (about 30 seconds) and the document still arrives. `docker compose stop worker` instead drains the running job first. `docker compose restart valkey` while idle: the stack reconnects by itself.
6. **Look inside**: `curl localhost:5005/health/status`, `curl localhost:5005/metrics` (Prometheus text), `docker compose logs -f worker` (one JSON line per stage and attempt, with the request id the UI call carried), `docker stats`.

Stop: `docker compose down` (keep documents, clones and queue) or `docker compose down -v` (remove them too).

Optional settings (environment or a `.env` file next to `docker-compose.yml`): `PDF_ENGINE` (`auto` default, `prince`, `weasyprint`, `off`), `PDF_PATH` (`direct` default: the core writes the HTML and the engine is called from the worker with no Python; `python`: the old route, for rollback), `DOCX_ENGINE` (`core` default: the Rust writer in the core, no Python; `python`: the Python generator, for rollback; `compare`: both, any difference fails the job), `DATA_API_URL`, `VALKEY_PASSWORD`, `SEND_EMAIL` with `SMTP_HOST`/`SMTP_PORT`/`SMTP_USER`/`SMTP_PASSWORD`/`FROM_EMAIL_ADDRESS`, `API_HOST_PORT`, `FRONTEND_HOST_PORT`, `FILESERVER_HOST_PORT`, `WORKER_MEM_LIMIT`, `WORKER_CONCURRENCY`. Every setting and what it does: `docs/RUNBOOK.md`.

## Docx engine and rollback

The docx is written by the Rust core (`DOCX_ENGINE=core`, the default) and the PDF goes through the core's HTML and the engine called from the worker (`PDF_PATH=direct`, the default): with both defaults the worker starts no Python process. The three values of `DOCX_ENGINE`:

| Value | What it does |
|---|---|
| `core` (default) | the Rust writer (`doc-docx`) makes the docx |
| `python` | the Python generator makes the docx (the pre-flip behaviour) |
| `compare` | both run, the Python file is served, any difference between the packages' parts fails the job (CI uses it) |

**Rollback, no rebuild:** set `DOCX_ENGINE=python` (docx) and `PDF_PATH=python` (PDF) in the environment or `.env` and restart the worker. Python stays installed in the worker image for this.

The Python generator (`python/docxgen`, `python/pdf_look.py`) and `python/tests` are kept as the CI-only reference the Rust goldens are checked against (`tools/docx/docx_golden.py`, `tools/look/look_golden.py`, `DOCX_ENGINE=compare` in the CI stacks): do not delete them without updating those golden checks.

## What is where

| Path | What |
|---|---|
| `docker-compose.yml` | the full system (valkey, api, worker, gateway, frontend); limits, restart policies, health checks, stop grace periods |
| `docker-compose.e2e.yml` | override for the CI end-to-end runs (the test runner) |
| `docker/` | `Dockerfile.shell` (api), `Dockerfile.worker` (worker: node + Python + Prince + fonts), `gateway/` (nginx), `valkey.conf` |
| `core/` | the Rust core (workspace), built to wasm |
| `src/` | the TypeScript shell: API, job runner, acquirer, catalog client, observability |
| `python/` | the docx / HTML / PDF seam (supervised Python processes) |
| `ci/` | smoke test, DOC's end-to-end test shim, stats sampler, summary scripts used by `.github/workflows/platform-ts.yml` |
| `e2e/` | the native TypeScript end-to-end suite: `cases.json` (generated from DOC's pytest files by `tools/e2e/extract_cases.py`), the runner, the all-66-books test |
| `test/`, `tools/`, `scripts/` | tests (real Valkey/Redis, git, SMTP, Python, wasm), soak and bench tools, build scripts |
| `docs/P7-PLAN.md` | the plan, written first |
| `docs/RUNBOOK.md` | operating the containers |
| `docs/COMPARISON.md` | evidence tables, same headings as the Rust build's file |
| `docs/LOCAL-STACK.md` | running the same stack as plain processes (no docker), for development |

## Evidence

CI runs on the fork (`linearcombination-ai/DOC`, workflow `platform-ts`, branch `exp/platform-ts`): images are built on the runner (never pushed), the stack is brought up with `docker compose`, and DOC's own tests run against it next to the same tests on DOC's FastAPI + Celery stack, in the same run:

| DOC's own tests | this build | DOC's FastAPI stack |
|---|---|---|
| `tests/e2e/doc` (pytest, 458 entries: 454 tests and 4 modules skipped as a whole, DOC's CI marker expression) | **334 passed, 0 failed, 124 skipped** | 334 / 0 / 124 (0 tests differ) |
| the same tests as the native TypeScript suite (`e2e/`) | **334 / 0 / 124, every one of the 458 entries as in pytest** | 334 / 0 / 124 (same, run against DOC's stack) |
| Playwright `frontend/tests/e2e/doc_test_*.ts` (28 of DOC's plus 3 new: the New Testament tab at three widths) | **21 passed, 0 failed, 10 skipped** | 21 / 0 / 10 |

Run: https://github.com/linearcombination-ai/DOC/actions/runs/45729013524 . The operations scenarios (SIGTERM drain, a crashed container, Valkey restart, 24 documents at once, rollback to another image tag, a 10-minute soak) and every number (image sizes, build and CI times, memory per container) are in `docs/COMPARISON.md`. Operating the containers: `docs/RUNBOOK.md`, section 0.

## Testing it (what runs where)

| What | Command (from `platform-ts/`) | Needs |
|---|---|---|
| Unit and integration tests (real Valkey, git, Python, wasm) | `npm test` | node 24+, the wasm core built (`npm run core:wasm`), a `valkey-server` or `redis-server` binary |
| DOC's frontend (Playwright) tests against the running stack | `docker compose up -d --wait && docker compose --profile ui-tests run --rm ui-tests` | Docker; Linux (see below) |
| DOC's backend end-to-end tests, native TypeScript suite (454 tests, same ids and skips as DOC's `tests/e2e/doc`) | `npm run e2e:doc` | the stack running (API on :5005, files on :8089) |
| The same backend tests as DOC's own pytest files (the parity oracle) | `docker compose -f docker-compose.yml -f docker-compose.e2e.yml --profile e2e run --rm test-runner` | Docker |
| One request for all 66 books, `ceb` and `en`, every resource type both offer (slow, its own test) | `npm run e2e:all-books` (use `docker-compose.e2e-all-books.yml` for the larger deadlines and memory it needs) | the stack running |
| docx and PDF checks (title page, no blank page, hyperlinks, running header, PDF look) | `pip install -r python/requirements.txt pytest pdfplumber`, then `cd python/tests && PYTHONPATH=../docxgen:.. python -m pytest -q .` | Python 3.12+ |
| Formatting (Prettier, no semicolons) | `npm run format:check` (fix with `npm run format`) | node |

**DOC's Playwright tests, locally, with one command.** The tests are DOC's own (`frontend/tests/e2e/doc_test_*.ts`, built into the image from `frontend/testsDockerfile`, unchanged). The `ui-tests` service in `docker-compose.yml` runs them against the stack you have up: `docker compose up -d --wait` then `docker compose --profile ui-tests run --rm ui-tests`. The first run builds the test image (Playwright's Chromium image, a few minutes). Options by environment variable: `UI_TEST_FILTER` (a file name filter, default `doc_test`; e.g. `UI_TEST_FILTER=doc_test_layout_nt_tab`), `PLAYWRIGHT_SHARD=2/4`. Results are written to `ui-results/` (`junit.xml`, and `test-results/` with the screenshots and the traces of failures). The runner uses the host's network because the tests open `http://localhost:8001` and the page calls `http://localhost:5005` (DOC's own `docker-compose.frontend-test.yml` does the same): on Linux that just works; on Docker Desktop (macOS, Windows) either turn on host networking in its settings or run the tests with node on the host: `cd ../frontend && npm ci && npx playwright install chromium && CI=true npx playwright test doc_test`. STET and Passages tests are not part of this build.

**Formatting.** The TypeScript is formatted by Prettier with no semicolons (`.prettierrc.json`; `.editorconfig` and `.vscode/settings.json` set the editor to match). CI runs `prettier --check`.

## What it does not do yet

STET and Passages routes and tests are out of this phase (listed as excluded in the comparison). Word was not opened on any output: the docx and (since feedback round 2, `PDF_LOOK=docx`) the PDF share one style table (`python/docxgen/profile_look.py`; the PDF is made by `python/pdf_look.py`), while the HTML file stays DOC's own markup and CSS, so **your visual check of the docx in Word and of the PDF is the open item** (`docs/FEEDBACK-ROUND-2.md`; the `pdf-look` CI job attaches both and page images). Prince runs in its non-commercial mode (as DOC's image does). See `report.md` for what was and was not measured.
