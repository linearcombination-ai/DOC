//! `doc-jobd`: the Rust shell with the job runner. One binary, role from `DOC_JOBD_ROLE`: `all` (API and
//! worker, default), `api` (HTTP only), `worker` (runner only). The API enqueues, the worker runs; they meet only
//! in the store, so either can be restarted, scaled or killed without the other noticing.
//!
//! Subcommands: `core-stage IN OUT` (the killable core, started by the worker itself) and `check-config`
//! (validate the environment, print a summary, exit 0 or 2).

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use doc_acquire::GitAcquirer;
use doc_app::App;
use doc_catalog::{CatalogStats, HttpCatalog};
use doc_jobs::dispatch::{Dispatch, NotServed};
use doc_jobs::api::{ops_routes, request_id_mw, routes, JobsApi};
use doc_jobs::config::{JobdConfig, Role, StoreKind};
use doc_jobs::lock::{MemLock, RedisLock};
use doc_jobs::mem_store::MemStore;
use doc_jobs::metrics;
use doc_jobs::pipeline::DocPipeline;
use doc_jobs::redis_store::{redact, RedisStore};
use doc_jobs::runner::Runner;
use doc_jobs::store::JobStore;
use doc_kitchen::KitchenCanon;
use doc_ports::RepoLock;
use doc_shell::config::Config;
use doc_shell::{build_with, Shared};
use serde_json::json;
use tokio::sync::watch;
use tracing::{error, info, warn};
use tracing_subscriber::EnvFilter;


async fn shutdown_signal() {
    let ctrl_c = tokio::signal::ctrl_c();
    let mut term = match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
        Ok(s) => s,
        Err(e) => {
            error!(error = %e, "cannot install the SIGTERM handler");
            let _ = ctrl_c.await;
            return;
        }
    };
    tokio::select! { _ = ctrl_c => {}, _ = term.recv() => {} }
    info!("shutdown requested");
}

/// Everything a running process reports about itself, and the deltas of its local counters.
struct Beat {
    id: String,
    role: Role,
    started: Instant,
    catalog: Arc<CatalogStats>,
    clones: Arc<dyn Fn() -> u64 + Send + Sync>,
    running: Arc<dyn Fn() -> usize + Send + Sync>,
}

#[derive(Default)]
struct Last {
    refreshes: u64,
    failures: u64,
    clones: u64,
}

impl Beat {
    fn info(&self) -> String {
        let c = &self.catalog;
        json!({
            "role": self.role.as_str(), "id": self.id, "pid": std::process::id(), "uptime_s": self.started.elapsed().as_secs(), "version": env!("CARGO_PKG_VERSION"),
            "catalog": {"last_ok_unix_s": c.last_ok_unix_s.load(Ordering::SeqCst), "refreshes": c.refreshes.load(Ordering::SeqCst), "failures": c.failures.load(Ordering::SeqCst)},
            "clones": (self.clones)(), "running_jobs": (self.running)(),
            "memory": {"peak_bytes": metrics::peak_memory_bytes()},
        })
        .to_string()
    }

    async fn run<S: JobStore>(self, store: Arc<S>, every: Duration, mut sd: watch::Receiver<bool>) {
        let mut last = Last::default();
        loop {
            if let Err(e) = store.worker_beat(&self.id, &self.info(), every * 3).await {
                warn!(error = %e, "cannot report liveness to the store");
            }
            // flush the deltas of the process-local counters into the cluster-wide metrics
            let mut items: Vec<(String, u64)> = Vec::new();
            let (r, f, cl) = (self.catalog.refreshes.load(Ordering::SeqCst), self.catalog.failures.load(Ordering::SeqCst), (self.clones)());
            items.push((metrics::counter("doc_catalog_refreshes_total", &[]), r - last.refreshes));
            items.push((metrics::counter("doc_catalog_refresh_failures_total", &[]), f - last.failures));
            items.push((metrics::counter("doc_repo_clones_total", &[]), cl - last.clones));
            (last.refreshes, last.failures, last.clones) = (r, f, cl);
            items.retain(|(_, n)| *n > 0);
            let _ = store.metric_add(&items).await;
            tokio::select! { _ = tokio::time::sleep(every) => {}, _ = sd.changed() => {} }
            if *sd.borrow() {
                return;
            }
        }
    }
}

