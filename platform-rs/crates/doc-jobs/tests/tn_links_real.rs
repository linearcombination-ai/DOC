#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Step-1 evidence for the TN cross-reference links: a REAL document (the English Jude fixtures under `fixtures/content`: the real ULB, the real Translation
//! Notes and the real Translation Words of unfoldingWord) is built by the core, and what a TN cross-reference and a Translation Words link in a note
//! introduction become is counted in DOC's HTML, in the PDF's source (the docx's look) and in the .docx.
//!
//! `DOC_TN_LINKS_OUT=<dir>` writes the three documents and a summary there; the test itself asserts only that the build runs.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use doc_jobs::core_stage::run_core_with_readers;
use doc_jobs::pipeline::{label_sets, look_body, prepare, RepoInfo};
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

fn repo(name: &str, extra: &[(&str, String)]) -> Arc<dyn RepoReader> {
    let root = content_root().join(name);
    let mut r = MemRepo::new();
    walk(&root, &root, &mut r);
    for (path, text) in extra {
        r = r.with(path, text);
    }
    Arc::new(r)
}

/// The real Translation Words article names (file stems under `bible/kt`, `bible/names`, `bible/other`), with their directory.
fn tw_stems() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for dir in ["kt", "names", "other"] {
        let mut names: Vec<String> = std::fs::read_dir(content_root().join("en_tw/bible").join(dir)).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".md")).collect();
        names.sort();
        out.extend(names.into_iter().map(|n| (dir.to_string(), n.trim_end_matches(".md").to_string())));
    }
    out
}

/// What the real Jude notes lack: a note intro that links every real Translation Words article, and note text with every shape of reference to another note.
fn probe_notes() -> Vec<(&'static str, String)> {
    let real = std::fs::read_to_string(content_root().join("en_tn/jud/front/intro.md")).unwrap();
    let mut intro = real;
    intro.push_str("\n\n## Words\n\n");
    for (dir, stem) in tw_stems().iter().take(60) {
        intro.push_str(&format!("* [[rc://en/tw/dict/bible/{dir}/{stem}]]\n"));
    }
    // one reference to another note on each line (a line with several is read by the transformers' non-greedy patterns as one)
    let note = [
        "A parenthesised reference to a note that exists: ([Jude 1:4](../01/04.md)).",
        "A reference without parentheses to a note that exists: see [Jude 1:5](../05.md).",
        "A parenthesised reference to a note that does not exist: ([Jude 1:99](../01/99.md)).",
        "A reference to a book that is not requested: ([Luke 1:5](../../luk/01/05.md)).",
        "A reference with the book to a note that exists: ([Jude 1:6](../../jud/01/06.md)).",
        "A reference with the rc form: [Jude 1:7](rc://en/tn/help/jud/01/07).",
        "A reference with the rc form to a missing note: [Jude 1:98](rc://en/tn/help/jud/01/98).",
    ]
    .join("\n\n")
        + "\n";
    vec![("jud/front/intro.md", intro), ("jud/01/03.md", note)]
}

/// `(request resource types, ...)` to the core's result: parts and findings, in the structure the docx reads or DOC's own.
fn core(types: &[&str], structure: &str, tw_mode: Option<&str>, probe: bool, xref_links: bool) -> (Value, Value) {
    let resources: Vec<Value> = types.iter().map(|t| json!({"lang_code": "en", "resource_type": t, "book_code": "jud"})).collect();
    let mut raw = json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "resource_requests": resources});
    if let Some(m) = tw_mode {
        raw["tw_mode"] = json!(m);
    }
    let p = prepare(&raw).unwrap();
    let mut infos = Vec::new();
    let mut readers: HashMap<String, Arc<dyn RepoReader>> = HashMap::new();
    for (i, t) in types.iter().enumerate() {
        let segment = format!("en_{t}");
        infos.push(RepoInfo { index: i, url: format!("https://content.example.invalid/unfoldingWord/{segment}"), segment: segment.clone(), resource_type: (*t).into(), lang_name: "English".into(), localized_lang_name: "English".into(), direction: "ltr".into() });
        let extra: Vec<(&str, String)> = if probe && *t == "tn" { probe_notes() } else { Vec::new() };
        readers.insert(segment.clone(), repo(&segment, &extra));
    }
    let labels = label_sets(&Labeler::shipped(), &p.valid);
    let html_shapes = structure == "as_built";
    let out = run_core_with_readers(&raw, &infos, &[], &readers, structure, !html_shapes, html_shapes, &labels, None, xref_links).expect("the core builds the document");
    (out.parts, out.findings)
}

