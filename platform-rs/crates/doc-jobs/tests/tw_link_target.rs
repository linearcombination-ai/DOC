#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! A Translation Words link of a chapter's list goes to the entry of its own word in the Word file, with the REAL core, the look and the Word writer, over es-419-shaped
//! articles. es-419's repository has an article `groan (3).md`: a space and brackets in the file stem made the entry's id `es-419-groan (3)`, the look cut it at the space
//! (`id="es-419-groan`, the quote never closed), and the Word writer took the entries after it, up to the next quote that balanced, for the attributes of one heading. Those
//! entries were missing from the Word file, and every id they had (`es-419-name`, `es-419-time`, ...) sat on the heading that came after them (the captain's hand test: the
//! link "Nombre" went to "Pagano", "Tiempo" to "culpa"; the PDF was right). Asked here, on the Word file: every article is a Heading 2, every link of the list has its bookmark on
//! the Heading 2 of its own word, no bookmark is on another one, and the writer has nothing to say.

use std::collections::HashMap;
use std::sync::Arc;

use doc_jobs::core_stage::run_core_with_readers;
use doc_jobs::pipeline::{label_sets, prepare, RepoInfo};
use doc_l10n::Labeler;
use doc_lookup::reader::{MemRepo, RepoReader};
use serde_json::{json, Value};

/// (file, title line, the word the Bible has).
const ARTICLES: &[(&str, &str, &str)] = &[
    ("bible/other/groan (3).md", "# Gemido", "gemido"),
    ("bible/other/groan.md", "# Gemir", "gemir"),
    ("bible/other/genealogy.md", "# Genealogía", "genealogía"),
    ("bible/kt/name.md", "# Nombre, nombres", "nombre"),
    ("bible/other/time.md", "# Tiempo", "tiempo"),
    ("bible/other/pagan.md", "# Pagano, Gentil", "pagano"),
    ("bible/other/guilt.md", "# culpa, culpable", "culpa"),
    ("bible/kt/angel.md", "# Ángel, ángeles", "ángel"),
    ("bible/other/ox (animal).md", "# Buey (animal)", "buey (animal)"),
];

fn repos() -> (Vec<RepoInfo>, HashMap<String, Arc<dyn RepoReader>>) {
    let mut tw = MemRepo::new().with("manifest.yaml", "dublin_core:\n  conformsto: 'rc0.2'\n");
    for (file, title, _) in ARTICLES {
        tw = tw.with(file, &format!("{title}\n\n## Definición:\n\nTexto del artículo.\n\n* Un punto\n* Otro punto\n\n## Sugerencias de traducción:\n\n1. Una\n1. Otra\n"));
    }
    let verses: String = ARTICLES.iter().enumerate().map(|(i, (_, _, w))| format!("\\v {} Una palabra: {w}.\n", i + 1)).collect();
    let usfm = format!("\\id MAT\n\\ide UTF-8\n\\h Mateo\n\\toc1 Mateo\n\\toc2 Mateo\n\\toc3 mat\n\\mt1 Mateo\n\n\\c 1\n\\p\n{verses}");
    let ulb = MemRepo::new().with("41-MAT.usfm", &usfm);
    let mut infos = Vec::new();
    let mut readers: HashMap<String, Arc<dyn RepoReader>> = HashMap::new();
    for (i, (t, repo)) in [("ulb", ulb), ("tw", tw)].into_iter().enumerate() {
        let segment = format!("es-419_{t}");
        infos.push(RepoInfo { index: i, url: format!("https://content.example.invalid/{segment}"), segment: segment.clone(), resource_type: t.into(), lang_name: "Español".into(), localized_lang_name: "Español".into(), direction: "ltr".into() });
        readers.insert(segment, Arc::new(repo));
    }
    (infos, readers)
}

struct Doc {
    xml: String,
    warnings: Vec<String>,
}