async fn serve(router: axum::Router, addr: &str, mut sd: watch::Receiver<bool>, what: &'static str) -> Result<tokio::task::JoinHandle<()>, std::process::ExitCode> {
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(err) => {
            error!(addr, error = %err, what, "cannot bind");
            return Err(std::process::ExitCode::from(2));
        }
    };
    info!(addr, what, "listening");
    Ok(tokio::spawn(async move {
        let shutdown = async move {
            while !*sd.borrow() {
                if sd.changed().await.is_err() {
                    break;
                }
            }
        };
        if let Err(err) = axum::serve(listener, router).with_graceful_shutdown(shutdown).await {
            error!(error = %err, what, "server error");
        }
    }))
}

async fn run<S: JobStore>(store: Arc<S>, store_kind: &'static str, cfg: JobdConfig, config: Config, lock: Option<Arc<dyn RepoLock>>) -> std::process::ExitCode {
    let catalog = match HttpCatalog::new(config.catalog.clone()) {
        Ok(c) => c,
        Err(err) => {
            error!(error = %err, "cannot build the HTTP client");
            return std::process::ExitCode::from(2);
        }
    };
    let catalog_stats = catalog.stats();
    let acquirer = match lock {
        Some(l) => GitAcquirer::with_lock(config.git.clone(), l),
        None => GitAcquirer::new(config.git.clone()),
    };
    let clones = acquirer.clones_run();
    let app = Arc::new(App::new(catalog, acquirer, Arc::new(KitchenCanon), config.app.clone()));
    let (sd_tx, sd_rx) = watch::channel(false);
    tokio::spawn(async move {
        shutdown_signal().await;
        let _ = sd_tx.send(true);
    });
    // the Passages flag set: the worker's handler and the api's key (and verse-list sort) must agree, so both read it here
    let passages_compat = match doc_passages::Compat::from_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("DOC_PASSAGES_MODE / DOC_PASSAGES_COMPAT: {e}");
            std::process::exit(2);
        }
    };
    info!(flags = ?passages_compat.on(), "passages flag set resolved");
    // the STET flag set, resolved once as well (DOC_STET_MODE unset: as built plus the bridge text, the captain's call; as_built: Python exactly; DOC_STET_COMPAT: single flags on top, e.g. bullet_styles)
    let stet_compat = match doc_stet::Compat::from_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("DOC_STET_MODE / DOC_STET_COMPAT: {e}");
            std::process::exit(2);
        }
    };
    info!(flags = ?stet_compat.on(), "stet flag set resolved");
    let mut tasks = tokio::task::JoinSet::new();
    let worker_id = cfg.runner.worker_id.clone();
    let mut running: Arc<dyn Fn() -> usize + Send + Sync> = Arc::new(|| 0);
    if cfg.role.runs_worker() {
        let pc = cfg.pipeline.clone();
        // Scratch of dead attempts: older than two job ceilings cannot belong to a live attempt.
        let swept = pc.dirs.sweep_scratch(cfg.runner.job_ceiling * 2);
        info!(swept, output = %pc.dirs.output.display(), "worker starting; scratch of dead attempts removed");
        // the DOC pipeline serves the DOC kinds; `passages.docx` is served by the Passages handler (the Word document, with the job JSON and the findings
        // file next to it); `stet.docx` is served by the STET handler (stage 6: the Word document, the job JSON, the findings file and the email). A kind that
        // is an app kind but has no handler fails permanently and says so
        let passages = doc_passages_handler::PassagesHandler {
            app: app.clone(),
            store: store.clone(),
            cfg: doc_passages_handler::PassagesConfig {
                dirs: pc.dirs.clone(),
                fresh_for: pc.fresh_for,
                locate: pc.stages.locate,
                provision: pc.stages.provision,
                compat: passages_compat,
                clock: pc.clock.clone(),
                email: pc.email.clone(),
                email_body_template: pc.email_body_template.clone(),
                labeler: pc.labeler.clone(),
                findings: pc.findings,
            },
        };
        let stet = doc_stet_handler::StetHandler {
            app: app.clone(),
            store: store.clone(),
            cfg: doc_stet_handler::StetConfig {
                dirs: pc.dirs.clone(),
                stet_dir: std::path::PathBuf::from(std::env::var("DOC_STET_DIR").unwrap_or_else(|_| "backend/stet/data".to_string())),
                fresh_for: pc.fresh_for,
                locate: pc.stages.locate,
                provision: pc.stages.provision,
                compat: stet_compat,
                clock: pc.clock.clone(),
                email: pc.email.clone(),
                email_body_template: pc.email_body_template.clone(),
                labeler: pc.labeler.clone(),
                findings: pc.findings,
            },
        };
        let handler = Arc::new(Dispatch {
            default: DocPipeline { app: app.clone(), cfg: pc.clone(), store: store.clone() },
            other: Dispatch {
                default: Dispatch { default: NotServed, other: stet, other_kinds: vec![doc_stet_handler::KIND_STET.to_string()] },
                other: passages,
                other_kinds: vec![doc_passages_handler::KIND_PASSAGES.to_string()],
            },
            other_kinds: doc_jobs::redis_store::APP_KINDS.iter().map(|k| (*k).to_string()).collect(),
        });
        let runner = Runner::new(store.clone(), handler, cfg.runner.clone());
        let r2 = runner.clone();
        running = Arc::new(move || r2.running_jobs());
        let sd = sd_rx.clone();
        tasks.spawn(async move { runner.run(sd).await });
        // the janitor: DOC's cache expiry (a document older than the freshness window plus a grace is deleted)
        let (dirs, expire_after, scratch_age, every) = (pc.dirs.clone(), pc.fresh_for + cfg.output_grace, cfg.runner.job_ceiling * 2, cfg.janitor_every);
        let mut sd = sd_rx.clone();
        tasks.spawn(async move {
            loop {
                tokio::select! { _ = tokio::time::sleep(every) => {}, _ = sd.changed() => {} }
                if *sd.borrow() {
                    return;
                }
                let (d, s) = (dirs.expire_outputs(expire_after), dirs.sweep_scratch(scratch_age));
                if d + s > 0 {
                    info!(expired_outputs = d, dead_scratch = s, "janitor removed files");
                }
            }
        });
    }
    let beat = Beat { id: worker_id.clone(), role: cfg.role, started: Instant::now(), catalog: catalog_stats, clones, running };
    {
        let (st, sd, every) = (store.clone(), sd_rx.clone(), cfg.beat_every);
        tasks.spawn(async move { beat.run(st, every, sd).await });
    }
    let api = Arc::new(JobsApi {
        store: store.clone(),
        in_flight_ttl: cfg.runner.in_flight_ttl,
        store_kind,
        limits: cfg.pipeline.limits.clone(),
        output_dir: cfg.pipeline.dirs.output.clone(),
        pdf_enabled: cfg.pipeline.pdf.is_some(),
        alive_within: cfg.beat_every * 3,
        started: Instant::now(),
        findings: cfg.pipeline.findings,
    });
    if cfg.role.runs_api() {
        let shared = Arc::new(Shared { app: app.clone(), default_mode: config.app.default_mode });
        // the Passages service (doc-passages-svc): its routes join the job routes inside the same CORS, tracing and request-id layers; its OpenAPI document is its own
        let passages_svc = Arc::new(doc_passages_svc::PassagesSvc::new(
            app.clone(),
            store.clone(),
            doc_passages_svc::PassagesSvcConfig {
                data_dir: std::path::PathBuf::from(std::env::var("DOC_PASSAGES_DIR").unwrap_or_else(|_| "backend/passages/data".to_string())),
                compat: passages_compat,
                mode: config.app.default_mode,
                in_flight_ttl: cfg.runner.in_flight_ttl,
                output_dir: cfg.pipeline.dirs.output.clone(),
                min_free_bytes: cfg.pipeline.limits.min_free_bytes,
            },
        ));
        // the STET service (doc-stet-svc): same pattern, its own OpenAPI document; the flag set is the worker's (the key of a request depends on it)
        let stet_svc = Arc::new(doc_stet_svc::StetSvc::new(
            app.clone(),
            store.clone(),
            doc_stet_svc::StetSvcConfig {
                stet_dir: std::path::PathBuf::from(std::env::var("DOC_STET_DIR").unwrap_or_else(|_| "backend/stet/data".to_string())),
                compat: stet_compat,
                mode: config.app.default_mode,
                in_flight_ttl: cfg.runner.in_flight_ttl,
                output_dir: cfg.pipeline.dirs.output.clone(),
                min_free_bytes: cfg.pipeline.limits.min_free_bytes,
            },
        ));
        // the words of the web pages per language (doc-l10n-svc): platform plumbing for the three frontends, not part of any OpenAPI document; the approval switch is the documents' (DOC_L10N_APPROVAL)
        let extra = routes(api.clone()).merge(doc_passages_svc::routes(passages_svc)).merge(doc_stet_svc::routes(stet_svc)).merge(doc_l10n_svc::routes_from_env());
        let (router, _openapi) = build_with(shared, &config.cors_origins, Some(extra), Some(<doc_contract::jobs::JobsApiDoc as utoipa::OpenApi>::openapi()));
        let router = router.layer(axum::middleware::from_fn(request_id_mw));
        match serve(router, &config.addr, sd_rx.clone(), "api").await {
            Ok(h) => {
                tasks.spawn(async move {
                    let _ = h.await;
                });
            }
            Err(code) => return code,
        }
        info!(addr = %config.addr, role = cfg.role.as_str(), store = store_kind, worker = %worker_id, "doc-jobd listening");
    } else if let Some(addr) = &cfg.ops_addr {
        match serve(ops_routes(api.clone()), addr, sd_rx.clone(), "ops").await {
            Ok(h) => {
                tasks.spawn(async move {
                    let _ = h.await;
                });
            }
            Err(code) => return code,
        }
    }
    while tasks.join_next().await.is_some() {}
    info!("doc-jobd stopped");
    std::process::ExitCode::SUCCESS
}

