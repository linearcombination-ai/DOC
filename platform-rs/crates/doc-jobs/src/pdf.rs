//! PDF output. Two paths to the same engines:
//!
//! * **direct** (the default): the shell makes the PDF's HTML itself (`doc-look`: the docx's style table as CSS, the front matter, the running header and
//!   footer, around the core's proposed-look parts) and runs the engine as a command: Prince (`prince <html> -o <pdf>`), or WeasyPrint's command line
//!   (`weasyprint <html> <pdf>`) as the fallback. No Python is involved. The engine is a child in its own process group with a deadline and a cancel
//!   signal, killed whole and reaped, its output validated before placement, like the docx worker. When Prince was asked for and is missing or fails,
//!   WeasyPrint makes the PDF and the caller records a typed finding (`pdf_engine_fallback`).
//! * **python** (rollback, `DOC_PDF_PATH=python`): `python/pdf_worker.py` takes the HTML (or the parts, for the docx's look) and writes the PDF with WeasyPrint
//!   or Prince, locally or through the Python service (`DOC_PYWORKER_URL`).
//!
//! Prince is a licensed engine whose terms are the captain's call (non-commercial: its notice is on the first page).

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use nix::sys::signal::{killpg, Signal};
use nix::unistd::Pid;
use serde::Serialize;
use serde_json::Value;
use tokio::process::Command;
use tracing::{info, warn};

use crate::model::JobError;
use crate::runner::JobCtx;
use crate::seam::{read_capped, relay_worker_log, tail, GroupGuard};

/// How the PDF is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PdfPath {
    /// The shell writes the HTML and runs the engine command itself.
    Direct,
    /// `python/pdf_worker.py` (locally, or through the Python service): the rollback path.
    Python,
}

#[derive(Clone, Debug)]
pub struct PdfConfig {
    pub path: PdfPath,
    /// The interpreter that can `import weasyprint` (DOC's venv); may differ from the docx interpreter. Python path only.
    pub python: PathBuf,
    pub script: PathBuf,
    /// `prince`, `weasyprint`, `auto` (the request's `use_prince` picks: Prince, else WeasyPrint) or `remote` (`auto` through the Python service).
    pub engine: String,
    pub deadline: Duration,
    pub env: Vec<(String, String)>,
    /// The commands of the direct path (`DOC_PRINCE_BIN`, `DOC_WEASYPRINT_BIN`).
    pub prince_bin: PathBuf,
    pub weasyprint_bin: PathBuf,
}