fn hrefs(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find("<a ") {
        let tag_end = rest[i..].find('>').map_or(rest.len(), |j| i + j);
        let tag = &rest[i..tag_end];
        if let Some(h) = tag.find("href=\"") {
            let v = &tag[h + 6..];
            out.push(v[..v.find('"').unwrap_or(v.len())].to_string());
        }
        rest = &rest[tag_end..];
    }
    out
}

fn ids(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find(" id=\"") {
        let v = &rest[i + 5..];
        let j = v.find('"').unwrap_or(v.len());
        out.push(v[..j].to_string());
        rest = &v[j..];
    }
    out
}

/// A relative link of a note to another note, as the probe notes write them (`../01/04.md`, `../05.md`, `../../luk/01/05.md`). The links between the Translation Words
/// articles themselves (`../kt/priest.md`) are not notes' links: the decision is about the notes, they are not touched (a limit named in the report).
fn has_note_relative_link(html: &str) -> bool {
    ["href=\"../01/", "href=\"../05.md", "href=\"../../"].iter().any(|p| html.contains(p))
}

fn content(parts: &Value) -> String {
    parts.as_array().unwrap().iter().filter_map(|p| p["content"].as_str()).collect::<Vec<_>>().join("")
}

fn summarize(label: &str, html: &str) -> Value {
    let links = hrefs(html);
    let defined: std::collections::BTreeSet<String> = ids(html).into_iter().collect();
    let internal: Vec<&String> = links.iter().filter(|h| h.starts_with('#')).collect();
    let live = internal.iter().filter(|h| defined.contains(&h[1..])).count();
    let dead: Vec<String> = internal.iter().filter(|h| !defined.contains(&h[1..])).map(|h| h.to_string()).collect();
    let tn = internal.iter().filter(|h| h.contains("-ch-")).count();
    json!({"label": label, "links_total": links.len(), "internal": internal.len(), "tn_xref_internal": tn, "internal_live": live, "internal_dead": dead.len(), "dead_samples": dead.iter().take(5).collect::<Vec<_>>(), "literal_brackets": html.matches("](#").count(), "ids_defined": defined.len()})
}