fn summary(cfg: &JobdConfig, config: &Config) -> String {
    format!(
        "kinds={} role={} store={:?} redis={} namespace={} addr={} output={} core_mode={:?} concurrency={} lease_ms={} max_attempts={} drain_ms={} fresh_for_s={} max_body={} min_free_mb={} email_enabled={}",
        cfg.kinds.as_ref().map_or_else(|| "all".to_string(), |k| k.join(",")),
        cfg.role.as_str(),
        cfg.store,
        redact(&cfg.redis.url),
        cfg.namespace,
        config.addr,
        cfg.pipeline.dirs.output.display(),
        cfg.pipeline.core.mode,
        cfg.runner.concurrency,
        cfg.runner.lease_ttl.as_millis(),
        cfg.runner.max_attempts,
        cfg.runner.drain_deadline.as_millis(),
        cfg.pipeline.fresh_for.as_secs(),
        cfg.pipeline.limits.max_body_bytes,
        cfg.pipeline.limits.min_free_bytes / 1_048_576,
        cfg.pipeline.email.as_ref().is_some_and(|e| e.enabled),
    )
}

/// Settings of the removed Python docx/PDF workers: still set in an old deployment, ignored (with a warning), never a start-up error.
const REMOVED_VARS: &[&str] = &[
    "DOC_DOCX_ENGINE",
    "DOC_DOCX_MODE",
    "DOC_JOBD_PYTHON",
    "DOC_JOBD_DOCX_WORKER",
    "DOC_JOBD_DOCX_DEADLINE_MS",
    "DOC_DOCX_POOL_SIZE",
    "DOC_DOCX_RECYCLE_AFTER",
    "DOC_DOCX_RSS_CEILING_MB",
    "DOC_PYWORKER_URL",
    "DOC_PDF_PATH",
    "DOC_PDF_PYTHON",
    "DOC_PDF_WORKER",
];