impl PdfConfig {
    /// The engine for a request: the configured one, or for `auto` and `remote` the one the request asks for.
    pub fn engine_for(&self, use_prince: bool) -> &'static str {
        match self.engine.as_str() {
            "prince" => "prince",
            "weasyprint" => "weasyprint",
            _ => {
                if use_prince {
                    "prince"
                } else {
                    "weasyprint"
                }
            }
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PdfJob {
    pub version: u32,
    pub job_id: String,
    pub request_id: String,
    pub input_html: PathBuf,
    pub output_path: PathBuf,
    pub engine: String,
    /// The JSON file (`parts`, `book_name`, `title1`, `title2`) the PDF in the docx's look is made from; absent: render `input_html` as it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub look_parts: Option<PathBuf>,
}

/// At start: can the engine be used at all? An error is a configuration problem, not a runtime surprise. Ok carries a line for the log.
pub fn probe(cfg: &PdfConfig) -> Result<String, String> {
    if cfg.path == PdfPath::Direct {
        let prince = command_works(&cfg.prince_bin, "--version");
        let weasy = command_works(&cfg.weasyprint_bin, "--version");
        let note = format!("prince: {}, weasyprint: {}", if prince { "available" } else { "missing" }, if weasy { "available" } else { "missing" });
        return match cfg.engine.as_str() {
            "weasyprint" if !weasy => Err(format!("the weasyprint command {} cannot be run (DOC_WEASYPRINT_BIN)", cfg.weasyprint_bin.display())),
            _ if !prince && !weasy => Err(format!("neither {} nor {} can be run (DOC_PRINCE_BIN, DOC_WEASYPRINT_BIN)", cfg.prince_bin.display(), cfg.weasyprint_bin.display())),
            _ => Ok(note),
        };
    }
    let out = match cfg.engine.as_str() {
        "weasyprint" => std::process::Command::new(&cfg.python).args(["-I", "-c", "import weasyprint"]).output(),
        "prince" | "auto" => std::process::Command::new(&cfg.prince_bin).arg("--version").output(),
        other => return Err(format!("unknown PDF engine {other:?}")),
    };
    match out {
        Ok(o) if o.status.success() => Ok(String::new()),
        Ok(o) => Err(format!("the {} engine is not usable: {}", cfg.engine, String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or(""))),
        Err(e) => Err(format!("cannot run the {} engine check: {e}", cfg.engine)),
    }
}

fn command_works(bin: &Path, arg: &str) -> bool {
    std::process::Command::new(bin).arg(arg).stdin(Stdio::null()).output().map(|o| o.status.success()).unwrap_or(false)
}

pub async fn validate_pdf_file(path: &Path) -> Result<(), JobError> {
    let data = tokio::fs::read(path).await.map_err(|e| JobError::transient("pdf_output_missing", format!("{}: {e}", path.display())))?;
    let end = &data[data.len().saturating_sub(1024)..];
    if data.len() < 200 || !data.starts_with(b"%PDF-") || !end.windows(5).any(|w| w == b"%%EOF") {
        return Err(JobError::transient("pdf_output_invalid", format!("{} is not a complete PDF ({} bytes)", path.display(), data.len())));
    }
    Ok(())
}

pub struct PdfReport {
    pub pid: u32,
    pub wall: Duration,
    pub bytes: u64,
}

/// What the direct path did: the engine that made the PDF, and why Prince was not it when it was asked for.
pub struct DirectReport {
    pub report: PdfReport,
    pub engine: &'static str,
    pub fallback: Option<String>,
}

/// Why one engine run did not give a PDF.
enum EngineErr {
    /// The command is not installed (or not executable).
    Missing(String),
    /// Ran and failed, hung or died: transient for the caller; Prince's failure is WeasyPrint's cue.
    Failed(JobError),
    /// The job was cancelled: nothing falls back.
    Cancelled(JobError),
}

/// One engine command on `html`, writing `out`: its own process group, killed whole and reaped at the deadline, at a cancel, or when the future is dropped.
async fn run_engine(bin: &Path, name: &'static str, args: &[&std::ffi::OsStr], out: &Path, request_id: &str, deadline: Duration, ctx: Option<&JobCtx>) -> Result<PdfReport, EngineErr> {
    let _ = tokio::fs::remove_file(out).await;
    let mut cmd = Command::new(bin);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).kill_on_drop(true).process_group(0);
    let started = Instant::now();
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound || e.kind() == std::io::ErrorKind::PermissionDenied => return Err(EngineErr::Missing(format!("the {name} command {} cannot be run: {e}", bin.display()))),
        Err(e) => return Err(EngineErr::Failed(JobError::transient("pdf_engine_spawn", format!("{name}: {}: {e}", bin.display())))),
    };
    let pid = child.id().unwrap_or(0);
    let mut guard = GroupGuard { pgid: i32::try_from(pid).ok().filter(|p| *p > 0) };
    let e = child.stderr.take().map(|s| tokio::spawn(read_capped(s, 64 * 1024)));
    let cancelled = async {
        match ctx {
            Some(c) => c.cancelled().await,
            None => std::future::pending::<()>().await,
        }
    };
    let waited = tokio::select! {
        r = tokio::time::timeout(deadline, child.wait()) => match r {
            Ok(Ok(s)) => Ok(s),
            Ok(Err(err)) => Err(EngineErr::Failed(JobError::transient("pdf_engine_wait", err.to_string()))),
            Err(_) => Err(EngineErr::Failed(JobError::transient("pdf_engine_timeout", format!("{name} (pid {pid}) did not finish in {} s and was killed", deadline.as_secs())))),
        },
        _ = cancelled => Err(EngineErr::Cancelled(JobError::transient("pdf_engine_cancelled", format!("the job was cancelled; {name} (pid {pid}) killed")))),
    };
    let status = match waited {
        Ok(s) => {
            guard.disarm();
            s
        }
        Err(err) => {
            guard.kill();
            let _ = child.wait().await;
            warn!(pid, engine = name, "PDF engine killed (process group)");
            return Err(err);
        }
    };
    // a grandchild the engine left behind goes with the group
    let _ = killpg(Pid::from_raw(i32::try_from(pid).unwrap_or(0)), Signal::SIGKILL);
    let stderr = match e {
        Some(h) => h.await.unwrap_or_default(),
        None => Vec::new(),
    };
    log_engine_stderr(&stderr, name, request_id);
    match status.code() {
        Some(0) => {}
        Some(c) => return Err(EngineErr::Failed(JobError::transient("pdf_engine_failed", format!("{name} exited {c}: {}", tail(&stderr))))),
        None => return Err(EngineErr::Failed(JobError::transient("pdf_engine_crashed", format!("{name} (pid {pid}) died from a signal: {}", tail(&stderr))))),
    }
    validate_pdf_file(out).await.map_err(EngineErr::Failed)?;
    let wall = started.elapsed();
    let bytes = tokio::fs::metadata(out).await.map(|m| m.len()).unwrap_or(0);
    info!(pid, wall_ms = wall.as_millis() as u64, engine = name, bytes, "pdf engine finished");
    Ok(PdfReport { pid, wall, bytes })
}

