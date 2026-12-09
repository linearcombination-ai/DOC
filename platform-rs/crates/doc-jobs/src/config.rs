//! Configuration of the job service, read from the environment once, at start. Every problem is collected and
//! reported together (a name, the bad value, what was expected), and the process exits 2 before it binds a
//! port or touches Redis: a typo does not become a runtime surprise at the first request.
//!
//! DOC's own variable names are kept where DOC has them (`CELERY_BROKER_URL` as the Redis URL fallback,
//! `ASSET_CACHING_PERIOD` in minutes, `SEND_EMAIL`, `SMTP_*`, `FROM_EMAIL_ADDRESS`, `EMAIL_SEND_SUBJECT`);
//! the new ones are `DOC_JOBD_*` and `DOC_REDIS_*`. `docs/RUNBOOK.md` lists them all with their defaults.

use std::collections::HashMap;
use std::path::PathBuf;
use std::str::FromStr;
use std::time::Duration;

use crate::core_stage::{CoreConfig, CoreMode};
use crate::email::{EmailConfig, SmtpTls};
use crate::html::Templates;
use crate::limits::Limits;
use crate::output::Dirs;
use crate::pdf::PdfConfig;
use crate::pipeline::{PipelineConfig, StageDeadlines};
use crate::redis_store::RedisOptions;
use crate::retry::Backoff;
use crate::runner::RunnerConfig;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    All,
    Api,
    Worker,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::All => "all",
            Role::Api => "api",
            Role::Worker => "worker",
        }
    }
    pub fn runs_worker(self) -> bool {
        matches!(self, Role::All | Role::Worker)
    }
    pub fn runs_api(self) -> bool {
        matches!(self, Role::All | Role::Api)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreKind {
    Redis,
    Memory,
}

#[derive(Clone, Debug)]
pub struct JobdConfig {
    pub role: Role,
    pub store: StoreKind,
    pub redis: RedisOptions,
    pub namespace: String,
    pub runner: RunnerConfig,
    pub pipeline: PipelineConfig,
    /// How often a process reports itself to the store (workers, API nodes); `3 x` this is the liveness window.
    pub beat_every: Duration,
    /// Output files older than `fresh_for + output_grace` are deleted by the janitor.
    pub output_grace: Duration,
    pub janitor_every: Duration,
    /// Where a worker-only process serves `/metrics` and `/health/status` (the API role serves them itself).
    pub ops_addr: Option<String>,
    /// Share clones between worker processes through the store's lock (default on; off is the test control).
    pub clone_lock: bool,
    /// `DOC_JOBD_KINDS`: the job kinds this worker claims (`None`: DOC's kinds, `docx` and `html`; the apps' kinds are served by naming them). A typo is a start-up error.
    pub kinds: Option<Vec<String>>,
}

#[derive(Debug, thiserror::Error)]
#[error("invalid configuration:\n  {}", .0.join("\n  "))]
pub struct JobdConfigError(pub Vec<String>);

struct Env<'a> {
    vars: &'a HashMap<String, String>,
    problems: Vec<String>,
}

