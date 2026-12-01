//! The look of the generated documents, as data and its emitters (port of python/docxgen/style_table.py, profile_look.py, pdf_look.py and the
//! HTML header of python/docx_core.py).
//!
//! One table ([`table::LOOK`]: 27 styles, the page, the license text) is read by every emitter, so the docx and the PDF cannot disagree:
//!  - [`docx`]: `word/styles.xml` and `word/numbering.xml`;
//!  - [`css`]: the PDF's stylesheet (per-style rules, the Word behaviours a table cannot say, the margin boxes of the running header and footer);
//!  - [`html`]: the whole HTML document of a request (look `pdf`, `proposed` and DOC's own `doc` header with its four substitutions).
//!
//! The Python generator is the specification until it is deleted: `tests/golden/` holds what it makes (tools/look/look_golden.py writes and, in CI, checks them).

pub mod css;
pub mod docx;
pub mod html;
pub mod table;

/// Python's `round()` (half to even), which the docx numbers (twips, half-points) are made with.
pub fn round(x: f64) -> i64 {
    x.round_ties_even() as i64
}

/// Python's `str.isspace` for one character (Rust's `is_whitespace` plus the four information separators).
pub fn is_py_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// Python's `str.strip()` (no arguments).
pub fn py_strip(s: &str) -> &str {
    s.trim_matches(is_py_space)
}

/// Python's `html.escape(text)` (quote=True), the escape the Python emitters use.
pub fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            c => out.push(c),
        }
    }
    out
}

/// The two images the documents carry (the Creative Commons badge, the footer logo).
pub const IMAGE1_PNG: &[u8] = include_bytes!("../assets/image1.png");
pub const IMAGE2_PNG: &[u8] = include_bytes!("../assets/image2.png");

/// The ops the wasm module exposes, as JSON text in and out (`look`: the table; `job_html`: a document's HTML).
pub mod ops;