/// The engine's own messages (Prince and WeasyPrint print warnings about CSS they do not know): the first lines, not thousands.
fn log_engine_stderr(stderr: &[u8], engine: &str, request_id: &str) {
    let text = String::from_utf8_lossy(stderr);
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    for l in lines.iter().take(10) {
        info!(target: "pdf_engine", request_id, engine, "{l}");
    }
    if lines.len() > 10 {
        info!(target: "pdf_engine", request_id, engine, "... and {} more lines of engine output", lines.len() - 10);
    }
}

fn reason(e: &JobError) -> String {
    match e {
        JobError::Transient { code, message } | JobError::Permanent { code, message } => format!("{code}: {message}"),
    }
}

/// The direct path: `html` to the PDF `out` with the engine the request asks for. Prince asked for and missing or failing: WeasyPrint's command line makes
/// the PDF and the reason comes back for the caller's finding. Neither installed: a permanent `pdf_unavailable` (a retry cannot help).
pub async fn run_pdf_direct(cfg: &PdfConfig, requested: &str, html: &Path, out: &Path, request_id: &str, ctx: Option<&JobCtx>) -> Result<DirectReport, JobError> {
    let mut fallback: Option<String> = None;
    if requested == "prince" {
        match run_engine(&cfg.prince_bin, "prince", &[html.as_os_str(), "-o".as_ref(), out.as_os_str()], out, request_id, cfg.deadline, ctx).await {
            Ok(report) => return Ok(DirectReport { report, engine: "prince", fallback: None }),
            Err(EngineErr::Cancelled(e)) => return Err(e),
            Err(EngineErr::Missing(why)) => fallback = Some(why),
            Err(EngineErr::Failed(e)) => fallback = Some(reason(&e)),
        }
        warn!(request_id, reason = fallback.as_deref().unwrap_or(""), "Prince could not make the PDF: falling back to WeasyPrint");
    }
    match run_engine(&cfg.weasyprint_bin, "weasyprint", &[html.as_os_str(), out.as_os_str()], out, request_id, cfg.deadline, ctx).await {
        Ok(report) => Ok(DirectReport { report, engine: "weasyprint", fallback }),
        Err(EngineErr::Cancelled(e) | EngineErr::Failed(e)) => Err(e),
        Err(EngineErr::Missing(why)) => match fallback {
            Some(prince) => Err(JobError::permanent("pdf_unavailable", format!("no PDF engine could be used: {prince}; and {why}"))),
            None => Err(JobError::permanent("pdf_unavailable", why)),
        },
    }
}