#[test]
fn a_real_jude_document_reports_what_its_links_become() {
    let out_dir = std::env::var("DOC_TN_LINKS_OUT").ok().map(PathBuf::from);
    let mut summary = BTreeMap::new();
    for (name, types, tw_mode, probe) in [
        ("ulb_tn", vec!["ulb", "tn"], None, false),
        ("ulb_tn_tw", vec!["ulb", "tn", "tw"], None, false),
        ("probe_ulb_tn", vec!["ulb", "tn"], None, true),
        ("probe_ulb_tn_tw_link", vec!["ulb", "tn", "tw"], Some("link"), true),
        ("probe_ulb_tn_tw_include", vec!["ulb", "tn", "tw"], Some("include"), true),
        ("probe_ulb_tn_tw_include_used", vec!["ulb", "tn", "tw"], Some("include_used"), true),
    ] {
        let links = std::env::var("DOC_TN_LINKS_OFF").is_err();
        let (doc_parts, doc_findings) = core(&types, "as_built", tw_mode, probe, links);
        let (look_parts, look_findings) = core(&types, "proposed_look", tw_mode, probe, links);
        let html = content(&doc_parts);
        let look = look_body(&look_parts, false);
        let mut entry = json!({
            "html": summarize("DOC's HTML (the html output and the PDF with pdf_look=doc)", &html),
            "pdf_look_source": summarize("the PDF's source in the docx's look (default)", &look),
            "findings": look_findings.as_array().unwrap().iter().filter(|f| f["code"].as_str().is_some_and(|c| c.starts_with("xref"))).cloned().collect::<Vec<_>>(),
            "html_findings": doc_findings.as_array().unwrap().iter().filter(|f| f["code"].as_str().is_some_and(|c| c.starts_with("xref"))).count(),
        });
        // the .docx, from the parts the production job gives the writer
        let strings: Vec<String> = look_parts.as_array().unwrap().iter().filter_map(|p| p["content"].as_str().map(str::to_string)).collect();
        let refs: Vec<&str> = strings.iter().map(String::as_str).collect();
        let job = doc_docx::Job { book: "Jude", title1: "t1", title2: "t2", year: 2026, parts: &refs, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: &[] };
        let (bytes, built) = doc_docx::build_docx(&job).expect("the docx is written");
        entry["docx"] = json!({"links_internal": built.links_internal, "links_external": built.links_external, "warnings": built.warnings});
        if let Some(dir) = &out_dir {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join(format!("{name}.docx")), &bytes).unwrap();
            std::fs::write(dir.join(format!("{name}.html")), &html).unwrap();
            std::fs::write(dir.join(format!("{name}.look.html")), &look).unwrap();
            std::fs::write(dir.join(format!("{name}.findings.json")), serde_json::to_vec_pretty(&look_findings).unwrap()).unwrap();
        }
        summary.insert(name.to_string(), entry);
    }
    let text = serde_json::to_string_pretty(&summary).unwrap();
    eprintln!("{text}");
    if let Some(dir) = &out_dir {
        std::fs::write(dir.join("summary.json"), text).unwrap();
    }
}

#[test]
fn the_class_the_docx_writer_looks_for_is_the_one_the_readers_write_and_the_print_rule_names() {
    assert_eq!(doc_docx::body::XREF_CLASS, doc_model::model::XREF_CLASS);
    assert!(doc_model::model::XREF_PRINT_CSS.contains(&format!("a.{}", doc_model::model::XREF_CLASS)));
    assert!(doc_look::css::look_css().contains(doc_model::model::XREF_PRINT_CSS), "the PDF's look has the rule");
    assert!(doc_jobs::html::with_xref_css("<head></head>").contains(doc_model::model::XREF_PRINT_CSS), "DOC's own HTML has the rule");
}

// ---------------------------------------------------------------------------------------------------------------------------------------------------------------
// the decision's tests, on the same real Jude document

fn docx_of(parts: &Value) -> (String, doc_docx::Built) {
    let strings: Vec<String> = parts.as_array().unwrap().iter().filter_map(|p| p["content"].as_str().map(str::to_string)).collect();
    let refs: Vec<&str> = strings.iter().map(String::as_str).collect();
    let job = doc_docx::Job { book: "Jude", title1: "t1", title2: "t2", year: 2026, parts: &refs, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: &[] };
    let built = doc_docx::body::build(&job).expect("the docx is written");
    let xml = String::from_utf8(built.files.iter().find(|(n, _)| n == "word/document.xml").expect("the body part").1.clone()).unwrap();
    (xml, built)
}

fn xref_findings(findings: &Value) -> Vec<&Value> {
    findings.as_array().unwrap().iter().filter(|f| f["code"] == "xref_dead_in_output").collect()
}

const LINK_1_8: &str = "<a class=\"doc-xref\" href=\"#en-065-ch-001-v-008\">Jude 1:8</a>";

#[test]
fn a_real_jude_document_has_a_working_link_where_the_note_is_in_the_document() {
    for structure in ["as_built", "proposed_look"] {
        let (parts, findings) = core(&["ulb", "tn"], structure, None, false, true);
        let html = content(&parts);
        // the real note of Jude 1:10 refers to Jude 1:8 and the real note of Jude 1:8 is in the document: a marked link to an id that a heading carries
        assert!(html.contains(LINK_1_8), "{structure}: {html}");
        assert!(html.contains("id=\"en-065-ch-001-v-008\""), "{structure}");
        assert!(xref_findings(&findings).is_empty(), "{structure}: a live link says nothing: {findings}");
        let s = summarize("x", &html);
        assert_eq!((s["internal_live"].as_u64(), s["internal_dead"].as_u64()), (s["internal"].as_u64(), Some(0)), "{structure}: {s}");
    }
}

