//! The Rust emitters against what the Python generator makes (tests/golden/, written by tools/look/look_golden.py, checked in CI).
//! Text that carries numbers is compared after normalising Python's `12.0` to `12` (equivalent CSS); the XML and DOC's own header are compared exactly.

use doc_look::css::{look_css, page_css, style_css};
use doc_look::docx::{numbering_xml, styles_xml};
use doc_look::html::{front_matter, html_document, Part, Shell};
use doc_look::table::LOOK;
use serde_json::Value;

fn golden(name: &str) -> String {
    std::fs::read_to_string(format!("{}/tests/golden/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|e| panic!("golden {name}: {e}"))
}

/// `12.0` to `12`: a digit, `.0`, and no digit after.
fn norm(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < c.len() {
        if c[i] == '.' && i > 0 && c[i - 1].is_ascii_digit() && c.get(i + 1) == Some(&'0') && !c.get(i + 2).is_some_and(|d| d.is_ascii_digit()) {
            i += 2;
            continue;
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

fn same(name: &str, got: &str) {
    let want = golden(name);
    if norm(&want) != norm(got) {
        let at = norm(&want).chars().zip(norm(got).chars()).position(|(a, b)| a != b).unwrap_or(0);
        let (w, g) = (norm(&want), norm(got));
        let lo = at.saturating_sub(60);
        panic!("{name} differs at char {at}:\n want …{}…\n  got …{}…", &w.chars().skip(lo).take(160).collect::<String>(), &g.chars().skip(lo).take(160).collect::<String>());
    }
}

fn exactly(name: &str, got: &str) {
    assert!(golden(name) == got, "{name} differs (first difference at byte {})", golden(name).bytes().zip(got.bytes()).position(|(a, b)| a != b).unwrap_or(got.len().min(golden(name).len())));
}

fn numerically_equal(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => assert!(x.as_f64() == y.as_f64(), "{path}: {x} != {y}"),
        (Value::Array(x), Value::Array(y)) => {
            assert_eq!(x.len(), y.len(), "{path}: length");
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                numerically_equal(p, q, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(x), Value::Object(y)) => {
            assert_eq!(x.keys().collect::<Vec<_>>(), y.keys().collect::<Vec<_>>(), "{path}: keys");
            for (k, v) in x {
                numerically_equal(v, &y[k], &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(a, b, "{path}"),
    }
}

#[test]
fn the_table_is_the_pythons() {
    let want: Value = serde_json::from_str(&golden("look.json")).unwrap();
    let got: Value = serde_json::from_str(&doc_look::table::look_json()).unwrap();
    numerically_equal(&want, &got, "look");
}

#[test]
fn styles_and_numbering_are_byte_identical() {
    exactly("styles.xml", &styles_xml(&LOOK));
    exactly("numbering.xml", &numbering_xml());
}

#[test]
fn css_matches() {
    same("css-style.css", &style_css(&LOOK));
    same("css-look.css", &look_css());
    same("css-page-luk.css", &page_css("luk"));
    same("css-page-quote.css", &page_css("Tit \"us\" \\ one\ntwo"));
}

#[test]
fn front_matter_matches() {
    same("front-matter.html", &front_matter("Cebuano (Cebuano): ULB for Luke & <John>", "Lucas 'x'"));
    same("front-matter-one.html", &front_matter("", "Only second"));
}

const BODY: [(&str, bool); 3] = [
    ("<h1 class=\"resource-title\">Unlocked Literal Bible</h1><p class=\"line-space\"></p>", true),
    ("<p class=\"ulb-chapter-num\">1</p><p class=\"ulb-text\"><sup class=\"vn\">1</sup>In the beginning &amp; so on <a href=\"#x\">link</a></p>", false),
    ("<h4 class=\"tn-note\">Note</h4><p class=\"indented\">Indented</p><ul><li class=\"bullet-3\">b</li></ul>", false),
];

fn doc(look: &str, layout: &str, t1: &str, t2: &str, book: &str) -> String {
    let parts: Vec<Part> = BODY.iter().map(|(c, s)| Part { content: c, separator: *s }).collect();
    html_document(&Shell { look, layout, book, title1: t1, title2: t2, timestring: "Tue Dec  1 14:03:22 2026" }, &parts)
}

#[test]
fn documents_match() {
    let (t1, t2) = ("Cebuano: ULB <1>", "Lucas & \"Juan\"");
    same("html-pdf-1c.html", &doc("pdf", "1c", t1, t2, "luk"));
    same("html-pdf-1c-notitle.html", &doc("pdf", "1c", "", "", ""));
    same("html-proposed-1c.html", &doc("proposed", "1c", t1, t2, "luk"));
}

/// DOC's own header is Jinja in Python; the Rust substitution must give the same bytes (four substitutions, both templates, empty titles).
#[test]
fn doc_look_header_is_byte_identical() {
    let (t1, t2) = ("Cebuano: ULB <1>", "Lucas & \"Juan\"");
    exactly("html-doc-1c.html", &doc("doc", "1c", t1, t2, "luk"));
    exactly("html-doc-1c_c.html", &doc("doc", "1c_c", t1, t2, "luk"));
    exactly("html-doc-2c_sl_sr.html", &doc("doc", "2c_sl_sr", t1, t2, "luk"));
    exactly("html-doc-1c-notitle.html", &doc("doc", "1c", "", "", "luk"));
    exactly("html-doc-1c-title1.html", &doc("doc", "1c", "Only one", "", "luk"));
}

#[test]
fn ops_validate_input() {
    let bad = doc_look::ops::html_json(r#"{"look":"nope","parts":[]}"#);
    assert!(bad.contains(r#""ok":false"#) && bad.contains("unknown look"), "{bad}");
    assert!(doc_look::ops::html_json("not json").contains(r#""kind":"input""#));
    let ok: Value = serde_json::from_str(&doc_look::ops::html_json(r#"{"look":"proposed","title1":"a","parts":[{"content":"<p>x</p>"},{"nope":1}]}"#)).unwrap();
    assert!(ok["html"].as_str().unwrap().contains("<body><p>x</p></body>"));
    let look: Value = serde_json::from_str(&doc_look::ops::look_json()).unwrap();
    assert_eq!(look["look"]["styles"].as_array().unwrap().len(), 27);
}
