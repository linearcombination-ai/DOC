#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! A hand check, not a test: the Translation Notes and Questions of Jude in a language whose verse headings carry the language's own book name (the references in the text, `Jude 1:8`, `Rom 12:18`, stay as the resource wrote them), written as the
//! PDF's HTML (the docx's look, through the same `look_body` and `pdf_document_dir` the pipeline calls) and as a docx, for Prince and LibreOffice to draw.
//!
//!     cargo run -p doc-jobs --example heading_render -- OUT_DIR
//!     prince OUT_DIR/ur-deva.html -o OUT_DIR/ur-deva.pdf ; pdftoppm -png -r 70 OUT_DIR/ur-deva.pdf OUT_DIR/ur-deva
//!
//! `ur-deva` (no scripture in the request: the shared names list), `qxr` (made-up right-to-left language, a name in Arabic script), `qxl` (the same with a name that ends in a Latin run).

use std::collections::HashMap;
use std::sync::Arc;

use doc_jobs::core_stage::run_core_with_readers;
use doc_jobs::pipeline::{label_sets, look_body, RepoInfo};
use doc_l10n::Labeler;
use doc_lookup::reader::{MemRepo, RepoReader};
use serde_json::{json, Value};

fn build(lang: &str, direction: &str, usfm_name: Option<&str>, note: &str, question: &str, out: &std::path::Path, tag: &str) {
    let mut resources = vec![];
    let mut infos: Vec<RepoInfo> = vec![];
    let mut readers: HashMap<String, Arc<dyn RepoReader>> = HashMap::new();
    let mut add = |t: &str, repo: MemRepo| {
        let index = infos.len();
        resources.push(json!({"lang_code": lang, "resource_type": t, "book_code": "jud"}));
        infos.push(RepoInfo { index, url: format!("https://example.invalid/{lang}_{t}"), segment: format!("{lang}_{t}"), resource_type: t.into(), lang_name: "Test".into(), localized_lang_name: "Test".into(), direction: direction.into() });
        readers.insert(format!("{lang}_{t}"), Arc::new(repo));
    };
    if let Some(n) = usfm_name {
        add("ulb", MemRepo::new().with("51-JUD.usfm", &format!("\\id JUD\n\\h {n}\n\\toc1 {n}\n\\mt {n}\n\\c 1\n\\p\n\\v 1 {note}\n\\v 3 {question}\n")));
    }
    add("tn", MemRepo::new().with("jud/01/01.md", &format!("# {note}\n\n{note} (Jude 1:8; Matt 5:3, 1 John 3:4). The same in a link: [Rom 12:18](../../rom/12/17.md)\n")).with("jud/01/03.md", &format!("# {note}\n\n{note} [Rom 12:18](../../rom/12/17.md)\n")));
    add("tq", MemRepo::new().with("jud/01/03.md", &format!("# {question}\n\n{question}\n")));
    let raw = json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "resource_requests": resources});
    let valid = doc_request::request::validate(&raw).unwrap();
    let labels = label_sets(&Labeler::shipped(), &valid);
    let res = run_core_with_readers(&raw, &infos, &[], &readers, "proposed_look", true, false, &labels, None, true).expect("the core runs");
    let rtl_doc = res.parts.as_array().unwrap().iter().any(|p| p["is_rtl"] == Value::Bool(true));
    let book = res.parts.as_array().unwrap().iter().find_map(|p| p["book_name"].as_str()).unwrap_or("Jude").to_string();
    let body = look_body(&res.parts, rtl_doc);
    let html = doc_look::html::pdf_document_dir(&body, &book, &res.title1, &res.title2, 2026, None, None, rtl_doc);
    std::fs::write(out.join(format!("{tag}.html")), html).unwrap();
    let parts: Vec<String> = res.parts.as_array().unwrap().iter().filter_map(|p| p["content"].as_str().map(str::to_string)).collect();
    let refs: Vec<&str> = parts.iter().map(String::as_str).collect();
    let rtl: Vec<bool> = res.parts.as_array().unwrap().iter().map(|p| p["is_rtl"] == Value::Bool(true)).collect();
    let (zip, _) = doc_docx::build_docx(&doc_docx::Job { book: &book, title1: &res.title1, title2: &res.title2, year: 2026, parts: &refs, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: &rtl }).unwrap();
    std::fs::write(out.join(format!("{tag}.docx")), zip).unwrap();
    println!("{tag}: {} parts, rtl {rtl_doc}", parts.len());
}

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("OUT_DIR"));
    std::fs::create_dir_all(&out).unwrap();
    build("ur-deva", "ltr", None, "यहूदाह ने पहले उद्धार के बारे में लिखना चाहा था।", "यहूदाह पहले किस बारे में लिखना चाहता था?", &out, "ur-deva");
    build("qxr", "rtl", Some("یہوداہ"), "یہوداہ پہلے نجات کے بارے میں لکھنا چاہتا تھا۔", "یہوداہ پہلے کس بارے میں لکھنا چاہتا تھا؟", &out, "qxr");
    build("qxl", "rtl", Some("یہوداہ Jude"), "یہوداہ پہلے نجات کے بارے میں لکھنا چاہتا تھا۔", "یہوداہ پہلے کس بارے میں لکھنا چاہتا تھا؟", &out, "qxl");
}
