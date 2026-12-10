//! A tokenizer with the behaviour of Python's `html.parser.HTMLParser(convert_charrefs=True)` on the HTML the core writes (and on what a translator's
//! markdown can put in it): start, end and self-closing tags with their attributes (names lower-cased, values unescaped), text between tags as one
//! chunk with its character references decoded, comments, declarations and processing instructions skipped, a `<` that starts nothing as its own text
//! chunk, `script` and `style` content as raw text.

use crate::unescape::unescape;

#[derive(Debug, PartialEq, Eq)]
pub enum Tok {
    /// `<tag a="b">`; `self_close` when written `<tag/>` (Python calls the start and then the end handler).
    Start { tag: String, attrs: Vec<(String, String)>, self_close: bool },
    End(String),
    Data(String),
}

fn is_ws(c: char) -> bool {
    doc_look::is_py_space(c)
}

/// Where the tag that starts at `from` (a `<`) ends: the index of its `>`, skipping quoted attribute values.
fn tag_end(html: &str, from: usize) -> Option<usize> {
    let mut quote: Option<u8> = None;
    for (k, &c) in html.as_bytes()[from..].iter().enumerate() {
        match (quote, c) {
            (None, b'>') => return Some(from + k),
            (None, b'"' | b'\'') => quote = Some(c),
            (Some(q), c) if q == c => quote = None,
            _ => {}
        }
    }
    None
}

fn parse_attrs(mut rest: &str) -> (Vec<(String, String)>, bool) {
    let mut attrs = Vec::new();
    let mut self_close = false;
    loop {
        // whitespace, and slashes that are not the `/>` that closes the tag
        loop {
            let t = rest.trim_start_matches(is_ws);
            if let Some(after) = t.strip_prefix('/') {
                if after.is_empty() {
                    self_close = true;
                    rest = "";
                } else {
                    rest = after;
                    continue;
                }
            } else {
                rest = t;
            }
            break;
        }
        if rest.is_empty() {
            break;
        }
        let name_end = rest.char_indices().skip(1).find(|(_, c)| is_ws(*c) || *c == '=' || *c == '/' || *c == '>').map(|(i, _)| i).unwrap_or(rest.len());
        let name = rest[..name_end].to_lowercase();
        rest = rest[name_end..].trim_start_matches(is_ws);
        let mut value = String::new();
        if rest.starts_with('=') {
            rest = rest.trim_start_matches('=').trim_start_matches(is_ws);
            let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'');
            if let Some(q) = quote {
                match rest[1..].find(q) {
                    Some(close) => {
                        value = unescape(&rest[1..1 + close]);
                        rest = &rest[close + 2..];
                    }
                    None => {
                        value = unescape(&rest[1..]);
                        rest = "";
                    }
                }
            } else {
                // a bare value runs to whitespace or the end of the tag, slashes included
                let end = rest.find(is_ws).unwrap_or(rest.len());
                value = unescape(&rest[..end]);
                rest = &rest[end..];
            }
        }
        attrs.push((name, value));
    }
    (attrs, self_close)
}

fn find_ci(hay: &str, needle: &str, from: usize) -> Option<usize> {
    let (h, n) = (hay.as_bytes(), needle.as_bytes());
    (from..h.len().saturating_sub(n.len() - 1)).find(|&i| h[i..i + n.len()].eq_ignore_ascii_case(n))
}

/// The longest quoted attribute value the writer takes for an attribute (an `href`, an `id`, a `style`): a quote that runs past it is almost certainly one that was never closed.
const MAX_ATTR_VALUE: usize = 1024;

/// The first characters of a tag, as an excerpt for a warning (white space runs as one space, never the whole of what a bad quote swallowed).
fn excerpt(text: &str) -> String {
    let flat: Vec<&str> = text.split_whitespace().collect();
    let flat = flat.join(" ");
    let mut out: String = flat.chars().take(60).collect();
    if flat.chars().count() > 60 {
        out.push_str(" ...");
    }
    out
}

