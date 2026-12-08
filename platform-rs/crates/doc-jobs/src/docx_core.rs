//! The docx, made in this process by the Rust writer (`doc-docx`). No Python runs in the shell. (The Python generator `python/docx/gen_docx.py` is a CI-only
//! oracle: with `DOC_JOBD_DUMP_PARTS` the pipeline keeps each job's inputs as `<key>.docx-job.json` for it.)

use std::time::Instant;

use doc_docx::{DocxError, ErrorKind, Job};
use serde_json::Value;
use tracing::info;

use crate::model::JobError;
use crate::runner::JobCtx;
use crate::seam::{validate_docx_file, DocxJob, DocxResult, SeamReport};

/// What the writer is given: the parts' `content` strings, each with its `book_name` ("" when it has none) and its `is_rtl` (false when the key is absent or not a
/// boolean); a part without a string `content` is skipped, as the Python does.
fn contents(job: &DocxJob) -> Result<Vec<(&str, &str, bool)>, JobError> {
    let Some(list) = job.parts.as_array() else { return Err(JobError::permanent("docx_input_rejected", "parts: expected a list of objects")) };
    let mut out = Vec::with_capacity(list.len());
    for p in list {
        let Some(obj) = p.as_object() else { return Err(JobError::permanent("docx_input_rejected", "parts: expected a list of objects")) };
        if let Some(Value::String(c)) = obj.get("content") {
            let book = obj.get("book_name").and_then(Value::as_str).unwrap_or("");
            out.push((c.as_str(), book, obj.get("is_rtl").and_then(Value::as_bool).unwrap_or(false)));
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
    build_with(job, doc_docx::build_docx).await
}

/// [`build`] with the writer given (the tests put a panicking one in).
async fn build_with(job: &DocxJob, writer: fn(&Job) -> Result<(Vec<u8>, doc_docx::Built), DocxError>) -> Result<(Vec<u8>, Vec<String>, usize), JobError> {
    let (book, t1, t2, year, footer, generated, label) = (job.book_name.clone(), job.title1.clone(), job.title2.clone(), job.year, job.page_footer.clone(), job.generated_on.clone(), job.label_lang.clone());
    // owned copies cross into the blocking thread; the writer itself borrows
    let mut owned: Vec<String> = Vec::new();
    let mut owned_books: Vec<String> = Vec::new();
    let mut rtl: Vec<bool> = Vec::new();
    for (c, b, r) in contents(job)? {
        owned.push(c.to_string());
        owned_books.push(b.to_string());
        rtl.push(r);
    }
    let built = tokio::task::spawn_blocking(move || {
        let parts: Vec<&str> = owned.iter().map(String::as_str).collect();
        let books: Vec<&str> = owned_books.iter().map(String::as_str).collect();
        writer(&Job { book: &book, title1: &t1, title2: &t2, year, parts: &parts, books: &books, page_footer: (!footer.is_empty()).then_some(footer.as_str()), generated_on: (!generated.is_empty()).then_some(generated.as_str()), label_lang: (!label.is_empty()).then_some(label.as_str()), rtl: &rtl })
            .map(|(bytes, b)| (bytes, b.warnings, b.paragraphs))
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
        result: DocxResult { ok: true, bytes, worker_ms: wall.as_secs_f64() * 1000.0, warnings },
    }
}

/// The writer makes the file at `job.output_path`.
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn job(parts: Value) -> DocxJob {
        DocxJob { version: 2, job_id: "t".into(), request_id: "r".into(), request_key: "k".into(), output_path: std::env::temp_dir().join("docx-core-unit.docx"), book_name: "Luke".into(), title1: "A".into(), title2: "B".into(), year: 2026, parts, page_footer: String::new(), generated_on: String::new(), label_lang: String::new() }
    }

    #[tokio::test]
    async fn parts_that_are_not_a_list_are_the_permanent_docx_input_rejected() {
        for bad in [json!({"content": "x"}), json!("x"), json!([1, 2])] {
            let e = run_core(&job(bad), None).await.err().unwrap();
            assert!(matches!(&e, JobError::Permanent { code, .. } if *code == "docx_input_rejected"), "{e}");
        }
    }

    #[tokio::test]
    async fn a_panic_in_the_writer_is_the_transient_docx_render_failed() {
        fn boom(_: &Job) -> Result<(Vec<u8>, doc_docx::Built), DocxError> {
            panic!("the writer broke");
        }
        let e = build_with(&job(json!([{"content": "<p>x</p>"}])), boom).await.err().unwrap();
        assert!(matches!(&e, JobError::Transient { code, .. } if *code == "docx_render_failed"), "{e}");
    }
}
