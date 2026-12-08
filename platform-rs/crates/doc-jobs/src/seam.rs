//! What the docx stage and the PDF engine runner share: the writer's input and answer ([`DocxJob`], [`DocxResult`], [`SeamReport`]), the zip check on its output,
//! and the process-group helpers (`GroupGuard`, `read_capped`, `tail`) the PDF engine commands are supervised with. The docx itself is made in this
//! process ([`crate::docx_core`]); no Python is started anywhere in the shell.

use std::path::{Path, PathBuf};
use std::time::Duration;

use nix::sys::signal::{killpg, Signal};
use nix::unistd::Pid;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::AsyncReadExt;

use crate::model::JobError;

pub const DOCX_JOB_VERSION: u32 = 2;

/// What the writer is given (and where it writes).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocxJob {
    pub version: u32,
    pub job_id: String,
    /// The HTTP request id (`X-Request-Id`), for the log lines.
    #[serde(default)]
    pub request_id: String,
    pub request_key: String,
    /// Where the writer puts the docx (a scratch path; the pipeline moves it into place).
    pub output_path: PathBuf,
    pub book_name: String,
    pub title1: String,
    pub title2: String,
    /// The copyright year of the license line (the generation date's year).
    pub year: i32,
    /// The interleaver's parts, exactly as the core returned them.
    pub parts: Value,
    /// The page footer's text with its counters marked (`doc_look::css::marked_footer`): empty for the English footer, which the writer then writes as it always did.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub page_footer: String,
    /// The footer's "Generated on ..." line as it is printed ([`doc_l10n::Labeler::generated_on`], the generation time in UTC from the job daemon's clock): empty for a job
    /// that has none (the writer then writes the footer it always wrote).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub generated_on: String,
    /// The language code of the words of the label paragraphs ([`crate::pipeline::label_lang_of`]): empty for English labels. The writer's `Job::label_lang`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label_lang: String,
}

/// What the writer reports.
#[derive(Clone, Debug)]
pub struct DocxResult {
    pub ok: bool,
    pub bytes: u64,
    pub worker_ms: f64,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct SeamReport {
    pub pid: u32,
    pub wall: Duration,
    pub result: DocxResult,
}

/// Kills the process group when dropped unless disarmed.
pub(crate) struct GroupGuard {
    pub(crate) pgid: Option<i32>,
}

impl GroupGuard {
    pub(crate) fn kill(&mut self) {
        if let Some(pgid) = self.pgid.take() {
            // ESRCH (already gone) is the normal case after a clean exit.
            let _ = killpg(Pid::from_raw(pgid), Signal::SIGKILL);
        }
    }
    pub(crate) fn disarm(&mut self) {
        self.pgid = None;
    }
}

impl Drop for GroupGuard {
    fn drop(&mut self) {
        self.kill();
    }
}

pub(crate) async fn read_capped<R: tokio::io::AsyncRead + Unpin>(mut r: R, cap: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        match r.read(&mut buf).await {
            Ok(0) | Err(_) => return out,
            Ok(n) => {
                if out.len() < cap {
                    let take = n.min(cap - out.len());
                    out.extend_from_slice(&buf[..take]);
                }
            }
        }
    }
}

pub(crate) fn tail(bytes: &[u8]) -> String {
    let s = String::from_utf8_lossy(bytes);
    let t = s.trim();
    let start = t.len().saturating_sub(600);
    let mut i = start;
    while !t.is_char_boundary(i) {
        i += 1;
    }
    t[i..].to_string()
}

/// A docx is a zip: local header magic at the start and an end-of-central-directory record at the end.
/// This catches a truncated or empty file; deeper checks (XML well-formedness) are the tests' job.
pub async fn validate_docx_file(path: &Path) -> Result<(), JobError> {
    let data = tokio::fs::read(path).await.map_err(|e| JobError::transient("docx_output_missing", format!("{}: {e}", path.display())))?;
    let eocd = data.len() >= 22 && data[data.len() - 22..data.len() - 18] == [0x50, 0x4b, 0x05, 0x06];
    if data.len() < 100 || data[..4] != [0x50, 0x4b, 0x03, 0x04] || !eocd {
        return Err(JobError::transient("docx_output_invalid", format!("{} is not a complete zip ({} bytes)", path.display(), data.len())));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_truncated_or_missing_docx_is_refused_as_a_transient_error() {
        let d = tempfile::tempdir().unwrap();
        let (good, cut, empty) = (d.path().join("good.docx"), d.path().join("cut.docx"), d.path().join("empty.docx"));
        let mut zip = vec![0x50, 0x4b, 0x03, 0x04];
        zip.extend(std::iter::repeat(0u8).take(100));
        zip.extend([0x50, 0x4b, 0x05, 0x06]);
        zip.extend(std::iter::repeat(0u8).take(18));
        std::fs::write(&good, &zip).unwrap();
        std::fs::write(&cut, &zip[..zip.len() - 30]).unwrap();
        std::fs::write(&empty, b"").unwrap();
        validate_docx_file(&good).await.unwrap();
        for (p, code) in [(&cut, "docx_output_invalid"), (&empty, "docx_output_invalid"), (&d.path().join("none.docx"), "docx_output_missing")] {
            let e = validate_docx_file(p).await.err().unwrap();
            assert!(matches!(&e, JobError::Transient { code: c, .. } if *c == code), "{e}");
        }
    }
}
