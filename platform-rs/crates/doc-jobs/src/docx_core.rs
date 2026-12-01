//! The docx made in this process by the Rust writer (`doc-docx`), no Python: engine `core`; and engine `compare`, which runs the Python generator and the
//! writer on the same job and fails the job when any part of the two packages differs by one byte (the differential test that every end-to-end run and the
//! all-66-books run carry in CI). The shell serves the Python's file in `compare` mode; the writer's own file is placed beside it as `<key>.core.docx`.

use std::path::{Path, PathBuf};
use std::time::Instant;

use doc_docx::{DocxError, ErrorKind, Job};
use serde_json::Value;
use tracing::{error, info};

use crate::model::JobError;
use crate::pool::DocxBackend;
use crate::runner::JobCtx;
use crate::seam::{validate_docx_file, DocxJob, DocxResult, SeamReport};

/// Which writer makes the docx (`DOC_DOCX_ENGINE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocxEngine {
    /// The Python generator, through the seam (per job, pool or service).
    Python,
    /// The Rust writer in this process.
    Core,
    /// Both; any difference in any part is a failure.
    Compare,
}

/// What the writer is given: the parts' `content` strings (a part without a string `content` is skipped, as the Python does).
fn contents(job: &DocxJob) -> Result<Vec<&str>, JobError> {
    let Some(list) = job.parts.as_array() else { return Err(JobError::permanent("docx_input_rejected", "parts: expected a list of objects")) };
    let mut out = Vec::with_capacity(list.len());
    for p in list {
        let Some(obj) = p.as_object() else { return Err(JobError::permanent("docx_input_rejected", "parts: expected a list of objects")) };
        if let Some(Value::String(c)) = obj.get("content") {
            out.push(c.as_str());
        }
    }
    Ok(out)
}

fn typed(e: &DocxError) -> JobError {
    match e.kind {
        ErrorKind::Input => JobError::permanent("docx_input_rejected", e.to_string()),
        ErrorKind::Render => JobError::transient("docx_render_failed", e.to_string()),
    }
}

/// The package the writer makes for `job`, and its warnings (sorted, de-duplicated, as the Python worker reports them).
async fn build(job: &DocxJob) -> Result<(Vec<u8>, Vec<String>, usize), JobError> {
    let (book, t1, t2, year) = (job.book_name.clone(), job.title1.clone(), job.title2.clone(), job.year);
    // owned copies cross into the blocking thread; the writer itself borrows
    let owned: Vec<String> = contents(job)?.into_iter().map(str::to_string).collect();
    let built = tokio::task::spawn_blocking(move || {
        let parts: Vec<&str> = owned.iter().map(String::as_str).collect();
        doc_docx::build_docx(&Job { book: &book, title1: &t1, title2: &t2, year, parts: &parts }).map(|(bytes, b)| (bytes, b.warnings, b.paragraphs))
    })
    .await
    .map_err(|e| JobError::transient("docx_render_failed", format!("the docx writer panicked or was cancelled: {e}")))?;
    let (bytes, mut warnings, paragraphs) = built.map_err(|e| typed(&e))?;
    warnings.sort();
    warnings.dedup();
    Ok((bytes, warnings, paragraphs))
}

fn report(bytes: u64, started: Instant, warnings: Vec<String>) -> SeamReport {
    let wall = started.elapsed();
    SeamReport {
        pid: std::process::id(),
        wall,
        result: DocxResult { ok: true, bytes, worker_ms: wall.as_secs_f64() * 1000.0, maxrss_kb: 0, warnings, rss_kb: 0, jobs_done: 0, exit: 0, message: String::new() },
    }
}

