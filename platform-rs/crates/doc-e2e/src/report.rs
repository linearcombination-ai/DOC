//! junit (the way pytest's xunit2 writes it, so the same comparison script reads both) and a markdown summary.
use crate::runner::{Outcome, TestResult};
use std::collections::BTreeMap;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").chars().filter(|c| !c.is_control() || *c == '\n').collect()
}

pub fn counts(results: &[TestResult]) -> (usize, usize, usize) {
    let p = results.iter().filter(|r| r.outcome == Outcome::Passed).count();
    let s = results.iter().filter(|r| matches!(r.outcome, Outcome::Skipped(_))).count();
    (p, results.len() - p - s, s)
}

pub fn junit(results: &[TestResult], wall_seconds: f64) -> String {
    let (_, failed, skipped) = counts(results);
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?><testsuites>");
    out.push_str(&format!("<testsuite name=\"doc-e2e\" errors=\"0\" failures=\"{failed}\" skipped=\"{skipped}\" tests=\"{}\" time=\"{wall_seconds:.3}\">", results.len()));
    for r in results {
        out.push_str(&format!("<testcase classname=\"{}\" name=\"{}\" time=\"{:.3}\">", esc(&r.classname), esc(&r.name), r.seconds));
        match &r.outcome {
            Outcome::Passed => {}
            Outcome::Failed(m) => out.push_str(&format!("<failure message=\"{}\">{}</failure>", esc(&m.chars().take(300).collect::<String>()), esc(m))),
            Outcome::Skipped(m) => out.push_str(&format!("<skipped type=\"pytest.skip\" message=\"{}\"/>", esc(m))),
        }
        out.push_str("</testcase>");
    }
    out.push_str("</testsuite></testsuites>\n");
    out
}

pub fn markdown(results: &[TestResult], wall_seconds: f64) -> String {
    let mut per: BTreeMap<&str, (usize, usize, usize)> = BTreeMap::new();
    for r in results {
        let e = per.entry(r.classname.as_str()).or_default();
        match r.outcome {
            Outcome::Passed => e.0 += 1,
            Outcome::Failed(_) => e.1 += 1,
            Outcome::Skipped(_) => e.2 += 1,
        }
    }
    let (p, f, s) = counts(results);
    let mut out = String::from("| test file | passed | failed | skipped |\n|---|---|---|---|\n");
    for (k, (a, b, c)) in per {
        out.push_str(&format!("| {k} | {a} | {b} | {c} |\n"));
    }
    out.push_str(&format!("| **total** | **{p}** | **{f}** | **{s}** |\n\nwall time {wall_seconds:.1} s for {} tests\n", results.len()));
    for r in results.iter().filter(|r| matches!(r.outcome, Outcome::Failed(_))).take(40) {
        if let Outcome::Failed(m) = &r.outcome {
            out.push_str(&format!("\nFAILED {}::{}: {}", r.classname, r.name, m.chars().take(200).collect::<String>()));
        }
    }
    out
}
