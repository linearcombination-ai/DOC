//! Dispatch by job kind: one worker process, several handlers. The handler of the DOC kinds is the default; each other kind names its handler.
//! `Handler` is not object-safe (its `run` returns `impl Future`), so the routes are a closed pair: the default handler and one other for
//! the kinds listed. A kind nobody serves ends the job permanently with a clear code instead of running the wrong pipeline.

use crate::model::JobError;
use crate::runner::{Handler, JobCtx};

pub struct Dispatch<A: Handler, B: Handler> {
    pub default: A,
    pub other: B,
    pub other_kinds: Vec<String>,
}

impl<A: Handler, B: Handler> Handler for Dispatch<A, B> {
    async fn run(&self, ctx: JobCtx) -> Result<String, JobError> {
        if self.other_kinds.iter().any(|k| *k == ctx.kind) {
            self.other.run(ctx).await
        } else {
            self.default.run(ctx).await
        }
    }
}

/// The handler of a kind whose service is not built yet: the job fails at once, permanently, and says so (it is never retried).
pub struct NotServed;

impl Handler for NotServed {
    async fn run(&self, ctx: JobCtx) -> Result<String, JobError> {
        Err(JobError::permanent("kind_not_served", format!("no handler is registered for the job kind {:?} in this build", ctx.kind)))
    }
}
