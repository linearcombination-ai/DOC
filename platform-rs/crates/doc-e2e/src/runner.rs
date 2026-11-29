//! Running the catalogue: every entry as one task, a bounded number at once.
use crate::api::Api;
use crate::catalogue::Entry;
use crate::{custom, checks};
use futures::stream::{self, StreamExt};
use std::collections::HashMap;
use std::time::Instant;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Passed,
    Failed(String),
    Skipped(String),
}

#[derive(Debug, Clone)]
pub struct TestResult {
    pub classname: String,
    pub name: String,
    pub outcome: Outcome,
    pub seconds: f64,
}

async fn generic(api: &Api, e: &Entry) -> Result<(), String> {
    let mut tasks: HashMap<String, String> = HashMap::new();
    let mut keys: HashMap<String, String> = HashMap::new();
    for call in &e.calls {
        match call.op.as_str() {
            "post" => {
                let id = api.submit(&call.path, &call.json).await?;
                tasks.insert(call.rid.clone(), id);
            }
            "get" => custom::get_check(api, call).await?,
            "check" => {
                if !keys.contains_key(&call.rid) {
                    let task = tasks.get(&call.rid).ok_or("a check on a response that was never requested")?;
                    let key = api.wait(task).await?;
                    keys.insert(call.rid.clone(), key);
                }
                let key = keys.get(&call.rid).cloned().unwrap_or_default();
                api.file_exists(&key, &call.suffix).await?;
                if call.check != "result" {
                    api.file_exists(&key, "html").await?;
                    let html = api.file_text(&key, "html").await?;
                    match call.check.as_str() {
                        "verses" => checks::with_verses(&html)?,
                        "no_verses" => checks::without_verses(&html)?,
                        "body" => checks::with_body(&html)?,
                        other => return Err(format!("unknown check {other:?} in the catalogue")),
                    }
                }
            }
            other => return Err(format!("unknown call {other:?} in the catalogue")),
        }
    }
    Ok(())
}

pub async fn run_entry(api: &Api, e: &Entry) -> Outcome {
    if let Some(reason) = &e.skip {
        return Outcome::Skipped(reason.clone());
    }
    if e.custom.is_some() {
        return custom::run(api, e).await;
    }
    match generic(api, e).await {
        Ok(()) => Outcome::Passed,
        Err(m) => Outcome::Failed(m),
    }
}

pub async fn run_all(api: &Api, entries: &[Entry], concurrency: usize) -> Vec<TestResult> {
    // the biggest requests first: they are the long ones, and starting them last leaves the whole run waiting for one
    let mut order: Vec<&Entry> = entries.iter().collect();
    let weight = |e: &Entry| -> usize { e.calls.iter().filter_map(|c| c.json.get("resource_requests").and_then(|r| r.as_array()).map(Vec::len)).sum() };
    order.sort_by_key(|e| std::cmp::Reverse(weight(e)));
    let mut results: Vec<TestResult> = stream::iter(order)
        .map(|e| async move {
            let started = Instant::now();
            let outcome = run_entry(api, e).await;
            let (classname, name) = e.junit_names();
            TestResult { classname, name, outcome, seconds: started.elapsed().as_secs_f64() }
        })
        .buffer_unordered(concurrency.max(1))
        .collect()
        .await;
    results.sort_by(|a, b| (&a.classname, &a.name).cmp(&(&b.classname, &b.name)));
    results
}
