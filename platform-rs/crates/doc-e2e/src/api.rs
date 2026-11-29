//! A client for DOC's API as the tests use it: submit a request, poll `/task_status/{id}` until it ends, then read the finished file from the file server.
use serde_json::Value;
use std::time::{Duration, Instant};

pub struct Api {
    http: reqwest::Client,
    base: String,
    files: String,
    poll: Duration,
    timeout: Duration,
}

impl Api {
    pub fn new(base: &str, files: &str, poll: Duration, timeout: Duration) -> Result<Api, String> {
        let http = reqwest::Client::builder().timeout(Duration::from_secs(120)).build().map_err(|e| e.to_string())?;
        Ok(Api { http, base: base.trim_end_matches('/').to_string(), files: files.trim_end_matches('/').to_string(), poll, timeout })
    }

    pub async fn get_json(&self, path: &str) -> Result<(u16, Value), String> {
        let resp = self.http.get(format!("{}{path}", self.base)).send().await.map_err(|e| format!("GET {path}: {e}"))?;
        let status = resp.status().as_u16();
        let text = resp.text().await.map_err(|e| format!("GET {path}: {e}"))?;
        Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
    }

    /// POST a document request; the answer must carry a `task_id` (the tests read `response.json()["task_id"]`).
    pub async fn submit(&self, path: &str, body: &Value) -> Result<String, String> {
        let resp = self.http.post(format!("{}{path}", self.base)).json(body).send().await.map_err(|e| format!("POST {path}: {e}"))?;
        let status = resp.status().as_u16();
        let text = resp.text().await.map_err(|e| format!("POST {path}: {e}"))?;
        let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        v.get("task_id").and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("POST {path}: HTTP {status}, no task_id in {}", text.chars().take(200).collect::<String>()))
    }

    /// Poll until SUCCESS (returns the request key) or FAILURE (an error), or the timeout.
    pub async fn wait(&self, task_id: &str) -> Result<String, String> {
        let start = Instant::now();
        loop {
            let (status, v) = self.get_json(&format!("/task_status/{task_id}")).await?;
            match v.get("state").and_then(Value::as_str) {
                Some("SUCCESS") => {
                    return v.get("result").and_then(Value::as_str).map(str::to_string).ok_or_else(|| "SUCCESS without a result key".to_string());
                }
                Some("FAILURE") => return Err(format!("Received celery FAILURE state therefore e2e test failed: {v}")),
                Some(_) => {}
                None if status >= 500 => {}
                None => return Err(format!("task_status: HTTP {status}, no state: {v}")),
            }
            if start.elapsed() > self.timeout {
                return Err(format!("no SUCCESS within {} s (last answer {v})", self.timeout.as_secs()));
            }
            tokio::time::sleep(self.poll).await;
        }
    }

    pub async fn file_exists(&self, key: &str, suffix: &str) -> Result<(), String> {
        let url = format!("{}/{key}.{suffix}", self.files);
        let resp = self.http.head(&url).send().await.map_err(|e| format!("HEAD {url}: {e}"))?;
        if resp.status().is_success() { Ok(()) } else { Err(format!("finished document missing: {url} -> HTTP {}", resp.status().as_u16())) }
    }

    pub async fn file_text(&self, key: &str, suffix: &str) -> Result<String, String> {
        let url = format!("{}/{key}.{suffix}", self.files);
        let resp = self.http.get(&url).send().await.map_err(|e| format!("GET {url}: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("GET {url} -> HTTP {}", resp.status().as_u16()));
        }
        resp.text().await.map_err(|e| format!("GET {url}: {e}"))
    }

    pub async fn file_bytes(&self, key: &str, suffix: &str) -> Result<Vec<u8>, String> {
        let url = format!("{}/{key}.{suffix}", self.files);
        let resp = self.http.get(&url).send().await.map_err(|e| format!("GET {url}: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("GET {url} -> HTTP {}", resp.status().as_u16()));
        }
        resp.bytes().await.map(|b| b.to_vec()).map_err(|e| format!("GET {url}: {e}"))
    }
}
