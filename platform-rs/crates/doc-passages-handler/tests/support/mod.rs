//! Helpers shared by the writer tests: a job from hand-made passages, and a reader of the produced docx's body.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use doc_docx::package::read_parts;
use doc_passages::planner::{column_widths_on, plan_row_on, Page};
use doc_passages::{JobCell, JobParagraph, JobRow, NowParts, PassagesDocJob, Run};

pub struct P {
    pub reference: String,
    pub available: bool,
    pub paragraphs: Vec<JobParagraph>,
}

fn para(runs: Vec<Run>) -> JobParagraph {
    JobParagraph { runs }
}

/// `_verse(n)` of DOC's test: one paragraph, the marker and "Verse n text."
pub fn verse(n: usize) -> Vec<JobParagraph> {
    vec![para(vec![Run::Marker(n.to_string()), Run::Text(format!("Verse {n} text."))])]
}

/// `_poetry(n)`: the marker and `n` lines, each its own paragraph (the first carries the marker).
pub fn poetry(n: usize) -> Vec<JobParagraph> {
    (0..n).map(|i| if i == 0 { para(vec![Run::Marker("1".into()), Run::Text(format!("Line {i} of poem"))]) } else { para(vec![Run::Text(format!("Line {i} of poem"))]) }).collect()
}

/// `_prose(n_chars)`: one paragraph of about `n_chars` characters.
pub fn prose(n_chars: usize) -> Vec<JobParagraph> {
    vec![para(vec![Run::Marker("1".into()), Run::Text("word ".repeat(n_chars / 5).trim_end().to_string())])]
}

pub fn passage(reference: &str, paragraphs: Vec<JobParagraph>) -> P {
    P { reference: reference.into(), available: true, paragraphs }
}

pub fn unavailable(reference: &str) -> P {
    P { reference: reference.into(), available: false, paragraphs: Vec::new() }
}

fn cell(p: &P) -> JobCell {
    JobCell { reference_text: p.reference.clone(), is_available: p.available, paragraphs: p.paragraphs.clone(), no_text_note: None }
}

/// A job as the core would make it from these passages, planned on **Python's page**: DOC's 16 keep-together tests were written for it (their lengths sit on
/// its limits), so the ported tests keep it. The planner's own page is the DOC look's ([`job_on`] with [`Page::DOC_LOOK`], what `build_job` uses).
pub fn job(lang0: &[P], lang1: &[P]) -> PassagesDocJob {
    job_on(Page::PYTHON, lang0, lang1)
}

/// The planner's decisions over the paragraphs the writer emits, on `page`.
pub fn job_on(page: Page, lang0: &[P], lang1: &[P]) -> PassagesDocJob {
    let has_lang1 = !lang1.is_empty();
    let widths = column_widths_on(page, has_lang1);
    let rows: Vec<JobRow> = lang0
        .iter()
        .enumerate()
        .map(|(i, p0)| {
            let mut cells = vec![Some(cell(p0))];
            if has_lang1 {
                cells.push(Some(cell(&lang1[i])));
            }
            let lengths: Vec<(usize, Vec<usize>)> = cells
                .iter()
                .enumerate()
                .filter_map(|(col, c)| {
                    c.as_ref().map(|c| {
                        let mut l = vec![c.reference_text.chars().count()];
                        l.extend(c.paragraphs.iter().map(JobParagraph::len));
                        (col, l)
                    })
                })
                .collect();
            let refs: Vec<(usize, &[usize])> = lengths.iter().map(|(c, l)| (*c, l.as_slice())).collect();
            JobRow { plan: plan_row_on(page, &refs, &widths, i), cells }
        })
        .collect();
    PassagesDocJob {
        version: 1,
        title_text: None,
        header_text: if has_lang1 { "Passages: English/French".into() } else { "Passages: English".into() },
        footer_text: "Generated on 2026-11-26 12:00:00".into(),
        now: NowParts { year: 2026, month: 11, day: 26, hour: 12, minute: 0, second: 0 },
        has_lang1,
        column_widths: widths,
        rows,
        empty_verse_languages: Vec::new(),
        verse_notices: Vec::new(),
        compat: Vec::new(),
        rtl: Default::default(),
    }
}