impl Env<'_> {
    fn get(&self, name: &str) -> Option<&str> {
        self.vars.get(name).map(|v| v.trim()).filter(|v| !v.is_empty())
    }
    fn bad(&mut self, name: &str, v: &str, expected: &str) {
        self.problems.push(format!("{name}={v:?}: {expected}"));
    }
    /// A number in `lo..=hi`.
    fn num<T: FromStr + PartialOrd + std::fmt::Display + Copy>(&mut self, name: &str, default: T, lo: T, hi: T) -> T {
        match self.get(name).map(str::to_string) {
            None => default,
            Some(v) => match v.parse::<T>() {
                Ok(x) if x >= lo && x <= hi => x,
                Ok(_) => {
                    self.bad(name, &v, &format!("must be between {lo} and {hi}"));
                    default
                }
                Err(_) => {
                    self.bad(name, &v, "is not a number");
                    default
                }
            },
        }
    }
    fn ms(&mut self, name: &str, default: Duration, lo_ms: u64, hi_ms: u64) -> Duration {
        let d = u64::try_from(default.as_millis()).unwrap_or(u64::MAX);
        Duration::from_millis(self.num(name, d, lo_ms, hi_ms))
    }
    /// A comma list of job kinds, each one that a worker can serve.
    fn kinds(&mut self, name: &str) -> Option<Vec<String>> {
        let raw = self.get(name)?.to_string();
        let list = parse_kinds(&raw);
        match list {
            Ok(l) => Some(l),
            Err(why) => {
                self.bad(name, &raw, &why);
                None
            }
        }
    }
    fn flag(&mut self, name: &str, default: bool) -> bool {
        match self.get(name).map(str::to_string) {
            None => default,
            Some(v) => match v.to_ascii_lowercase().as_str() {
                "1" | "true" | "yes" | "on" => true,
                "0" | "false" | "no" | "off" => false,
                _ => {
                    self.bad(name, &v, "must be true or false");
                    default
                }
            },
        }
    }
    fn choice<'b>(&mut self, name: &str, default: &'b str, allowed: &[&'b str]) -> &'b str {
        match self.get(name).map(str::to_string) {
            None => default,
            Some(v) => match allowed.iter().find(|a| a.eq_ignore_ascii_case(&v)) {
                Some(a) => a,
                None => {
                    self.bad(name, &v, &format!("must be one of {}", allowed.join(", ")));
                    default
                }
            },
        }
    }
    fn existing_file(&mut self, name: &str) -> Option<PathBuf> {
        let v = self.get(name)?.to_string();
        let p = PathBuf::from(&v);
        if p.is_file() {
            Some(p)
        } else {
            self.bad(name, &v, "no such file");
            None
        }
    }
    /// A password given directly or through a file (the file keeps it out of the process list and the logs).
    fn secret(&mut self, name: &str) -> Option<String> {
        if let Some(path) = self.get(&format!("{name}_FILE")).map(str::to_string) {
            return match std::fs::read_to_string(&path) {
                Ok(s) => Some(s.trim_end_matches(['\n', '\r']).to_string()),
                Err(e) => {
                    self.bad(&format!("{name}_FILE"), &path, &format!("cannot be read: {e}"));
                    None
                }
            };
        }
        self.get(name).map(str::to_string)
    }
}