/// Settings of DOC's old Python product (`backend/doc/config.py`, the Celery and gunicorn settings, the compose file's ports) that the Rust platform has no use for. A devops
/// environment file written for the Python product still carries them: they are ignored with one warning at start, never an error. Names the Rust code does read
/// (`DATA_API_URL`, `ASSET_CACHING_PERIOD`, `ASSET_CACHING_ENABLED`, `RESOURCE_ASSETS_DIR`, `SMTP_*`, ...) and names compose reads (`IMAGE_TAG`, the
/// `*_HOST_PORT` ports) are not in this list. The test below keeps it that way.
const OBSOLETE_PYTHON_VARS: &[&str] = &[
    // the job queue and its dashboard: Valkey streams replace Celery and Flower (the queue store is DOC_JOBD_REDIS_URL, nothing else)
    "CELERY_BROKER_URL",
    "CELERY_RESULT_BACKEND",
    "FLOWER_PORT",
    "CELERY_DASHBOARD_HOST_PORT",
    // gunicorn and uvicorn
    "PORT",
    "HOST",
    "BIND",
    "WORKERS_PER_CORE",
    "MAX_WORKERS",
    "WEB_CONCURRENCY",
    "LOG_LEVEL",
    "ACCESS_LOG",
    "ERROR_LOG",
    "GRACEFUL_TIMEOUT",
    "TIMEOUT",
    "KEEP_ALIVE",
    "API_LOCAL_PORT",
    "API_TEST_BASE_URL",
    "DOTNET_API_PORT",
    // the .NET USFM sidecar's repair switches and the git/download choices: the Rust platform always uses the git command and never repairs USFM
    "USE_GIT_CLI",
    "DOWNLOAD_ASSETS",
    "LOCK_TIMEOUT_SECONDS",
    "CHECK_USFM",
    "CHECK_ALL_BOOKS_FOR_LANGUAGE",
    "USE_LOCALIZED_BOOK_NAME",
    // choices that are request options or fixed behaviour here
    "SHOW_TN_BOOK_INTRO",
    "LINK_RATHER_THAN_INCLUDE_TW_DEFINITIONS",
    // logging and paths
    "LOGGING_CONFIG_FILE_PATH",
    "WORKING_DIR",
    "DOCUMENT_OUTPUT_DIR",
    "STET_DIR",
    "EN_RG_DIR",
    "DOCX_TEMPLATE_PATH",
    // read by validation only, never used, even by the Python
    "TO_EMAIL_ADDRESS",
];