/// The text of a part of the package.
pub fn part(docx: &[u8], name: &str) -> String {
    String::from_utf8(read_parts(docx).unwrap().into_iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("no part {name}")).1).unwrap()
}

pub const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

pub fn is<'a, 'b>(n: roxmltree::Node<'a, 'b>, local: &str) -> bool {
    n.is_element() && n.tag_name().name() == local && n.tag_name().namespace() == Some(W)
}

pub fn kids<'a, 'b>(n: roxmltree::Node<'a, 'b>, local: &'static str) -> Vec<roxmltree::Node<'a, 'b>> {
    n.children().filter(|c| is(*c, local)).collect()
}

pub fn text(p: roxmltree::Node) -> String {
    p.descendants().filter(|n| is(*n, "t")).filter_map(|n| n.text()).collect()
}

/// `paragraph has <w:pPr><w:tag/>`
pub fn has(p: roxmltree::Node, tag: &str) -> bool {
    kids(p, "pPr").first().is_some_and(|ppr| ppr.children().any(|c| is(c, tag)))
}

pub fn cant_split(tr: roxmltree::Node) -> bool {
    kids(tr, "trPr").first().is_some_and(|pr| pr.children().any(|c| is(c, "cantSplit")))
}

// ---------------------------------------------------------------------------------------------------------------------------------------------
// The oracle: the 18 requests of the core experiment (`fixtures/stet-passages/passages_oracle.json.gz`) with the passages DOC's Python built.
// ---------------------------------------------------------------------------------------------------------------------------------------------

use std::io::Read;
use std::path::PathBuf;

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

pub fn fixture(name: &str) -> serde_json::Value {
    let path = repo_root().join("platform-rs/fixtures/stet-passages").join(name);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut text = String::new();
    flate2::read::GzDecoder::new(bytes.as_slice()).read_to_string(&mut text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn decode(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

fn collapse(s: &str) -> String {
    let mut out = String::new();
    let mut ws = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !ws {
                out.push(' ');
            }
            ws = true;
        } else {
            out.push(c);
            ws = false;
        }
    }
    out
}

/// What `html4docx` made of a passage's HTML, for the HTML DOC's verse maps hold (`span`, `sup.versemarker`, `div`/`p`, `br`), as the 15 documents of the core
/// experiment show it: a `div` or `p` starts a paragraph **even when nothing follows it** (a `<div> </div>` is an empty paragraph, no run at all), text and
/// the verse number in `sup` open a paragraph when none is open, text runs keep their edge spaces (white space collapsed; a white-space-only string opens no
/// run in an empty paragraph), `br` is a line break in the paragraph. The end of a `div` ends nothing: the text after it carries on in its paragraph.
pub fn html_paragraphs(html: &str) -> Vec<JobParagraph> {
    let mut out: Vec<JobParagraph> = Vec::new();
    let mut cur: Vec<Run> = Vec::new();
    let mut open = false;
    let mut in_sup = false;
    let mut rest = html;
    let text = |t: &str, cur: &mut Vec<Run>, open: &mut bool, in_sup: bool| {
        let t = collapse(&decode(t));
        if t.is_empty() || (t.trim().is_empty() && cur.is_empty()) {
            return;
        }
        *open = true;
        cur.push(if in_sup { Run::Marker(t) } else { Run::Text(t) });
    };
    while !rest.is_empty() {
        match rest.find('<') {
            None => {
                text(rest, &mut cur, &mut open, in_sup);
                break;
            }
            Some(i) => {
                text(&rest[..i], &mut cur, &mut open, in_sup);
                let after = &rest[i + 1..];
                let j = after.find('>').expect("a tag that closes");
                let tag = &after[..j];
                rest = &after[j + 1..];
                let closing = tag.starts_with('/');
                let name: String = tag.trim_start_matches('/').chars().take_while(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
                match (name.as_str(), closing) {
                    ("div" | "p", false) => {
                        if open {
                            out.push(JobParagraph { runs: std::mem::take(&mut cur) });
                        }
                        open = true;
                    }
                    ("sup", c) => in_sup = !c,
                    ("br", _) => {
                        open = true;
                        cur.push(Run::Text("\n".into()));
                    }
                    _ => {}
                }
            }
        }
    }
    if open {
        out.push(JobParagraph { runs: cur });
    }
    out
}
pub mod usfm;
