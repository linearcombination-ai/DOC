//! The all-66-books test (captain's item 1): add every book of the Bible for each language (default `ceb` and `en`), with every resource type
//! each language offers for each book, as one document request, and assert a valid document with every book present.
//!
//! It mirrors what the wizard does: the books a language has (`/book_codes_for_lang/{lang}`), then the resource types for each of those books
//! (`/resource_types/{lang}/{book}`), then one request with all of it. It is slow on purpose (the largest request the API takes) and runs as its own job.
use crate::api::Api;
use crate::checks;
use futures::stream::{self, StreamExt};
use serde_json::{json, Value};
use std::io::Read;

/// DOC's `BOOK_NAMES` keys in canonical order: position + 1 is the book number in the HTML ids (`en-065-ch-001-v-008` is Jude).
pub const BOOKS: [&str; 66] = [
    "gen", "exo", "lev", "num", "deu", "jos", "jdg", "rut", "1sa", "2sa", "1ki", "2ki", "1ch", "2ch", "ezr", "neh", "est", "job", "psa", "pro", "ecc", "sng", "isa", "jer", "lam",
    "ezk", "dan", "hos", "jol", "amo", "oba", "jon", "mic", "nam", "hab", "zep", "hag", "zec", "mal", "mat", "mrk", "luk", "jhn", "act", "rom", "1co", "2co", "gal", "eph", "php",
    "col", "1th", "2th", "1ti", "2ti", "tit", "phm", "heb", "jas", "1pe", "2pe", "1jn", "2jn", "3jn", "jud", "rev",
];

#[derive(Debug, Clone)]
pub struct Selection {
    pub lang: String,
    pub book: String,
    pub book_name: String,
    pub types: Vec<String>,
}

fn pairs(v: &Value) -> Vec<(String, String)> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    let code = p.get(0)?.as_str()?.to_string();
                    Some((code, p.get(1).and_then(Value::as_str).unwrap_or("").to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The books and resource types each language offers.
pub async fn discover(api: &Api, langs: &[String]) -> Result<Vec<Selection>, String> {
    let mut out = Vec::new();
    for lang in langs {
        let (status, v) = api.get_json(&format!("/book_codes_for_lang/{lang}")).await?;
        if status != 200 {
            return Err(format!("/book_codes_for_lang/{lang}: HTTP {status}"));
        }
        let books = pairs(&v);
        let wanted: Vec<(String, String)> = BOOKS.iter().filter_map(|b| books.iter().find(|(c, _)| c == b).cloned()).collect();
        let found: Vec<Result<Selection, String>> = stream::iter(wanted)
            .map(|(book, name)| async move {
                let (status, v) = api.get_json(&format!("/resource_types/{lang}/{book}")).await?;
                if status != 200 {
                    return Err(format!("/resource_types/{lang}/{book}: HTTP {status}"));
                }
                Ok(Selection { lang: lang.clone(), book, book_name: name, types: pairs(&v).into_iter().map(|(c, _)| c).collect() })
            })
            .buffered(16)
            .collect()
            .await;
        for s in found {
            out.push(s?);
        }
    }
    Ok(out)
}

pub fn request_body(selection: &[Selection], docx: bool) -> Value {
    let reqs: Vec<Value> = selection
        .iter()
        .flat_map(|s| s.types.iter().map(move |t| json!({"lang_code": s.lang, "resource_type": t, "book_code": s.book})))
        .collect();
    json!({
        "email_address": null,
        "assembly_strategy_kind": "lbo",
        "assembly_layout_kind": "1c",
        "layout_for_print": false,
        "generate_pdf": false,
        "generate_epub": false,
        "generate_docx": docx,
        "resource_requests": reqs,
    })
}

/// A book is present in the HTML when scripture of it is (`id="{lang}-{number}-..."`) or, for a book the language offers only notes for, its name is.
pub fn missing_books(html: &str, selection: &[Selection]) -> Vec<String> {
    selection
        .iter()
        .filter(|s| !s.types.is_empty())
        .filter(|s| {
            let number = BOOKS.iter().position(|b| *b == s.book).map_or(0, |p| p + 1);
            let anchor = format!("{}-{number:03}-", s.lang);
            !(html.contains(&format!("id=\"{anchor}")) || html.contains(&format!("id='{anchor}")) || html.contains(&s.book_name))
        })
        .map(|s| format!("{}/{}", s.lang, s.book))
        .collect()
}

/// The first `<h1 class='book-name'>TITLE</h1>`: the book's title as the document prints it.
pub fn book_title(html: &str) -> Option<String> {
    let at = html.find("class='book-name'>").map(|i| i + "class='book-name'>".len()).or_else(|| html.find("class=\"book-name\">").map(|i| i + "class=\"book-name\">".len()))?;
    let end = html[at..].find("</h1>")? + at;
    Some(html[at..end].trim().to_string()).filter(|t| !t.is_empty())
}

/// A docx is a zip with a well-formed `word/document.xml` that has paragraphs.
pub fn check_docx(bytes: &[u8]) -> Result<usize, String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("not a zip: {e}"))?;
    let mut xml = String::new();
    z.by_name("word/document.xml").map_err(|e| format!("no word/document.xml: {e}"))?.read_to_string(&mut xml).map_err(|e| e.to_string())?;
    let doc = roxmltree::Document::parse(&xml).map_err(|e| format!("document.xml is not well formed: {e}"))?;
    let paragraphs = doc.descendants().filter(|n| n.tag_name().name() == "p").count();
    if paragraphs == 0 { Err("document.xml has no paragraphs".into()) } else { Ok(paragraphs) }
}