impl JobdConfig {
    pub fn from_vars(vars: &HashMap<String, String>) -> Result<JobdConfig, JobdConfigError> {
        let mut e = Env { vars, problems: Vec::new() };
        let role = match e.choice("DOC_JOBD_ROLE", "all", &["all", "api", "worker"]) {
            "api" => Role::Api,
            "worker" => Role::Worker,
            _ => Role::All,
        };
        let store = if e.choice("DOC_JOBD_STORE", "redis", &["redis", "memory"]) == "memory" { StoreKind::Memory } else { StoreKind::Redis };
        if store == StoreKind::Memory && role != Role::All {
            e.problems.push("DOC_JOBD_STORE=memory needs DOC_JOBD_ROLE=all: the API and the worker must share one process".into());
        }

        // Redis: URL, credentials, TLS
        let url = e.get("DOC_JOBD_REDIS_URL").or_else(|| e.get("CELERY_BROKER_URL")).unwrap_or("redis://127.0.0.1:6379/0").to_string();
        if !(url.starts_with("redis://") || url.starts_with("rediss://") || url.starts_with("redis+unix://") || url.starts_with("unix://")) {
            e.bad("DOC_JOBD_REDIS_URL", &crate::redis_store::redact(&url), "must start with redis:// or rediss://");
        }
        let ca_file = e.existing_file("DOC_REDIS_CA_FILE");
        if ca_file.is_some() && !url.starts_with("rediss://") {
            e.problems.push("DOC_REDIS_CA_FILE is set but the Redis URL is not rediss:// (no TLS would be used)".into());
        }
        let redis = RedisOptions { url, username: e.get("DOC_REDIS_USERNAME").map(str::to_string), password: e.secret("DOC_REDIS_PASSWORD"), ca_file };
        let namespace = e.get("DOC_JOBD_NAMESPACE").unwrap_or("docjobs").to_string();
        if !namespace.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)) {
            e.bad("DOC_JOBD_NAMESPACE", &namespace, "letters, digits, '-' and '_' only");
        }

        // runner
        let worker_id = e.get("DOC_JOBD_WORKER_ID").map(str::to_string).unwrap_or_else(fresh_worker_id);
        let mut r = RunnerConfig::production(&worker_id);
        r.concurrency = e.num("DOC_JOBD_CONCURRENCY", r.concurrency, 1, 256);
        r.lease_ttl = e.ms("DOC_JOBD_LEASE_TTL_MS", r.lease_ttl, 300, 3_600_000);
        r.claim_block = e.ms("DOC_JOBD_CLAIM_BLOCK_MS", r.claim_block, 50, 60_000);
        r.promote_every = e.ms("DOC_JOBD_PROMOTE_EVERY_MS", r.promote_every, 50, 60_000);
        r.reap_every = e.ms("DOC_JOBD_REAP_EVERY_MS", r.reap_every, 50, 600_000);
        r.max_attempts = e.num("DOC_JOBD_MAX_ATTEMPTS", r.max_attempts, 1, 100);
        r.backoff = Backoff {
            base: e.ms("DOC_JOBD_BACKOFF_BASE_MS", r.backoff.base, 1, 3_600_000),
            cap: e.ms("DOC_JOBD_BACKOFF_CAP_MS", r.backoff.cap, 1, 86_400_000),
            floor: e.ms("DOC_JOBD_BACKOFF_FLOOR_MS", r.backoff.floor, 0, 600_000),
        };
        if r.backoff.cap < r.backoff.base {
            e.problems.push("DOC_JOBD_BACKOFF_CAP_MS must not be smaller than DOC_JOBD_BACKOFF_BASE_MS".into());
        }
        r.job_ceiling = e.ms("DOC_JOBD_JOB_CEILING_MS", r.job_ceiling, 1_000, 86_400_000);
        r.drain_deadline = e.ms("DOC_JOBD_DRAIN_DEADLINE_MS", r.drain_deadline, 0, 3_600_000);
        if r.reap_every >= r.lease_ttl {
            e.problems.push("DOC_JOBD_REAP_EVERY_MS must be shorter than DOC_JOBD_LEASE_TTL_MS (or a dead worker's job waits two lease periods)".into());
        }

        // pipeline
        let output = PathBuf::from(e.get("DOC_JOBD_OUTPUT_DIR").unwrap_or("document_output_rs"));
        if output.exists() && !output.is_dir() {
            e.bad("DOC_JOBD_OUTPUT_DIR", &output.display().to_string(), "exists and is not a directory");
        } else if let Err(err) = std::fs::create_dir_all(&output) {
            e.bad("DOC_JOBD_OUTPUT_DIR", &output.display().to_string(), &format!("cannot be created: {err}"));
        }
        // ASSET_CACHING_PERIOD is in minutes in DOC's .env. ASSET_CACHING_ENABLED is DOC's switch (`config.py`: "prod will set via env var"): `false` is a period of 0, which
        // reuses nothing (a document is never "younger than" zero); `true` or unset keeps the period. A blank value is unset, like every other variable.
        let period_min: u64 = e.num("ASSET_CACHING_PERIOD", 30, 0, 100_000);
        let period_min = if e.flag("ASSET_CACHING_ENABLED", true) { period_min } else { 0 };
        let mut stages = StageDeadlines::production();
        stages.locate = e.ms("DOC_JOBD_STAGE_LOCATE_MS", stages.locate, 100, 86_400_000);
        stages.provision = e.ms("DOC_JOBD_STAGE_PROVISION_MS", stages.provision, 100, 86_400_000);
        stages.parse = e.ms("DOC_JOBD_STAGE_PARSE_MS", stages.parse, 100, 86_400_000);
        stages.assemble = e.ms("DOC_JOBD_STAGE_ASSEMBLE_MS", stages.assemble, 100, 86_400_000);
        let here = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_default();
        let core_mode = if e.choice("DOC_CORE_MODE", "child", &["child", "inline"]) == "inline" { CoreMode::Inline } else { CoreMode::Child };
        let mut core = CoreConfig::production();
        core.mode = core_mode;
        core.deadline = e.ms("DOC_JOBD_CORE_DEADLINE_MS", core.deadline, 100, 86_400_000);
        core.env = vars.iter().filter(|(k, _)| k.starts_with("DOC_CORE_FAULT")).map(|(k, v)| (k.clone(), v.clone())).collect();
        let templates = Templates::new(PathBuf::from(e.get("DOC_TEMPLATES_DIR").map(str::to_string).unwrap_or_else(|| here.join("../../../backend/templates/html").display().to_string())));
        if role.runs_worker() {
            if let Err(m) = templates.check() {
                e.problems.push(format!("DOC_TEMPLATES_DIR: {m}"));
            }
        }
        let mut limits = Limits::production();
        limits.max_body_bytes = e.num("DOC_JOBD_MAX_BODY_BYTES", limits.max_body_bytes, 1024, 64 * 1024 * 1024);
        limits.max_resources = e.num("DOC_JOBD_MAX_RESOURCES", limits.max_resources, 1, 10_000);
        limits.min_free_bytes = e.num::<u64>("DOC_JOBD_MIN_FREE_MB", 512, 0, 1_000_000_000) * 1024 * 1024;

        // email: DOC's own variable names
        let smtp_tls = match e.choice("SMTP_TLS", "starttls", &["none", "starttls", "tls"]) {
            "none" => SmtpTls::None,
            "tls" => SmtpTls::Implicit,
            _ => SmtpTls::StartTls,
        };
        let enabled = e.flag("SEND_EMAIL", false);
        let from = e.get("FROM_EMAIL_ADDRESS").unwrap_or("foo@example.com").to_string();
        let password = e.secret("SMTP_PASSWORD");
        let email = EmailConfig {
            enabled,
            host: e.get("SMTP_HOST").unwrap_or("localhost").to_string(),
            port: e.num("SMTP_PORT", 587u16, 1, 65_535),
            tls: smtp_tls,
            username: smtp_login(e.get("SMTP_USER"), password.is_some(), &from),
            password,
            from,
            subject: e.get("EMAIL_SEND_SUBJECT").unwrap_or("Your document").to_string(),
            ca_file: e.existing_file("SMTP_CA_FILE"),
            timeout: e.ms("DOC_JOBD_SMTP_TIMEOUT_MS", Duration::from_secs(30), 100, 600_000),
            body_template: None,
            record_ttl: Duration::from_secs(7 * 24 * 3600),
        };
        if enabled && email.username.is_some() != email.password.is_some() {
            e.problems.push("SMTP_USER and SMTP_PASSWORD must be set together".into());
        }
        if enabled && email.username.is_some() && smtp_tls == SmtpTls::None {
            e.problems.push("SMTP credentials are set but SMTP_TLS=none: they would be sent in clear".into());
        }
        let email_body_template = templates_text_email(&templates);
        // PDF: off unless an engine is named; an engine that cannot run is a start-up error, not a surprise at the first request. The shell writes the HTML
        // and runs Prince, or WeasyPrint's command line (the non-Prince engine), itself.
        let engine = e.choice("DOC_PDF_ENGINE", "none", &["none", "weasyprint", "prince", "auto"]).to_string();
        let pdf_deadline = e.ms("DOC_PDF_DEADLINE_MS", Duration::from_secs(600), 1000, 86_400_000);
        let prince_bin = PathBuf::from(e.get("DOC_PRINCE_BIN").unwrap_or("prince"));
        let weasyprint_bin = PathBuf::from(e.get("DOC_WEASYPRINT_BIN").unwrap_or("weasyprint"));
        let pdf = if engine == "none" {
            None
        } else {
            let c = PdfConfig { engine, deadline: pdf_deadline, prince_bin, weasyprint_bin };
            if role.runs_worker() {
                match crate::pdf::probe(&c) {
                    Ok(note) if !note.is_empty() => tracing::info!(engine = %c.engine, "PDF engines: {note}"),
                    Ok(_) => {}
                    Err(m) => e.problems.push(format!("DOC_PDF_ENGINE={}: {m}", c.engine)),
                }
            }
            Some(c)
        };

        let pipeline = PipelineConfig {
            dirs: Dirs::new(output),
            fresh_for: Duration::from_secs(period_min * 60),
            stages,
            structure: e.choice("DOC_JOBD_STRUCTURE", "proposed_look", &["proposed_look", "as_built"]).to_string(),
            pdf_look: e.choice("DOC_PDF_LOOK", "docx", &["docx", "doc"]).to_string(),
            dump_parts: e.get("DOC_JOBD_DUMP_PARTS").is_some(),
            // the links of the notes of Translation Notes (a reference to another note, a Translation Words link in a note): working links where the target is in the
            // document, plain text and a finding where it is not (captain, 2026-12-08); `false`: plain text everywhere. A deployment setting, no switch of the page
            xref_links: e.flag("DOC_XREF_LINKS", true),
            core,
            templates,
            limits,
            email: Some(email),
            email_body_template,
            pdf,
            // test hook: a fixed time (seconds since the epoch) for the "generated on" time and the copyright year; unset in production
            labeler: doc_l10n::Labeler::shipped(),
            // the findings setting (captain, 2026-12-08): on by default for the demo; `off` writes no findings file and no note in any document
            findings: e.flag("DOC_FINDINGS", true),
            clock: match e.get("DOC_JOBD_FIXED_CLOCK_UNIX").map(str::parse::<u64>) {
                Some(Ok(secs)) => crate::clock::Clock::fixed(secs),
                Some(Err(_)) => {
                    e.problems.push("DOC_JOBD_FIXED_CLOCK_UNIX must be a whole number of seconds since the epoch".into());
                    crate::clock::Clock::system()
                }
                None => crate::clock::Clock::system(),
            },
        };
        let beat_every = e.ms("DOC_JOBD_BEAT_EVERY_MS", Duration::from_secs(5), 100, 600_000);
        let output_grace = e.ms("DOC_JOBD_OUTPUT_GRACE_MS", Duration::from_secs(30 * 60), 0, 30 * 86_400_000);
        let janitor_every = e.ms("DOC_JOBD_JANITOR_EVERY_MS", Duration::from_secs(300), 100, 86_400_000);
        let ops_addr = e.get("DOC_JOBD_OPS_ADDR").map(str::to_string);
        let clone_lock = e.flag("DOC_JOBD_CLONE_LOCK", true);
        let kinds = e.kinds("DOC_JOBD_KINDS");
        if e.problems.is_empty() {
            Ok(JobdConfig { role, store, redis, namespace, runner: r, pipeline, beat_every, output_grace, janitor_every, ops_addr, clone_lock, kinds })
        } else {
            Err(JobdConfigError(e.problems))
        }
    }
}

