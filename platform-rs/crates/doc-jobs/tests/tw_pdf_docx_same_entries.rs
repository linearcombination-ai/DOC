#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The Translation Words definitions of one request in the Word document and in the PDF: the same entries, in every mode. With the REAL core, the real English Translation Words
//! and Bible fixtures, the Word writer, and the PDF's HTML (the document both PDF engines, Prince and WeasyPrint, are given: the engine only draws it).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use doc_jobs::core_stage::run_core_with_readers;
use doc_jobs::pipeline::{filter_scripture, label_sets, locate_filter_scripture, look_body, prepare, RepoInfo};
use doc_lookup::catalog::{Language, RepoEntry};
use doc_l10n::Labeler;
use doc_lookup::reader::{MemRepo, RepoReader};
use serde_json::{json, Value};

fn content_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/content")
}

fn walk(root: &Path, dir: &Path, repo: &mut MemRepo) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            walk(root, &p, repo);
        } else {
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            *repo = std::mem::take(repo).with_bytes(&rel, &std::fs::read(&p).unwrap());
        }
    }
}

fn repo(name: &str) -> Arc<dyn RepoReader> {
    let root = content_root().join(name);
    let mut r = MemRepo::new();
    walk(&root, &root, &mut r);
    Arc::new(r)
}

struct Doc {
    /// the Word file's body part
    xml: String,
    /// the PDF's HTML document (what Prince and WeasyPrint are both given)
    pdf: String,
    /// DOC's own HTML of the same request (`DOC_PDF_LOOK=doc`: the PDF the engines make from it, and the document `/documents` keeps)
    own: String,
    findings: Vec<String>,
    warnings: Vec<String>,
}

/// The repository the pipeline's `locate` would add for the request (`filter_scripture`): the English Literal Bible, read for the words and not printed.
fn filter_repo_for(types: &[&str], tw_mode: &str, usfm: Option<&str>) -> (Vec<RepoInfo>, HashMap<String, Arc<dyn RepoReader>>, usize) {
    let resources: Vec<Value> = types.iter().map(|t| json!({"lang_code": "en", "resource_type": t, "book_code": "jud"})).collect();
    let raw = json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "tw_mode": tw_mode, "resource_requests": resources});
    let p = prepare(&raw).unwrap();
    let wanted = filter_scripture(&p.valid);
    let mut infos = Vec::new();
    let mut readers: HashMap<String, Arc<dyn RepoReader>> = HashMap::new();
    for (n, _) in wanted.iter().enumerate() {
        infos.push(RepoInfo { index: types.len() + n, url: "https://content.example.invalid/unfoldingWord/en_ulb".into(), segment: "en_ulb".into(), resource_type: "ulb".into(), lang_name: "English".into(), localized_lang_name: "English".into(), direction: "ltr".into() });
        readers.insert("en_ulb".into(), match usfm {
            Some(text) => Arc::new(MemRepo::new().with_bytes("66-JUD.usfm", text.as_bytes())) as Arc<dyn RepoReader>,
            None => repo("en_ulb"),
        });
    }
    (infos, readers, wanted.len())
}

/// One request through the pipeline's own functions, as the job runs them for the Word document, for the PDF in the Word look and for DOC's own HTML (the same parts feed
/// the first two). `with_filter`: the repository `locate` adds for `include_used` is given to the core (`usfm`: its text instead of the fixture's).
fn build_with(types: &[&str], tw_mode: &str, with_filter: bool, usfm: Option<&str>) -> Doc {
    let resources: Vec<Value> = types.iter().map(|t| json!({"lang_code": "en", "resource_type": t, "book_code": "jud"})).collect();
    let raw = json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "tw_mode": tw_mode, "resource_requests": resources});
    let p = prepare(&raw).unwrap();
    let mut infos = Vec::new();
    let mut readers: HashMap<String, Arc<dyn RepoReader>> = HashMap::new();
    for (i, t) in types.iter().enumerate() {
        let segment = format!("en_{t}");
        infos.push(RepoInfo { index: i, url: format!("https://content.example.invalid/unfoldingWord/{segment}"), segment: segment.clone(), resource_type: (*t).into(), lang_name: "English".into(), localized_lang_name: "English".into(), direction: "ltr".into() });
        readers.insert(segment.clone(), repo(&segment));
    }
    if with_filter {
        let (more, more_readers, _) = filter_repo_for(types, tw_mode, usfm);
        infos.extend(more);
        readers.extend(more_readers);
    }
    let labels = label_sets(&Labeler::shipped(), &p.valid);
    let out = run_core_with_readers(&raw, &infos, &[], &readers, "proposed_look", true, false, &labels, None, true).expect("the core builds the document");
    let list: Vec<&Value> = out.parts.as_array().unwrap().iter().filter(|p| p["content"].is_string()).collect();
    let contents: Vec<&str> = list.iter().map(|p| p["content"].as_str().unwrap()).collect();
    let rtl: Vec<bool> = list.iter().map(|p| p["is_rtl"].as_bool().unwrap_or(false)).collect();
    let job = doc_docx::Job { book: "Jude", title1: "t1", title2: "t2", year: 2026, parts: &contents, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: &rtl };
    let built = doc_docx::body::build(&job).expect("the docx is written");
    let xml = String::from_utf8(built.files.iter().find(|(n, _)| n == "word/document.xml").expect("the body part").1.clone()).unwrap();
    let pdf = doc_look::html::pdf_document_full(&look_body(&out.parts, false), "Jude", "t1", "t2", 2026, None, None, None, false);
    // the HTML job: structure as_built, DOC's own shapes, not the Word generator's input
    let own_out = run_core_with_readers(&raw, &infos, &[], &readers, "as_built", false, true, &labels, None, true).expect("the core builds DOC's own HTML");
    let own: String = own_out.parts.as_array().unwrap().iter().filter_map(|p| p["content"].as_str()).collect();
    let findings = out.findings.as_array().unwrap().iter().filter_map(|f| f["code"].as_str().map(str::to_string)).collect();
    Doc { xml, pdf, own, findings, warnings: built.warnings.clone() }
}