pub async fn run_pdf_worker(cfg: &PdfConfig, job: &PdfJob, job_file: &Path, ctx: Option<&JobCtx>) -> Result<PdfReport, JobError> {
    let bytes = serde_json::to_vec(job).map_err(|e| JobError::permanent("pdf_job_encode", e.to_string()))?;
    tokio::fs::write(job_file, &bytes).await.map_err(|e| JobError::transient("scratch_io", format!("{}: {e}", job_file.display())))?;
    let mut cmd = Command::new(&cfg.python);
    cmd.arg("-I").arg(&cfg.script).arg("--job").arg(job_file);
    for (k, v) in &cfg.env {
        cmd.env(k, v);
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true).process_group(0);
    let started = Instant::now();
    let mut child = cmd.spawn().map_err(|e| JobError::transient("pdf_worker_spawn", format!("{}: {e}", cfg.python.display())))?;
    let pid = child.id().unwrap_or(0);
    let mut guard = GroupGuard { pgid: i32::try_from(pid).ok().filter(|p| *p > 0) };
    let out = child.stdout.take().map(|s| tokio::spawn(read_capped(s, 64 * 1024)));
    let err = child.stderr.take().map(|s| tokio::spawn(read_capped(s, 64 * 1024)));
    let cancelled = async {
        match ctx {
            Some(c) => c.cancelled().await,
            None => std::future::pending::<()>().await,
        }
    };
    let status = tokio::select! {
        r = tokio::time::timeout(cfg.deadline, child.wait()) => match r {
            Ok(Ok(s)) => Ok(s),
            Ok(Err(e)) => Err(JobError::transient("pdf_worker_wait", e.to_string())),
            Err(_) => Err(JobError::transient("pdf_worker_timeout", format!("the PDF worker (pid {pid}) did not finish in {} s and was killed", cfg.deadline.as_secs()))),
        },
        _ = cancelled => Err(JobError::transient("pdf_worker_cancelled", format!("the job was cancelled; PDF worker (pid {pid}) killed"))),
    };
    let status = match status {
        Ok(s) => {
            guard.disarm();
            s
        }
        Err(e) => {
            guard.kill();
            let _ = child.wait().await;
            warn!(pid, error = %e, "PDF worker killed (process group)");
            return Err(e);
        }
    };
    let _ = killpg(Pid::from_raw(i32::try_from(pid).unwrap_or(0)), Signal::SIGKILL);
    let stdout = match out {
        Some(h) => h.await.unwrap_or_default(),
        None => Vec::new(),
    };
    let stderr = match err {
        Some(h) => h.await.unwrap_or_default(),
        None => Vec::new(),
    };
    relay_worker_log(&stderr, &job.request_id);
    match status.code() {
        Some(0) => {}
        Some(2) => return Err(JobError::permanent("pdf_input_rejected", format!("the PDF worker rejected the job: {}", tail(&stderr)))),
        Some(c) => return Err(JobError::transient("pdf_worker_failed", format!("the PDF worker exited {c}: {}", tail(&stderr)))),
        None => return Err(JobError::transient("pdf_worker_crashed", format!("the PDF worker (pid {pid}) died from a signal: {}", tail(&stderr)))),
    }
    let line = String::from_utf8_lossy(&stdout).lines().rev().find(|l| l.trim_start().starts_with('{')).map(str::to_string).unwrap_or_default();
    let v: Value = serde_json::from_str(&line).map_err(|e| JobError::transient("pdf_worker_protocol", format!("no JSON answer ({e}): {}", tail(&stdout))))?;
    validate_pdf_file(&job.output_path).await?;
    let wall = started.elapsed();
    info!(pid, wall_ms = wall.as_millis() as u64, engine = %job.engine, worker_ms = v.get("worker_ms").and_then(serde_json::Value::as_f64).unwrap_or(0.0), "pdf worker finished");
    Ok(PdfReport { pid, wall, bytes: v.get("bytes").and_then(serde_json::Value::as_u64).unwrap_or(0) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A fake engine: a shell script (`$1` is the HTML, the output is the last argument).
    fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    /// Writes a minimal valid PDF to the last argument.
    const WRITE_PDF: &str = r#"for a; do out="$a"; done; { printf '%%PDF-1.4\n'; head -c 400 /dev/zero | tr '\0' 'x'; printf '\n%%%%EOF\n'; } > "$out""#;

    fn cfg(prince: PathBuf, weasy: PathBuf, engine: &str, deadline: Duration) -> PdfConfig {
        PdfConfig { path: PdfPath::Direct, python: PathBuf::from("python3"), script: PathBuf::from("pdf_worker.py"), engine: engine.into(), deadline, env: Vec::new(), prince_bin: prince, weasyprint_bin: weasy }
    }

    async fn run(c: &PdfConfig, requested: &str, dir: &Path) -> Result<DirectReport, JobError> {
        let html = dir.join("in.html");
        std::fs::write(&html, "<html></html>").unwrap();
        run_pdf_direct(c, requested, &html, &dir.join("out.pdf"), "req-1", None).await
    }

    #[test]
    fn the_engine_follows_the_request_for_auto_and_remote_only() {
        let (p, w) = (PathBuf::from("p"), PathBuf::from("w"));
        assert_eq!(cfg(p.clone(), w.clone(), "auto", Duration::from_secs(1)).engine_for(true), "prince");
        assert_eq!(cfg(p.clone(), w.clone(), "auto", Duration::from_secs(1)).engine_for(false), "weasyprint");
        assert_eq!(cfg(p.clone(), w.clone(), "remote", Duration::from_secs(1)).engine_for(true), "prince");
        assert_eq!(cfg(p.clone(), w.clone(), "weasyprint", Duration::from_secs(1)).engine_for(true), "weasyprint");
        assert_eq!(cfg(p, w, "prince", Duration::from_secs(1)).engine_for(false), "prince");
    }

    #[tokio::test]
    async fn prince_makes_the_pdf_with_the_arguments_prince_takes() {
        let d = tempfile::tempdir().unwrap();
        let args = d.path().join("args");
        let prince = script(d.path(), "prince", &format!("echo \"$@\" > {}\n{WRITE_PDF}", args.display()));
        let weasy = script(d.path(), "weasyprint", "exit 9");
        let r = run(&cfg(prince, weasy, "auto", Duration::from_secs(20)), "prince", d.path()).await.unwrap();
        assert_eq!(r.engine, "prince");
        assert!(r.fallback.is_none());
        assert!(r.report.bytes > 200);
        validate_pdf_file(&d.path().join("out.pdf")).await.unwrap();
        let seen = std::fs::read_to_string(&args).unwrap();
        assert_eq!(seen.trim(), format!("{} -o {}", d.path().join("in.html").display(), d.path().join("out.pdf").display()));
    }

    #[tokio::test]
    async fn weasyprint_asked_for_runs_weasyprint_alone() {
        let d = tempfile::tempdir().unwrap();
        let marker = d.path().join("prince-ran");
        let prince = script(d.path(), "prince", &format!("touch {}", marker.display()));
        let args = d.path().join("args");
        let weasy = script(d.path(), "weasyprint", &format!("echo \"$@\" > {}\n{WRITE_PDF}", args.display()));
        let r = run(&cfg(prince, weasy, "auto", Duration::from_secs(20)), "weasyprint", d.path()).await.unwrap();
        assert_eq!((r.engine, r.fallback), ("weasyprint", None));
        assert!(!marker.exists(), "Prince was not asked");
        assert_eq!(std::fs::read_to_string(&args).unwrap().trim(), format!("{} {}", d.path().join("in.html").display(), d.path().join("out.pdf").display()));
    }

    #[tokio::test]
    async fn prince_failing_falls_back_to_weasyprint_with_the_reason() {
        let d = tempfile::tempdir().unwrap();
        let prince = script(d.path(), "prince", "echo 'prince: error: cannot read the file' >&2\nexit 1");
        let weasy = script(d.path(), "weasyprint", WRITE_PDF);
        let r = run(&cfg(prince, weasy, "auto", Duration::from_secs(20)), "prince", d.path()).await.unwrap();
        assert_eq!(r.engine, "weasyprint");
        let why = r.fallback.unwrap();
        assert!(why.contains("pdf_engine_failed") && why.contains("exited 1") && why.contains("cannot read the file"), "{why}");
    }

    #[tokio::test]
    async fn prince_exiting_zero_without_a_pdf_is_a_failure_and_falls_back() {
        let d = tempfile::tempdir().unwrap();
        let prince = script(d.path(), "prince", "exit 0");
        let weasy = script(d.path(), "weasyprint", WRITE_PDF);
        let r = run(&cfg(prince, weasy, "auto", Duration::from_secs(20)), "prince", d.path()).await.unwrap();
        assert_eq!(r.engine, "weasyprint");
        assert!(r.fallback.unwrap().contains("pdf_output_missing"));
    }

    #[tokio::test]
    async fn prince_not_installed_falls_back_and_says_so() {
        let d = tempfile::tempdir().unwrap();
        let weasy = script(d.path(), "weasyprint", WRITE_PDF);
        let r = run(&cfg(d.path().join("no-such-prince"), weasy, "auto", Duration::from_secs(20)), "prince", d.path()).await.unwrap();
        assert_eq!(r.engine, "weasyprint");
        assert!(r.fallback.unwrap().contains("cannot be run"));
    }

    #[tokio::test]
    async fn no_engine_installed_is_a_permanent_error() {
        let d = tempfile::tempdir().unwrap();
        let e = run(&cfg(d.path().join("no-prince"), d.path().join("no-weasy"), "auto", Duration::from_secs(20)), "prince", d.path()).await.err().unwrap();
        assert!(matches!(&e, JobError::Permanent { code, .. } if *code == "pdf_unavailable"), "{e}");
        let e = run(&cfg(d.path().join("no-prince"), d.path().join("no-weasy"), "weasyprint", Duration::from_secs(20)), "weasyprint", d.path()).await.err().unwrap();
        assert!(matches!(&e, JobError::Permanent { code, .. } if *code == "pdf_unavailable"), "{e}");
    }

    #[tokio::test]
    async fn weasyprint_failing_is_a_transient_error() {
        let d = tempfile::tempdir().unwrap();
        let weasy = script(d.path(), "weasyprint", "echo boom >&2\nexit 3");
        let e = run(&cfg(d.path().join("none"), weasy, "weasyprint", Duration::from_secs(20)), "weasyprint", d.path()).await.err().unwrap();
        assert!(matches!(&e, JobError::Transient { code, message } if *code == "pdf_engine_failed" && message.contains("boom")), "{e}");
    }

    fn pid_alive(pid: i32) -> bool {
        nix::sys::signal::kill(Pid::from_raw(pid), None).is_ok()
    }

    #[tokio::test]
    async fn a_hung_engine_and_its_grandchild_are_killed_at_the_deadline() {
        let d = tempfile::tempdir().unwrap();
        let pidfile = d.path().join("grandchild.pid");
        let prince = script(d.path(), "prince", &format!("sleep 3600 &\necho $! > {}\nwait", pidfile.display()));
        let weasy = script(d.path(), "weasyprint", WRITE_PDF);
        let started = Instant::now();
        let r = run(&cfg(prince, weasy, "auto", Duration::from_secs(2)), "prince", d.path()).await.unwrap();
        assert!(started.elapsed() < Duration::from_secs(30), "{:?}", started.elapsed());
        assert_eq!(r.engine, "weasyprint");
        assert!(r.fallback.unwrap().contains("pdf_engine_timeout"));
        let gc: i32 = std::fs::read_to_string(&pidfile).unwrap().trim().parse().unwrap();
        // SIGKILL is delivered; give the kernel a moment to reap it through init
        for _ in 0..50 {
            if !pid_alive(gc) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(!pid_alive(gc), "the grandchild {gc} outlived the deadline");
    }

    #[tokio::test]
    async fn a_hung_weasyprint_is_a_timeout_not_a_fallback() {
        let d = tempfile::tempdir().unwrap();
        let weasy = script(d.path(), "weasyprint", "sleep 3600");
        let started = Instant::now();
        let e = run(&cfg(d.path().join("none"), weasy, "weasyprint", Duration::from_secs(1)), "weasyprint", d.path()).await.err().unwrap();
        assert!(started.elapsed() < Duration::from_secs(20));
        assert!(matches!(&e, JobError::Transient { code, .. } if *code == "pdf_engine_timeout"), "{e}");
    }

    #[test]
    fn probe_needs_one_engine_and_weasyprint_when_it_is_the_engine() {
        let d = tempfile::tempdir().unwrap();
        let ok = script(d.path(), "ok", "exit 0");
        let none = d.path().join("none");
        assert!(probe(&cfg(ok.clone(), none.clone(), "auto", Duration::from_secs(1))).unwrap().contains("prince: available, weasyprint: missing"));
        assert!(probe(&cfg(none.clone(), ok.clone(), "prince", Duration::from_secs(1))).is_ok());
        assert!(probe(&cfg(ok.clone(), none.clone(), "weasyprint", Duration::from_secs(1))).is_err());
        assert!(probe(&cfg(none.clone(), none, "auto", Duration::from_secs(1))).is_err());
    }
}