/// Engine `core`: the writer makes the file at `job.output_path`.
pub async fn run_core(job: &DocxJob, ctx: Option<&JobCtx>) -> Result<SeamReport, JobError> {
    let started = Instant::now();
    let (bytes, warnings, paragraphs) = build(job).await?;
    if ctx.is_some_and(JobCtx::is_cancelled) {
        return Err(JobError::transient("docx_worker_cancelled", "the job was cancelled"));
    }
    if let Some(dir) = job.output_path.parent() {
        tokio::fs::create_dir_all(dir).await.map_err(|e| JobError::transient("scratch_io", format!("{}: {e}", dir.display())))?;
    }
    tokio::fs::write(&job.output_path, &bytes).await.map_err(|e| JobError::transient("scratch_io", format!("{}: {e}", job.output_path.display())))?;
    validate_docx_file(&job.output_path).await?;
    let r = report(bytes.len() as u64, started, warnings);
    info!(request_id = %job.request_id, engine = "core", ms = r.wall.as_millis() as u64, bytes = r.result.bytes, paragraphs, "docx written by the core");
    Ok(r)
}

/// Where the writer's own file goes in `compare` mode, beside the Python's.
pub fn core_copy_path(output: &Path) -> PathBuf {
    let mut name = output.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".core");
    output.with_file_name(name)
}

/// The first byte at which two parts differ, with a little text around it.
fn first_difference(a: &[u8], b: &[u8]) -> (usize, String, String) {
    let at = a.iter().zip(b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
    let window = |d: &[u8]| String::from_utf8_lossy(&d[at.saturating_sub(60).min(d.len())..(at + 140).min(d.len())]).into_owned();
    (at, window(a), window(b))
}

/// Engine `compare`: the Python generator makes the served file (through `inner`); the writer makes its own; every part must be equal, byte for byte, in the
/// same order, and the warnings the same. A difference fails the job as the permanent `docx_engine_mismatch`, with the part names and the first differing bytes.
pub async fn run_compare(inner: &DocxBackend, job: &DocxJob, job_file: &Path, ctx: Option<&JobCtx>) -> Result<SeamReport, JobError> {
    let py = inner.run_python(job, job_file, ctx).await?;
    let started = Instant::now();
    let (core_bytes, core_warnings, paragraphs) = build(job).await?;
    let py_bytes = tokio::fs::read(&job.output_path).await.map_err(|e| JobError::transient("docx_output_missing", format!("{}: {e}", job.output_path.display())))?;
    let copy = core_copy_path(&job.output_path);
    tokio::fs::write(&copy, &core_bytes).await.map_err(|e| JobError::transient("scratch_io", format!("{}: {e}", copy.display())))?;
    let (a, b) = (
        doc_docx::package::read_parts(&py_bytes).map_err(|e| JobError::transient("docx_output_invalid", format!("the Python package: {e}")))?,
        doc_docx::package::read_parts(&core_bytes).map_err(|e| typed(&e))?,
    );
    let mut problems: Vec<String> = Vec::new();
    let (an, bn): (Vec<&str>, Vec<&str>) = (a.iter().map(|p| p.0.as_str()).collect(), b.iter().map(|p| p.0.as_str()).collect());
    if an != bn {
        problems.push(format!("the parts differ in name or order: python {an:?}, core {bn:?}"));
    }
    for ((name, x), (_, y)) in a.iter().zip(&b) {
        if x != y {
            let (at, px, cx) = first_difference(x, y);
            problems.push(format!("{name}: python {} bytes, core {} bytes, first difference at byte {at}:\n  python …{px}…\n  core   …{cx}…", x.len(), y.len()));
        }
    }
    if py.result.warnings != core_warnings {
        problems.push(format!("warnings differ: python {:?}, core {:?}", py.result.warnings, core_warnings));
    }
    if problems.is_empty() {
        info!(request_id = %job.request_id, engine = "compare", parts = a.len(), paragraphs, python_bytes = py_bytes.len(), core_bytes = core_bytes.len(), python_ms = py.wall.as_millis() as u64, core_ms = started.elapsed().as_millis() as u64, "docx engines identical");
        Ok(py)
    } else {
        let detail = problems.join("\n");
        error!(request_id = %job.request_id, engine = "compare", "docx engines differ:\n{detail}");
        Err(JobError::permanent("docx_engine_mismatch", format!("the core's docx differs from the Python's: {}", detail.chars().take(1500).collect::<String>())))
    }
}