pub struct Report {
    pub lines: Vec<String>,
    pub ok: bool,
}

pub async fn run(api: &Api, langs: &[String], docx: bool) -> Result<Report, String> {
    let mut lines = Vec::new();
    let mut ok = true;
    let selection = discover(api, langs).await?;
    for lang in langs {
        let mine: Vec<&Selection> = selection.iter().filter(|s| &s.lang == lang).collect();
        let types: std::collections::BTreeSet<&str> = mine.iter().flat_map(|s| s.types.iter().map(String::as_str)).collect();
        lines.push(format!("{lang}: {} of 66 books offered, resource types {:?}, {} (book, type) pairs", mine.len(), types, mine.iter().map(|s| s.types.len()).sum::<usize>()));
        if lang == "en" && mine.len() != 66 {
            ok = false;
            lines.push(format!("FAIL en offers {} books, expected all 66", mine.len()));
        }
        if mine.is_empty() {
            ok = false;
            lines.push(format!("FAIL {lang} offers no books"));
        }
    }
    let total: usize = selection.iter().map(|s| s.types.len()).sum();
    lines.push(format!("request: {total} resource requests over {} (language, book) pairs", selection.len()));

    let html_task = api.submit("/documents", &request_body(&selection, false)).await?;
    let docx_task = if docx { Some(api.submit("/documents_docx", &request_body(&selection, true)).await?) } else { None };
    let started = std::time::Instant::now();
    let key = api.wait(&html_task).await?;
    lines.push(format!("html ready after {:.0} s (key {key})", started.elapsed().as_secs_f64()));
    api.file_exists(&key, "html").await?;
    let html = api.file_text(&key, "html").await?;
    lines.push(format!("html: {} bytes", html.len()));
    match checks::with_body(&html) {
        Ok(()) => lines.push("PASS html has a body".into()),
        Err(m) => {
            ok = false;
            lines.push(format!("FAIL html body: {m}"));
        }
    }
    if html.trim_end().ends_with("</html>") {
        lines.push("PASS html is complete (ends with </html>)".into());
    } else {
        ok = false;
        lines.push("FAIL html does not end with </html>".into());
    }
    let guess = missing_books(&html, &selection);
    // The listing's name for a book is not always the name the document prints (the document uses the USFM's own name, or its repaired form). A book the
    // name check cannot find is asked for alone: its title is the first `h1.book-name` of that document, and it must be in the big one, and its verses must exist.
    let mut missing = Vec::new();
    for m in &guess {
        let (lang, book) = m.split_once('/').unwrap_or(("", m.as_str()));
        let usfm = selection.iter().find(|s| s.lang == lang && s.book == book).and_then(|s| s.types.iter().find(|t| t.as_str() == "ulb").cloned());
        let Some(usfm) = usfm else {
            missing.push(m.clone());
            continue;
        };
        let one = json!({"email_address": null, "assembly_strategy_kind": "lbo", "assembly_layout_kind": "1c", "layout_for_print": false, "generate_pdf": false,
            "generate_epub": false, "generate_docx": false, "resource_requests": [{"lang_code": lang, "resource_type": usfm, "book_code": book}]});
        let probe = async {
            let task = api.submit("/documents", &one).await?;
            let k = api.wait(&task).await?;
            let h = api.file_text(&k, "html").await?;
            Ok::<String, String>(h)
        };
        match probe.await {
            Ok(h) => {
                let title = book_title(&h);
                let found = title.as_deref().is_some_and(|t| html.contains(t));
                lines.push(format!("  {m}: its own document has the title {title:?} and {} verse markers; the title is in the big document: {found}", h.matches("class=\"versemarker\"").count()));
                if !(found && checks::with_verses(&h).is_ok()) {
                    missing.push(m.clone());
                }
            }
            Err(e) => {
                lines.push(format!("  {m}: asking for it alone failed: {e}"));
                missing.push(m.clone());
            }
        }
    }
    if missing.is_empty() {
        lines.push(format!("PASS every one of the {} (language, book) pairs is in the html ({} found by the listing's name, {} by their own title)", selection.len(), selection.len() - guess.len(), guess.len()));
    } else {
        ok = false;
        lines.push(format!("FAIL {} books missing from the html: {}", missing.len(), missing.join(", ")));
        match api.file_text(&key, "findings.json").await {
            Ok(f) => lines.push(format!("  findings: {}", f.chars().take(800).collect::<String>())),
            Err(e) => lines.push(format!("  (no findings file: {e})")),
        }
    }
    if let Some(task) = docx_task {
        let key = api.wait(&task).await?;
        lines.push(format!("docx ready after {:.0} s (key {key})", started.elapsed().as_secs_f64()));
        let bytes = api.file_bytes(&key, "docx").await?;
        match check_docx(&bytes) {
            Ok(n) => lines.push(format!("PASS docx is valid: {} bytes, {n} paragraphs", bytes.len())),
            Err(m) => {
                ok = false;
                lines.push(format!("FAIL docx: {m}"));
            }
        }
    }
    Ok(Report { lines, ok })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sel(lang: &str, book: &str, name: &str, types: &[&str]) -> Selection {
        Selection { lang: lang.into(), book: book.into(), book_name: name.into(), types: types.iter().map(|t| (*t).to_string()).collect() }
    }

    #[test]
    fn there_are_66_distinct_books_and_jude_is_65() {
        let set: std::collections::BTreeSet<_> = BOOKS.iter().collect();
        assert_eq!(set.len(), 66);
        assert_eq!(BOOKS.iter().position(|b| *b == "jud"), Some(64));
    }

    #[test]
    fn the_request_lists_every_pair() {
        let s = vec![sel("en", "gen", "Genesis", &["ulb", "tn"]), sel("ceb", "luk", "Lucas", &["ulb"])];
        let body = request_body(&s, true);
        assert_eq!(body["resource_requests"].as_array().map(Vec::len), Some(3));
        assert_eq!(body["generate_docx"], json!(true));
        assert_eq!(body["resource_requests"][2], json!({"lang_code": "ceb", "resource_type": "ulb", "book_code": "luk"}));
    }

    #[test]
    fn the_book_title_is_the_first_book_name_heading() {
        assert_eq!(book_title("<h1 class='book-name'>Numeros</h1><h1 class='book-name'>Unlocked</h1>"), Some("Numeros".to_string()));
        assert_eq!(book_title("<h1 class=\"book-name\"> X </h1>"), Some("X".to_string()));
        assert_eq!(book_title("<p>none</p>"), None);
    }

    #[test]
    fn a_missing_book_is_reported() {
        let s = vec![sel("en", "jud", "Jude", &["ulb"]), sel("en", "gen", "Genesis", &["ulb"])];
        let html = "<body><span id=\"en-065-ch-001-v-001\"></span></body>";
        assert_eq!(missing_books(html, &s), vec!["en/gen".to_string()]);
    }
}