fn build(mode: &str) -> Doc {
    let raw = json!({"assembly_strategy_kind": "blo", "document_request_source": "ui", "tw_mode": mode,
                     "resource_requests": [{"lang_code": "es-419", "resource_type": "ulb", "book_code": "mat"}, {"lang_code": "es-419", "resource_type": "tw", "book_code": "mat"}]});
    let p = prepare(&raw).unwrap();
    let (infos, readers) = repos();
    let labels = label_sets(&Labeler::shipped(), &p.valid);
    let out = run_core_with_readers(&raw, &infos, &[], &readers, "proposed_look", true, false, &labels, None, true).expect("the core builds the document");
    let list: Vec<&Value> = out.parts.as_array().unwrap().iter().filter(|p| p["content"].is_string()).collect();
    let contents: Vec<&str> = list.iter().map(|p| p["content"].as_str().unwrap()).collect();
    let rtl: Vec<bool> = list.iter().map(|p| p["is_rtl"].as_bool().unwrap_or(false)).collect();
    let job = doc_docx::Job { book: "Mateo", title1: "t1", title2: "t2", year: 2026, parts: &contents, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: &rtl };
    let built = doc_docx::body::build(&job).expect("the docx is written");
    let xml = String::from_utf8(built.files.iter().find(|(n, _)| n == "word/document.xml").expect("the body part").1.clone()).unwrap();
    Doc { xml, warnings: built.warnings.clone() }
}

/// Every paragraph as (style, text, the names of the bookmarks it starts, the anchors of its hyperlinks with their texts).
type Para = (String, String, Vec<String>, Vec<(String, String)>);

fn paragraphs(xml: &str) -> Vec<Para> {
    let mut out = Vec::new();
    for para in xml.split("<w:p>").skip(1) {
        let para = &para[..para.find("</w:p>").unwrap()];
        let style = para.find("w:pStyle w:val=\"").map(|i| &para[i + 16..]).map(|s| s[..s.find('"').unwrap()].to_string()).unwrap_or_default();
        let text_of = |s: &str| {
            let mut text = String::new();
            let mut rest = s;
            while let Some(i) = rest.find("<w:t ") {
                let after = &rest[i..];
                text.push_str(&after[after.find('>').unwrap() + 1..after.find("</w:t>").unwrap()]);
                rest = &after[after.find("</w:t>").unwrap()..];
            }
            text
        };
        let marks: Vec<String> = para.split("<w:bookmarkStart ").skip(1).map(|s| s.split("w:name=\"").nth(1).unwrap().split('"').next().unwrap().to_string()).collect();
        let links: Vec<(String, String)> = para
            .split("<w:hyperlink ")
            .skip(1)
            .filter_map(|s| {
                let anchor = s.split("w:anchor=\"").nth(1)?.split('"').next()?.to_string();
                Some((anchor, text_of(&s[..s.find("</w:hyperlink>")?])))
            })
            .collect();
        out.push((style, text_of(para), marks, links));
    }
    out
}

fn fold(s: &str) -> String {
    s.to_lowercase().replace('á', "a").replace('í', "i").replace('é', "e")
}

#[test]
fn every_article_is_an_entry_of_the_word_file_and_every_list_link_goes_to_its_own_word() {
    for mode in ["include", "include_used"] {
        let d = build(mode);
        let paras = paragraphs(&d.xml);
        let entries: Vec<&Para> = paras.iter().filter(|p| p.0 == "Heading2" && p.1 != "Mateo").collect();
        // the articles: each is there once, by its title
        for (file, title, _) in ARTICLES {
            let want = title.trim_start_matches("# ");
            assert_eq!(entries.iter().filter(|p| p.1 == want).count(), 1, "{mode}: the entry {want:?} ({file}) is in the Word file: {:?}", entries.iter().map(|p| p.1.as_str()).collect::<Vec<_>>());
        }
        // the links of the chapter's list
        let list: Vec<&(String, String)> = paras.iter().filter(|p| p.0 == "Normal" && p.3.len() > 3).flat_map(|p| p.3.iter()).filter(|(a, _)| !a.starts_with("b_use_")).collect();
        assert_eq!(list.len(), ARTICLES.len(), "{mode}: a link for each word: {list:?}");
        for (anchor, word) in list {
            let holders: Vec<&&Para> = entries.iter().filter(|p| p.2.contains(anchor)).collect();
            assert_eq!(holders.len(), 1, "{mode}: the link {word:?} goes to bookmark {anchor}, which {} entries have", holders.len());
            let words: Vec<String> = holders[0].1.split(',').map(|w| fold(w.trim())).collect();
            assert!(words.contains(&fold(word)) || fold(&holders[0].1).starts_with(&fold(word)), "{mode}: the link {word:?} goes to the entry {:?}", holders[0].1);
        }
        assert!(d.warnings.is_empty(), "{mode}: the writer has nothing to say: {:?}", d.warnings);
    }
}