/// The names of both lists that the environment sets (even to an empty string: a leftover is a leftover), in list order.
fn leftover_vars(vars: &HashMap<String, String>) -> Vec<&'static str> {
    REMOVED_VARS.iter().chain(OBSOLETE_PYTHON_VARS).copied().filter(|n| vars.contains_key(*n)).collect()
}

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("core-stage") {
        let (Some(i), Some(o)) = (args.get(2), args.get(3)) else {
            eprintln!("usage: doc-jobd core-stage IN.json OUT.json");
            return std::process::ExitCode::from(2);
        };
        return std::process::ExitCode::from(u8::try_from(doc_jobs::core_stage::child_main(std::path::Path::new(i), std::path::Path::new(o))).unwrap_or(3));
    }
    if args.get(1).map(String::as_str) == Some("print-passages-openapi") {
        // the Passages service's own contract (no configuration needed: the document is static)
        return match doc_passages_svc::openapi().to_pretty_json() {
            Ok(j) => {
                println!("{j}");
                std::process::ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("cannot serialise the OpenAPI document: {e}");
                std::process::ExitCode::from(1)
            }
        };
    }
    if args.get(1).map(String::as_str) == Some("print-stet-openapi") {
        // the STET service's own contract (static, like the Passages one)
        return match doc_stet_svc::openapi().to_pretty_json() {
            Ok(j) => {
                println!("{j}");
                std::process::ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("cannot serialise the OpenAPI document: {e}");
                std::process::ExitCode::from(1)
            }
        };
    }
    let vars: HashMap<String, String> = std::env::vars().collect();
    // Both layers are validated and every problem is reported together, before anything is started.
    let shell = Config::from_vars(&vars);
    let jobd = JobdConfig::from_vars(&vars);
    let (config, cfg) = match (shell, jobd) {
        (Ok(a), Ok(b)) => (a, b),
        (a, b) => {
            let mut problems: Vec<String> = Vec::new();
            if let Err(e) = a {
                problems.extend(e.0);
            }
            if let Err(e) = b {
                problems.extend(e.0);
            }
            eprintln!("invalid configuration:\n  {}", problems.join("\n  "));
            return std::process::ExitCode::from(2);
        }
    };
    if args.get(1).map(String::as_str) == Some("print-openapi") {
        // the whole contract (the read endpoints, the findings routes, the job endpoints), from the real router
        let Ok(catalog) = HttpCatalog::new(config.catalog.clone()) else {
            eprintln!("cannot build the HTTP client");
            return std::process::ExitCode::from(1);
        };
        let app = Arc::new(App::new(catalog, GitAcquirer::new(config.git.clone()), Arc::new(KitchenCanon), config.app.clone()));
        let shared = Arc::new(Shared { app, default_mode: config.app.default_mode });
        let api = Arc::new(JobsApi { store: Arc::new(MemStore::new()), in_flight_ttl: cfg.runner.in_flight_ttl, store_kind: "memory", limits: cfg.pipeline.limits.clone(), output_dir: cfg.pipeline.dirs.output.clone(), pdf_enabled: cfg.pipeline.pdf.is_some(), alive_within: Duration::from_secs(15), started: Instant::now(), findings: cfg.pipeline.findings });
        let (_router, doc) = build_with(shared, &[], Some(routes(api)), Some(<doc_contract::jobs::JobsApiDoc as utoipa::OpenApi>::openapi()));
        return match doc.to_pretty_json() {
            Ok(j) => {
                println!("{j}");
                std::process::ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("cannot serialise the OpenAPI document: {e}");
                std::process::ExitCode::from(1)
            }
        };
    }
    if args.get(1).map(String::as_str) == Some("check-config") {
        // the two apps' flag sets are resolved at start (`run`); the check reads them too, so a setting a product build refuses (`as_built`, a `-flag`) is found here, not at the first start
        let mut bad = false;
        if let Err(e) = doc_passages::Compat::from_env() {
            eprintln!("DOC_PASSAGES_MODE / DOC_PASSAGES_COMPAT: {e}");
            bad = true;
        }
        if let Err(e) = doc_stet::Compat::from_env() {
            eprintln!("DOC_STET_MODE / DOC_STET_COMPAT: {e}");
            bad = true;
        }
        if bad {
            return std::process::ExitCode::from(2);
        }
        println!("configuration ok: {}", summary(&cfg, &config));
        return std::process::ExitCode::SUCCESS;
    }
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let b = tracing_subscriber::fmt().with_env_filter(filter).with_target(true);
    if config.log_json {
        b.json().flatten_event(true).init();
    } else {
        b.init();
    }
    let rt = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("cannot start the async runtime: {e}");
            return std::process::ExitCode::from(2);
        }
    };
    rt.block_on(async move {
        info!(config = %summary(&cfg, &config), "starting");
        // one line for all of them: an environment file of the old product carries a dozen
        let leftover = leftover_vars(&vars);
        if !leftover.is_empty() {
            warn!(count = leftover.len(), variables = %leftover.join(", "), "each of these environment variables no longer does anything and is ignored (the docx is made in-process, the PDF by the engine command; the Rust platform does not use Celery, gunicorn or USFM repair; the queue store is set with DOC_JOBD_REDIS_URL): remove them from the environment");
        }
        match cfg.store {
            StoreKind::Memory => run(Arc::new(match &cfg.kinds { Some(k) => MemStore::new().with_kinds(k), None => MemStore::new() }), "memory", cfg.clone(), config, Some(MemLock::new(Duration::from_secs(30)) as Arc<dyn RepoLock>)).await,
            StoreKind::Redis => {
                // Redis may be down when the process starts (a deploy order, a restart): wait, do not die.
                let mut n = 0u32;
                let store = loop {
                    match RedisStore::connect_with(&cfg.redis, &cfg.namespace).await {
                        Ok(s) => match &cfg.kinds {
                            Some(kinds) => match s.with_kinds(kinds) {
                                Ok(s) => break s,
                                Err(err) => {
                                    error!(error = %err, "DOC_JOBD_KINDS is not usable");
                                    return std::process::ExitCode::from(2);
                                }
                            },
                            None => break s,
                        },
                        Err(err) => {
                            n += 1;
                            error!(error = %err, attempt = n, redis = %redact(&cfg.redis.url), "cannot reach Redis; retrying");
                            tokio::time::sleep(Duration::from_secs(u64::from(n.min(10)))).await;
                        }
                    }
                };
                let lock: Option<Arc<dyn RepoLock>> = cfg.clone_lock.then(|| Arc::new(RedisLock::new(store.connection(), &cfg.namespace, &format!("{}.{}", cfg.runner.worker_id, std::process::id()), config.git.lock_lease)) as Arc<dyn RepoLock>);
                run(Arc::new(store), "redis", cfg.clone(), config, lock).await
            }
        }
    })
}