fn build(types: &[&str], tw_mode: &str, with_filter: bool) -> Doc {
    build_with(types, tw_mode, with_filter, None)
}

/// The Word file's Heading 2 paragraphs after the block's Heading 1 (one per entry), as text.
fn docx_entries(d: &Doc) -> Vec<String> {
    let mut out = Vec::new();
    for para in d.xml.split("<w:p>").skip(1) {
        if para.starts_with("<w:pPr><w:pStyle w:val=\"Heading2\"/>") {
            let end = para.find("</w:p>").unwrap();
            let mut text = String::new();
            let mut rest = &para[..end];
            while let Some(i) = rest.find("<w:t ") {
                let after = &rest[i..];
                let gt = after.find('>').unwrap();
                let close = after.find("</w:t>").unwrap();
                text.push_str(&after[gt + 1..close]);
                rest = &after[close..];
            }
            out.push(text);
        }
    }
    out
}

/// The entries of the PDF's HTML: the text of each `<h2 id="en-...">`.
fn pdf_entries(d: &Doc) -> Vec<String> {
    d.pdf.split("<h2 id=\"en-").skip(1).map(|h| h[h.find('>').unwrap() + 1..h.find("</h2>").unwrap()].to_string()).collect()
}

/// The entries of DOC's own HTML (`<h3 id="en-...">`).
fn own_entries(d: &Doc) -> Vec<String> {
    d.own.split("<h3 id=\"en-").skip(1).map(|h| h[h.find('>').unwrap() + 1..h.find("</h3>").unwrap()].to_string()).collect()
}

fn all_the_entries(d: &Doc) -> Vec<String> {
    let (w, p) = (docx_entries(d), pdf_entries(d));
    assert_eq!(w, p, "the Word file and the PDF have the same entries, in the same order");
    w
}

const WARNING: &str = "tw_used_words_without_scripture";

#[test]
fn translation_words_alone_with_the_words_used_have_the_words_of_the_chosen_book_in_the_word_file_and_in_the_pdf() {
    let all = build(&["tw"], "include", false);
    let used = build(&["tw"], "include_used", true);
    let (all_entries, used_entries) = (all_the_entries(&all), all_the_entries(&used));
    assert!(used_entries.len() > 3 && used_entries.len() < all_entries.len(), "the words of Jude are fewer than all the words: {} of {}", used_entries.len(), all_entries.len());
    assert!(used_entries.iter().any(|e| e == "Christ") && !used_entries.iter().any(|e| e == "Abimelech"), "{used_entries:?}");
    assert!(!used.findings.iter().any(|f| f == WARNING), "the scripture was read: no warning: {:?}", used.findings);
    // DOC's own HTML (the PDF with DOC_PDF_LOOK=doc, and what /documents keeps) has the same entries
    assert_eq!(own_entries(&used).len(), used_entries.len());
    // the same words as a request with the Bible printed
    let with_bible = build(&["ulb", "tw"], "include_used", false);
    assert_eq!(all_the_entries(&with_bible), used_entries, "TW alone gives the words a request with the Bible gives");
}

#[test]
fn all_the_words_are_all_the_words_in_both_and_the_scripture_is_not_read_for_them() {
    // include: the pipeline does not ask for the scripture (no filter), and the entries are the whole list in both documents
    let p = prepare(&json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "tw_mode": "include", "resource_requests": [{"lang_code": "en", "resource_type": "tw", "book_code": "jud"}]})).unwrap();
    assert!(filter_scripture(&p.valid).is_empty());
    let all = build(&["tw"], "include", false);
    let n = all_the_entries(&all).len();
    let articles: usize = ["kt", "names", "other"].iter().map(|d| std::fs::read_dir(content_root().join("en_tw/bible").join(d)).unwrap().count()).sum();
    assert_eq!(n, articles, "every article of the fixture is an entry of both documents");
    assert!(!all.findings.iter().any(|f| f == WARNING));
}

#[test]
fn the_words_used_with_no_scripture_found_are_all_the_words_and_the_warning_as_before() {
    let d = build(&["tw"], "include_used", false);
    assert_eq!(all_the_entries(&d).len(), all_the_entries(&build(&["tw"], "include", false)).len());
    assert!(d.findings.iter().any(|f| f == WARNING), "{:?}", d.findings);
}