/// Why a quoted attribute value of the tag text (what lies between `<` and `>`) is not one a tag has, if it is not: a value with a new line, a `<` or a `>` in it, or one of more
/// than [`MAX_ATTR_VALUE`] characters. The reader (Python's, and so ours) takes a quote for the start of a value that runs to the next quote, so a value that was never closed
/// (`<h2 id="a b>Title</h2>`) ends at the next quote of the document and takes the text between for attributes; a legitimate value has none of these. A warning only: the tag is
/// still read as Python reads it.
fn value_problem(inner: &str) -> Option<&'static str> {
    let mut start: Option<(u8, usize)> = None;
    for (k, &c) in inner.as_bytes().iter().enumerate() {
        match (start, c) {
            (None, b'"' | b'\'') => start = Some((c, k + 1)),
            (Some((q, from)), c) if q == c => {
                let value = &inner[from..k];
                if value.contains(['\n', '\r']) {
                    return Some("a new line");
                }
                if value.contains(['<', '>']) {
                    return Some("a '<' or '>'");
                }
                if value.chars().count() > MAX_ATTR_VALUE {
                    return Some("more characters than an attribute value has");
                }
                start = None;
            }
            _ => {}
        }
    }
    None
}

/// Tokenize one document (the parts concatenated).
pub fn tokenize(html: &str) -> Vec<Tok> {
    tokenize_checked(html).0
}

/// [`tokenize`], and what looked wrong about a tag on the way (one line each, with the element's name and a short excerpt): an attribute value that has a new line, a `<` or a `>`
/// or is far too long (a quote that was never closed: the tokens are as before, the text up to the next quote is read as attributes), and a tag that is never closed before the end
/// of the document (the rest is text). The tokens are the same with or without the lines: this is only a report.
pub fn tokenize_checked(html: &str) -> (Vec<Tok>, Vec<String>) {
    let mut suspect: Vec<String> = Vec::new();
    let b = html.as_bytes();
    let n = html.len();
    let mut out = Vec::new();
    let mut i = 0;
    let mut raw: Option<String> = None;
    while i < n {
        if let Some(elem) = &raw {
            let close = format!("</{elem}");
            let at = find_ci(html, &close, i).unwrap_or(n);
            if at > i {
                out.push(Tok::Data(html[i..at].to_string()));
            }
            i = at;
            raw = None;
            if i >= n {
                break;
            }
        }
        let j = html[i..].find('<').map(|x| x + i).unwrap_or(n);
        if i < j {
            out.push(Tok::Data(unescape(&html[i..j])));
        }
        i = j;
        if i >= n {
            break;
        }
        let next = b.get(i + 1).copied();
        if next.is_some_and(|c| c.is_ascii_alphabetic()) {
            let Some(end) = tag_end(html, i) else {
                let rest = &html[i + 1..];
                let name = rest.find(|c: char| is_ws(c) || c == '/' || c == '>' || c == '\0').unwrap_or(rest.len());
                suspect.push(format!("<{}> is never closed before the end of the part (the rest of the part is read as text): {}", rest[..name].to_lowercase(), excerpt(&html[i..])));
                out.push(Tok::Data(html[i..].to_string()));
                break;
            };
            let inner = &html[i + 1..end];
            let name_end = inner.find(|c: char| is_ws(c) || c == '/' || c == '\0').unwrap_or(inner.len());
            let tag = inner[..name_end].to_lowercase();
            if let Some(why) = value_problem(&inner[name_end..]) {
                suspect.push(format!("<{tag}> has an attribute value with {why}: a quote was probably never closed, and the text up to the next quote is read as the tag's attributes: <{}", excerpt(inner)));
            }
            let (attrs, self_close) = parse_attrs(&inner[name_end..]);
            if (tag == "script" || tag == "style") && !self_close {
                raw = Some(tag.clone());
            }
            out.push(Tok::Start { tag, attrs, self_close });
            i = end + 1;
        } else if next == Some(b'/') {
            match html[i..].find('>') {
                None => {
                    out.push(Tok::Data(html[i..].to_string()));
                    break;
                }
                Some(gt) => {
                    let inner = html[i + 2..i + gt].trim_start_matches(is_ws);
                    if inner.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
                        let name_end = inner.find(|c: char| is_ws(c) || c == '/' || c == '\0').unwrap_or(inner.len());
                        out.push(Tok::End(inner[..name_end].to_lowercase()));
                    }
                    // `</>` and `</ junk>` are dropped (Python: ignored, or a bogus comment)
                    i += gt + 1;
                }
            }
        } else if html[i..].starts_with("<!--") {
            match html[i + 4..].find("-->") {
                Some(e) => i += 4 + e + 3,
                None => {
                    out.push(Tok::Data(html[i..].to_string()));
                    break;
                }
            }
        } else if next == Some(b'?') || next == Some(b'!') {
            match html[i..].find('>') {
                Some(gt) => i += gt + 1,
                None => {
                    out.push(Tok::Data(html[i..].to_string()));
                    break;
                }
            }
        } else {
            out.push(Tok::Data("<".to_string()));
            i += 1;
        }
    }
    (out, suspect)
}