#[test]
fn in_word_the_working_link_is_a_hyperlink_to_a_bookmark_and_has_no_style() {
    let (parts, _) = core(&["ulb", "tn"], "proposed_look", None, false, true);
    let (xml, built) = docx_of(&parts);
    let bm = doc_docx::body::bookmark_name("en-065-ch-001-v-008");
    assert!(xml.contains(&format!("w:name=\"{bm}\"")), "the bookmark at the note");
    let at = xml.find(&format!("<w:hyperlink w:anchor=\"{bm}\" w:history=\"1\">")).expect("the hyperlink");
    let link = &xml[at..xml[at..].find("</w:hyperlink>").unwrap() + at];
    assert!(link.contains("Jude 1:8") && !link.contains("w:rStyle") && !link.contains("<w:u") && !link.contains("<w:color"), "{link}");
    assert!(built.links_internal >= 1 && !built.warnings.iter().any(|w| w.contains("internal link")), "{:?}", built.warnings);
}

#[test]
fn the_pdf_and_the_html_carry_the_same_anchor_and_a_rule_with_no_underline_and_no_colour() {
    let (look_parts, _) = core(&["ulb", "tn"], "proposed_look", None, false, true);
    let look = look_body(&look_parts, false);
    assert!(look.contains(LINK_1_8) && look.contains("id=\"en-065-ch-001-v-008\""));
    let doc = doc_look::html::pdf_document_dir(&look, "Jude", "t1", "t2", 2026, None, None, false);
    assert!(doc.contains("a.doc-xref, a.doc-xref:visited { color: inherit; text-decoration: none; }"), "the PDF's look has the rule");
    let (doc_parts, _) = core(&["ulb", "tn"], "as_built", None, false, true);
    assert!(content(&doc_parts).contains(LINK_1_8), "DOC's own HTML has the same anchor");
    assert!(doc_jobs::html::with_xref_css("<head><style>a { text-decoration: underline; }</style></head>").contains("a.doc-xref"));
}

#[test]
fn a_link_whose_target_is_not_in_the_document_is_its_text_and_one_finding_per_resource_says_so() {
    // the probe notes refer to notes that are not there (Jude 1:98 and 1:99, a Luke note, a file path), and the introduction links sixty real words, which
    // the document does not carry in `include_used`
    let (parts, findings) = core(&["ulb", "tn", "tw"], "proposed_look", Some("include_used"), true, true);
    let html = content(&parts);
    assert!(!has_note_relative_link(&html) && !html.contains("](#"), "{html}");
    for text in ["Jude 1:98", "Jude 1:99", "Luke 1:5"] {
        assert!(html.contains(text), "the link text {text} stays");
    }
    let dead = xref_findings(&findings);
    let got: Vec<(&str, &str, u64)> = dead.iter().map(|f| (f["lang"].as_str().unwrap(), f["resource"].as_str().unwrap(), f["count"].as_u64().unwrap())).collect();
    assert_eq!(got.iter().map(|(l, r, _)| (*l, *r)).collect::<Vec<_>>(), vec![("en", "tn"), ("en", "tw")], "one finding per language and resource type, not one per link: {dead:?}");
    assert!(got[0].2 >= 4, "{got:?}");
    assert!(got[1].2 >= 40, "most of the sixty words are not in the document: {got:?}");
    for f in &dead {
        assert!(f["samples"].as_array().unwrap().len() <= 3 && !f["samples"].as_array().unwrap().is_empty());
        assert_eq!(f["severity"], "info");
        assert!(f["message"].as_str().unwrap().contains("could not be made") && f["detail"] == f["message"], "{f}");
    }
    // the link text is in the Word document too, as plain text
    let (xml, built) = docx_of(&parts);
    // (the links between the Translation Words articles themselves are the readers' own anchors, not the notes' links: Word leaves those without a target as text and says so)
    assert!(xml.contains("Jude 1:99") && !built.warnings.iter().any(|w| w.contains("internal link") && w.contains("#en-065-ch-")), "{:?}", built.warnings);
}