#[cfg(test)]
mod leftover_vars_tests {
    use super::{leftover_vars, OBSOLETE_PYTHON_VARS, REMOVED_VARS};
    use std::collections::HashMap;

    fn env(pairs: &[&str]) -> HashMap<String, String> {
        pairs.iter().map(|k| ((*k).to_string(), "x".to_string())).collect()
    }

    #[test]
    fn the_names_of_the_old_python_product_are_found_in_one_list_with_the_removed_prototype_names() {
        // the ten the task names, one of the prototype's, one blank value
        let vars = env(&["CELERY_RESULT_BACKEND", "PORT", "USE_GIT_CLI", "DOWNLOAD_ASSETS", "CHECK_USFM", "CHECK_ALL_BOOKS_FOR_LANGUAGE", "USE_LOCALIZED_BOOK_NAME", "SHOW_TN_BOOK_INTRO", "LINK_RATHER_THAN_INCLUDE_TW_DEFINITIONS", "LOGGING_CONFIG_FILE_PATH", "DOC_DOCX_ENGINE"]);
        let found = leftover_vars(&vars);
        assert_eq!(found.len(), 11, "{found:?}");
        let mut blank = HashMap::new();
        blank.insert("FLOWER_PORT".to_string(), String::new());
        assert_eq!(leftover_vars(&blank), vec!["FLOWER_PORT"], "a blank leftover is still named");
        assert!(leftover_vars(&HashMap::new()).is_empty(), "nothing set: no warning at all");
    }

