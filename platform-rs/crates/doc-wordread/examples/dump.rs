//! `cargo run -p doc-wordread --example dump -- stet|rg FILE.docx`: the value and the findings as JSON (for looking at a file; the tests compare the value).
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let (Some(kind), Some(path)) = (args.get(1), args.get(2)) else {
        eprintln!("usage: dump stet|rg FILE.docx");
        return ExitCode::from(2);
    };
    let Ok(bytes) = std::fs::read(path) else {
        eprintln!("cannot read {path}");
        return ExitCode::from(2);
    };
    let out = match kind.as_str() {
        "stet" => doc_wordread::read_stet(&bytes).map(|r| (serde_json::to_value(&r.value), serde_json::to_value(&r.findings))),
        "rg" => doc_wordread::read_rg(&bytes).map(|r| (serde_json::to_value(&r.value), serde_json::to_value(&r.findings))),
        _ => {
            eprintln!("the kind is stet or rg");
            return ExitCode::from(2);
        }
    };
    match out {
        Ok((Ok(value), Ok(findings))) => {
            println!("{}", serde_json::json!({"value": value, "findings": findings}));
            ExitCode::SUCCESS
        }
        Ok(_) => ExitCode::from(1),
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}