#[test]
fn a_request_with_a_bible_reads_no_extra_scripture() {
    for mode in ["include", "include_used", "link"] {
        let p = prepare(&json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "tw_mode": mode, "resource_requests": [{"lang_code": "en", "resource_type": "ulb", "book_code": "jud"}, {"lang_code": "en", "resource_type": "tw", "book_code": "jud"}]})).unwrap();
        assert!(filter_scripture(&p.valid).is_empty(), "{mode}");
    }
    for mode in ["include", "link"] {
        let p = prepare(&json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "tw_mode": mode, "resource_requests": [{"lang_code": "en", "resource_type": "tw", "book_code": "jud"}]})).unwrap();
        assert!(filter_scripture(&p.valid).is_empty(), "{mode}");
    }
}

#[test]
fn the_books_read_for_the_words_are_the_translation_words_books_of_a_language_with_no_scripture() {
    let raw = json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "tw_mode": "include_used", "resource_requests": [
        {"lang_code": "en", "resource_type": "tn", "book_code": "jud"}, {"lang_code": "en", "resource_type": "tw", "book_code": "jud"}, {"lang_code": "en", "resource_type": "tw", "book_code": "mrk"},
        {"lang_code": "es-419", "resource_type": "ulb", "book_code": "jud"}, {"lang_code": "es-419", "resource_type": "tw", "book_code": "jud"}]});
    let p = prepare(&raw).unwrap();
    let wanted: Vec<(String, String)> = filter_scripture(&p.valid).iter().map(|(l, b)| (l.clone(), b.as_str().to_string())).collect();
    assert_eq!(wanted, vec![("en".to_string(), "jud".to_string()), ("en".to_string(), "mrk".to_string())], "Spanish prints its Bible: its words are the printed text's");
}

fn entry(url: &str, t: &str, lang: &str) -> RepoEntry {
    RepoEntry { repo_url: url.into(), resource_type: t.into(), language: Language { english_name: lang.into(), ietf_code: lang.into(), national_name: lang.into(), direction: "ltr".into() } }
}

#[test]
fn the_scripture_is_found_by_the_first_type_the_catalog_has_for_the_language() {
    let rows = vec![entry("https://git.example.invalid/x/en_ulb", "ulb", "en"), entry("https://git.example.invalid/x/fr_reg", "reg", "fr"), entry("https://git.example.invalid/x/fr_ulb", "ulb", "fr"), entry("https://git.example.invalid/x/de_tw", "tw", "de")];
    let book = doc_model::model::BookCode::parse("jud").unwrap();
    let filter = vec![("en".to_string(), book), ("fr".to_string(), book), ("de".to_string(), book), ("ko".to_string(), book)];
    let found: Vec<(usize, String, String)> = locate_filter_scripture(&filter, &rows).into_iter().map(|(n, r)| (n, r.url, r.resource_type)).collect();
    assert_eq!(found, vec![(0, "https://git.example.invalid/x/en_ulb".to_string(), "ulb".to_string()), (1, "https://git.example.invalid/x/fr_ulb".to_string(), "ulb".to_string())], "ulb first; none for de (words only) or ko (nothing)");
    let reg_only = vec![entry("https://git.example.invalid/x/fr_reg", "reg", "fr")];
    let found = locate_filter_scripture(&filter, &reg_only);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].0, found[0].1.resource_type.as_str()), (1, "reg"));
}

#[test]
fn a_chosen_book_that_uses_no_word_gives_no_entry_and_no_warning_and_both_documents_are_written() {
    let d = build_with(&["tw"], "include_used", true, Some("\\id JUD\n\\h Jude\n\\mt Jude\n\\c 1\n\\p\n\\v 1 Zzzq qqzz zzqq.\n"));
    assert!(all_the_entries(&d).is_empty(), "no word of the fixture occurs in that text");
    assert!(!d.findings.iter().any(|f| f == WARNING), "the scripture was read: {:?}", d.findings);
    assert!(own_entries(&d).is_empty());
    assert!(d.pdf.contains("</html>") && d.xml.contains("</w:body>"), "both documents are written");
    let _ = d.warnings;
}

/// Prints the table of the report (`cargo test --test tw_pdf_docx_same_entries entry_table -- --nocapture`): entries in the Word file, the PDF's HTML and DOC's own HTML.
#[test]
fn entry_table() {
    for (what, types, mode, filter) in [("before: tw only, include", &["tw"][..], "include", false), ("before: tw only, include_used", &["tw"][..], "include_used", false), ("after: tw only, include", &["tw"][..], "include", true), ("after: tw only, include_used", &["tw"][..], "include_used", true), ("ulb + tw, include_used", &["ulb", "tw"][..], "include_used", true)] {
        let d = build(types, mode, filter);
        eprintln!("{what}: docx {} pdf {} own html {} warning {}", docx_entries(&d).len(), pdf_entries(&d).len(), own_entries(&d).len(), d.findings.iter().any(|f| f == WARNING));
    }
}