/// The SMTP login name. DOC's Python logs in with `FROM_EMAIL_ADDRESS` as the user name and `SMTP_PASSWORD` as the password (`email_utils.py`: `login(sender, password)`;
/// it has no `SMTP_USER`), so a deployment that sets those two keeps working: with a password and no `SMTP_USER` the sender is the login. `SMTP_USER` stays the override
/// (a server whose login is not the sender's address). No password: no login at all, as before.
fn smtp_login(user: Option<&str>, has_password: bool, from: &str) -> Option<String> {
    match user {
        Some(u) => Some(u.to_string()),
        None if has_password => Some(from.to_string()),
        None => None,
    }
}

fn templates_text_email(t: &Templates) -> Option<PathBuf> {
    t.dir().parent().map(|p| p.join("text").join("email.txt")).filter(|p| p.is_file())
}

/// A worker id that is unique to this start of the process: `w<pid>-<start token>`. The process id alone is not enough: in a container the
/// service runs under an init process and gets the same pid on every restart, so a restarted worker had the id of its dead predecessor, and
/// the reaper (which skips deliveries held by the calling worker's own id while their job is `running`) never took the dead one's job back
/// (found by the container operations run: a job in flight when the worker crashed stayed in "Locating assets" for good).
pub fn fresh_worker_id() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static SEQ: AtomicU32 = AtomicU32::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let token = (nanos as u64) ^ (u64::from(SEQ.fetch_add(1, Ordering::Relaxed)) << 40) ^ (nanos >> 64) as u64;
    format!("w{}-{:08x}", std::process::id(), token & 0xffff_ffff)
}

