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

/// Tokenize one document (the parts concatenated).
pub fn tokenize(html: &str) -> Vec<Tok> {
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
                out.push(Tok::Data(html[i..].to_string()));
                break;
            };
            let inner = &html[i + 1..end];
            let name_end = inner.find(|c: char| is_ws(c) || c == '/' || c == '\0').unwrap_or(inner.len());
            let tag = inner[..name_end].to_lowercase();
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
    out
}