#[test]
fn in_the_default_words_mode_every_words_link_of_an_introduction_is_text_and_counted() {
    // `tw_mode` link (what the product asks for unless told otherwise) puts no definitions in the document, so no entry is a target
    let (parts, findings) = core(&["ulb", "tn", "tw"], "proposed_look", Some("link"), true, true);
    let html = content(&parts);
    assert!(!html.contains("href=\"#en-abomination\"") && html.contains("abomination"));
    let tw: Vec<&Value> = xref_findings(&findings).into_iter().filter(|f| f["resource"] == "tw").collect();
    assert_eq!(tw.len(), 1);
    assert_eq!(tw[0]["count"], 60, "the sixty links of the introduction");
}

#[test]
fn the_off_setting_gives_a_document_with_no_cross_reference_link_and_no_finding() {
    for structure in ["as_built", "proposed_look"] {
        let (parts, findings) = core(&["ulb", "tn", "tw"], structure, Some("include"), true, false);
        let html = content(&parts);
        assert!(!html.contains("doc-xref") && !html.contains("-ch-001-v-008\""), "{structure}");
        assert!(!has_note_relative_link(&html), "{structure}");
        assert!(html.contains("Jude 1:8") && html.contains("abomination"), "the words of the links are there");
        assert!(xref_findings(&findings).is_empty(), "{structure}: {findings}");
        // the notes carry no ids that nothing points at
        assert!(!html.contains("id=\"en-065-ch-001"), "{structure}");
    }
    let (parts, _) = core(&["ulb", "tn"], "proposed_look", None, false, false);
    let (xml, built) = docx_of(&parts);
    assert!(!xml.contains(&doc_docx::body::bookmark_name("en-065-ch-001-v-008")) && !built.warnings.iter().any(|w| w.contains("internal link")));
}

#[test]
fn the_words_of_the_document_are_the_same_with_the_links_on_and_off() {
    let text = |parts: &Value| {
        let mut out = String::new();
        let mut in_tag = false;
        for c in content(parts).chars() {
            match c {
                '<' => in_tag = true,
                '>' => in_tag = false,
                _ if !in_tag => out.push(c),
                _ => {}
            }
        }
        out
    };
    for mode in ["link", "include"] {
        let on = text(&core(&["ulb", "tn", "tw"], "proposed_look", Some(mode), true, true).0);
        let off = text(&core(&["ulb", "tn", "tw"], "proposed_look", Some(mode), true, false).0);
        assert_eq!(on, off, "{mode}");
    }
}

#[test]
fn two_counts_of_one_language_and_resource_merge_into_one_finding_with_three_samples() {
    let f = |count: u64, samples: &[&str]| json!({"code": "xref_dead_in_output", "severity": "info", "lang": "en", "resource": "tn", "count": count, "samples": samples});
    let mut list = vec![json!({"code": "other"}), f(2, &["a", "b"]), json!({"code": "later"}), f(3, &["b", "c", "d"]), json!({"code": "xref_dead_in_output", "severity": "info", "lang": "es", "resource": "tw", "count": 1, "samples": ["w"]})];
    doc_jobs::pipeline::merge_xref_findings(&mut list);
    let codes: Vec<&str> = list.iter().map(|f| f["code"].as_str().unwrap()).collect();
    assert_eq!(codes, vec!["other", "xref_dead_in_output", "xref_dead_in_output", "later"], "the merged findings stand where the first of them stood");
    assert_eq!((list[1]["lang"].as_str(), list[1]["resource"].as_str(), list[1]["count"].as_u64()), (Some("en"), Some("tn"), Some(5)));
    assert_eq!(list[1]["samples"], json!(["a", "b", "c"]));
    assert_eq!((list[2]["lang"].as_str(), list[2]["count"].as_u64()), (Some("es"), Some(1)));
    assert!(list[1]["message"].as_str().unwrap().starts_with("5 link(s) in the Translation Notes of en"), "{}", list[1]["message"]);
}
