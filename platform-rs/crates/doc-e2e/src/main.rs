//! `doc-e2e run --catalogue F --api URL --files URL [--concurrency N] [--junit F] [--markdown F] [-k TEXT]`
//! `doc-e2e all66 --api URL --files URL [--langs ceb,en] [--docx] [--timeout SECONDS]`
use doc_e2e::{all66, api::Api, catalogue, report, runner};
use std::collections::HashMap;
use std::time::{Duration, Instant};

fn options(args: &[String]) -> (HashMap<String, String>, Vec<String>) {
    let mut opts = HashMap::new();
    let mut flags = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if matches!(a.as_str(), "--docx") {
            flags.push(a.clone());
        } else if a.starts_with('-') && i + 1 < args.len() {
            opts.insert(a.clone(), args[i + 1].clone());
            i += 1;
        }
        i += 1;
    }
    (opts, flags)
}

const USAGE: &str = "doc-e2e: the native end-to-end suite (HTTP only; it needs a running stack, nothing else from this repository)
  doc-e2e run --catalogue F [--api URL] [--files URL] [--concurrency N] [--junit F] [--markdown F] [-k TEXT]
  doc-e2e all66 [--api URL] [--files URL] [--langs ceb,en] [--docx] [--timeout SECONDS]
defaults: --api http://localhost:5005  --files http://localhost:8089  --concurrency 16  --timeout 1500 (seconds)  --poll-ms 250
-k keeps the catalogue entries whose id contains TEXT (one test: -k <its id>). Exit status 1 when a test fails.";

async fn real_main() -> Result<i32, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().cloned().unwrap_or_default();
    if matches!(cmd.as_str(), "--help" | "-h" | "help") {
        println!("{USAGE}");
        return Ok(0);
    }
    let (opts, flags) = options(&args[args.len().min(1)..]);
    let get = |k: &str, d: &str| opts.get(k).cloned().unwrap_or_else(|| d.to_string());
    let timeout = Duration::from_secs(get("--timeout", "1500").parse().map_err(|_| "--timeout must be seconds")?);
    let poll = Duration::from_millis(get("--poll-ms", "250").parse().map_err(|_| "--poll-ms must be a number")?);
    let api = Api::new(&get("--api", "http://localhost:5005"), &get("--files", "http://localhost:8089"), poll, timeout)?;
    match cmd.as_str() {
        "run" => {
            let mut entries = catalogue::load(&get("--catalogue", "catalogue.json"))?;
            if let Some(k) = opts.get("-k") {
                entries.retain(|e| e.id.contains(k.as_str()));
            }
            let concurrency: usize = get("--concurrency", "16").parse().map_err(|_| "--concurrency must be a number")?;
            let started = Instant::now();
            let results = runner::run_all(&api, &entries, concurrency).await;
            let wall = started.elapsed().as_secs_f64();
            if let Some(path) = opts.get("--junit") {
                std::fs::write(path, report::junit(&results, wall)).map_err(|e| format!("{path}: {e}"))?;
            }
            let md = report::markdown(&results, wall);
            if let Some(path) = opts.get("--markdown") {
                std::fs::write(path, &md).map_err(|e| format!("{path}: {e}"))?;
            }
            println!("{md}");
            let (_, failed, _) = report::counts(&results);
            Ok(i32::from(failed > 0))
        }
        "all66" => {
            let langs: Vec<String> = get("--langs", "ceb,en").split(',').map(str::to_string).collect();
            let rep = all66::run(&api, &langs, flags.iter().any(|f| f == "--docx")).await?;
            for l in &rep.lines {
                println!("{l}");
            }
            Ok(i32::from(!rep.ok))
        }
        _ => Err(format!("unknown command {cmd:?}\n{USAGE}")),
    }
}

#[tokio::main]
async fn main() {
    match real_main().await {
        Ok(code) => std::process::exit(code),
        Err(m) => {
            eprintln!("doc-e2e: {m}");
            std::process::exit(2);
        }
    }
}