#[cfg(test)]
mod worker_id_tests {
    use super::fresh_worker_id;

    #[test]
    fn two_starts_with_the_same_pid_get_different_ids() {
        let (a, b) = (fresh_worker_id(), fresh_worker_id());
        assert_ne!(a, b);
        assert!(a.starts_with(&format!("w{}-", std::process::id())));
    }
}

/// `docx,html` or `stet.docx, passages.docx`: the kinds named, without repeats; an unknown or empty name is an error that lists the known ones.
pub fn parse_kinds(raw: &str) -> Result<Vec<String>, String> {
    let known: Vec<&str> = crate::redis_store::DOC_KINDS.iter().chain(crate::redis_store::APP_KINDS.iter()).copied().collect();
    let mut out: Vec<String> = Vec::new();
    for part in raw.split(',').map(str::trim) {
        if !known.contains(&part) {
            return Err(format!("{part:?} is not a job kind a worker serves (known: {})", known.join(", ")));
        }
        if !out.iter().any(|k| k == part) {
            out.push(part.to_string());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod kinds_tests {
    use super::parse_kinds;

    #[test]
    fn kinds_are_a_comma_list_of_known_names() {
        assert_eq!(parse_kinds("docx, html,docx"), Ok(vec!["docx".to_string(), "html".to_string()]));
        assert_eq!(parse_kinds("stet.docx,passages.docx"), Ok(vec!["stet.docx".to_string(), "passages.docx".to_string()]));
        assert!(parse_kinds("stet.doc").is_err_and(|e| e.contains("known: docx, html, stet.docx, passages.docx")));
        assert!(parse_kinds("docx,").is_err(), "an empty name is a typo");
    }
}

#[cfg(test)]
mod findings_setting_tests {
    use super::Env;
    use std::collections::HashMap;

    fn read(value: Option<&str>) -> (bool, Vec<String>) {
        let vars: HashMap<String, String> = value.map(|v| ("DOC_FINDINGS".to_string(), v.to_string())).into_iter().collect();
        let mut e = Env { vars: &vars, problems: Vec::new() };
        let on = e.flag("DOC_FINDINGS", true);
        (on, e.problems)
    }

    #[test]
    fn the_findings_setting_is_on_by_default_off_only_when_it_says_so_and_a_typo_is_a_start_up_error() {
        for v in [None, Some(""), Some("on"), Some("ON"), Some("true"), Some("1"), Some("yes")] {
            assert_eq!(read(v), (true, Vec::new()), "{v:?}");
        }
        for v in ["off", "OFF", "false", "0", "no"] {
            assert_eq!(read(Some(v)), (false, Vec::new()), "{v}");
        }
        let (on, problems) = read(Some("of"));
        assert!(on, "a wrong value does not turn the findings off silently: the process refuses to start");
        assert_eq!(problems.len(), 1);
        assert!(problems[0].starts_with("DOC_FINDINGS=\"of\""), "{problems:?}");
    }
}

/// The settings DOC's Python deployment already supplies as environment variables, read the way the Python read them (task `doc-rs-env-vars-fixes`).
#[cfg(test)]
mod python_deployment_names_tests {
    use super::{smtp_login, JobdConfig};
    use std::collections::HashMap;
    use std::time::Duration;

    /// The API role needs no templates and no PDF engine, so the whole configuration can be read in a unit test; the output directory is made under the temp directory.
    fn read(extra: &[(&str, &str)]) -> Result<JobdConfig, Vec<String>> {
        let out = std::env::temp_dir().join(format!("doc-jobs-config-test-{}", std::process::id()));
        let mut vars: HashMap<String, String> = HashMap::new();
        vars.insert("DOC_JOBD_ROLE".into(), "api".into());
        vars.insert("DOC_JOBD_OUTPUT_DIR".into(), out.display().to_string());
        for (k, v) in extra {
            vars.insert((*k).to_string(), (*v).to_string());
        }
        JobdConfig::from_vars(&vars).map_err(|e| e.0)
    }

    fn email_of(extra: &[(&str, &str)]) -> (Option<String>, Option<String>) {
        let cfg = read(extra).unwrap_or_else(|p| panic!("{p:?}"));
        let e = cfg.pipeline.email.expect("the email section is always built");
        (e.username, e.password)
    }

    #[test]
    fn a_password_and_no_smtp_user_logs_in_as_the_sender_like_the_python() {
        // the old deployment's three names: the worker must start and log in as FROM_EMAIL_ADDRESS
        let old = [("SEND_EMAIL", "true"), ("FROM_EMAIL_ADDRESS", "docs@example.org"), ("SMTP_PASSWORD", "not-a-real-password"), ("SMTP_HOST", "smtp.example.org")];
        assert_eq!(email_of(&old), (Some("docs@example.org".to_string()), Some("not-a-real-password".to_string())));
        // a blank SMTP_USER is unset, as every blank variable is (compose passes SMTP_USER as an empty string when the host has none)
        let blank_user: Vec<(&str, &str)> = old.iter().copied().chain([("SMTP_USER", "  ")]).collect();
        assert_eq!(email_of(&blank_user).0.as_deref(), Some("docs@example.org"));
        // the default sender is the login too, exactly as the Python's default address is
        assert_eq!(email_of(&[("SEND_EMAIL", "true"), ("SMTP_PASSWORD", "x")]).0.as_deref(), Some("foo@example.com"));
    }

    #[test]
    fn smtp_user_stays_the_override_and_no_password_means_no_login() {
        let both = [("SEND_EMAIL", "true"), ("FROM_EMAIL_ADDRESS", "docs@example.org"), ("SMTP_USER", "apikey"), ("SMTP_PASSWORD", "x")];
        assert_eq!(email_of(&both).0.as_deref(), Some("apikey"));
        assert_eq!(email_of(&[("SEND_EMAIL", "true"), ("FROM_EMAIL_ADDRESS", "docs@example.org")]), (None, None), "no password: no login");
        // an SMTP_USER without any password is still a start-up error, as before
        let err = read(&[("SEND_EMAIL", "true"), ("SMTP_USER", "apikey")]).expect_err("user without password");
        assert!(err.iter().any(|p| p.contains("SMTP_USER and SMTP_PASSWORD must be set together")), "{err:?}");
        // credentials over an unencrypted connection are refused for the derived login too (Python always used STARTTLS)
        let err = read(&[("SEND_EMAIL", "true"), ("SMTP_PASSWORD", "x"), ("SMTP_TLS", "none")]).expect_err("clear text");
        assert!(err.iter().any(|p| p.contains("SMTP_TLS=none")), "{err:?}");
    }

    #[test]
    fn the_login_rule_in_one_place() {
        assert_eq!(smtp_login(Some("u"), true, "a@b"), Some("u".into()));
        assert_eq!(smtp_login(Some("u"), false, "a@b"), Some("u".into()));
        assert_eq!(smtp_login(None, true, "a@b"), Some("a@b".into()));
        assert_eq!(smtp_login(None, false, "a@b"), None);
    }

    #[test]
    fn asset_caching_enabled_false_is_a_period_of_zero_true_or_unset_keeps_the_period() {
        let fresh = |extra: &[(&str, &str)]| read(extra).unwrap_or_else(|p| panic!("{p:?}")).pipeline.fresh_for;
        assert_eq!(fresh(&[]), Duration::from_secs(30 * 60), "unset: the default period");
        assert_eq!(fresh(&[("ASSET_CACHING_PERIOD", "45")]), Duration::from_secs(45 * 60));
        for on in ["true", "True", "1", "yes", "on", ""] {
            assert_eq!(fresh(&[("ASSET_CACHING_ENABLED", on), ("ASSET_CACHING_PERIOD", "45")]), Duration::from_secs(45 * 60), "{on:?}");
        }
        for off in ["false", "False", "FALSE", "0", "no", "off"] {
            assert_eq!(fresh(&[("ASSET_CACHING_ENABLED", off), ("ASSET_CACHING_PERIOD", "45")]), Duration::ZERO, "{off:?}");
        }
        // a value that is neither is a start-up error that names the variable, not a silent default
        let err = read(&[("ASSET_CACHING_ENABLED", "maybe")]).expect_err("typo");
        assert!(err.iter().any(|p| p.starts_with("ASSET_CACHING_ENABLED=\"maybe\"")), "{err:?}");
    }
}