    #[test]
    fn celery_broker_url_is_a_leftover_and_the_queue_address_is_not() {
        assert_eq!(leftover_vars(&env(&["CELERY_BROKER_URL", "DOC_JOBD_REDIS_URL"])), vec!["CELERY_BROKER_URL"]);
        assert!(leftover_vars(&env(&["DOC_JOBD_REDIS_URL"])).is_empty());
    }

    #[test]
    fn names_the_platform_reads_or_compose_reads_are_never_called_obsolete() {
        let read = [
            "DATA_API_URL", "BACKEND_CORS_ORIGINS", "ASSET_CACHING_PERIOD", "ASSET_CACHING_ENABLED", "SEND_EMAIL", "SMTP_HOST", "SMTP_PORT", "SMTP_USER", "SMTP_PASSWORD", "FROM_EMAIL_ADDRESS",
            "EMAIL_SEND_SUBJECT", "USER_AGENT_STR", "X_REQUESTED_WITH_VALUE", "DATA_API_CACHE_TTL_SECONDS", "RESOURCE_ASSETS_DIR", "DOC_JOBD_REDIS_URL", "IMAGE_TAG", "DOC_RS_TAG",
            "API_HOST_PORT", "FILESERVER_HOST_PORT", "FRONTEND_HOST_PORT", "PUBLIC_BACKEND_API_URL", "PUBLIC_FILE_SERVER_URL", "PUBLIC_DOC_VERSION", "RUST_LOG", "DOC_L10N_APPROVAL",
        ];
        assert!(leftover_vars(&env(&read)).is_empty(), "{:?}", leftover_vars(&env(&read)));
        let mut all: Vec<&str> = REMOVED_VARS.iter().chain(OBSOLETE_PYTHON_VARS).copied().collect();
        let n = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), n, "a name is listed twice");
    }

    /// The list may not name a variable that some crate reads: the check is the source itself (a quoted name in any `src` file of the workspace but this one).
    #[test]
    fn no_crate_reads_a_name_the_list_calls_obsolete() {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            let Ok(rd) = std::fs::read_dir(dir) else { return };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("crates directory").to_path_buf();
        let mut files = Vec::new();
        for c in std::fs::read_dir(&crates).expect("crates directory").flatten() {
            walk(&c.path().join("src"), &mut files);
        }
        let this = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("main.rs");
        assert!(files.len() > 20, "the walk found the workspace's sources ({})", files.len());
        for f in files.iter().filter(|f| **f != this) {
            let text = std::fs::read_to_string(f).unwrap_or_default();
            for name in OBSOLETE_PYTHON_VARS {
                assert!(!text.contains(&format!("\"{name}\"")), "{} reads {name}, which the list calls obsolete", f.display());
            }
        }
    }
}
