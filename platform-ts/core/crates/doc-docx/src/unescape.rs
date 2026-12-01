//! Python's `html.unescape` (what `HTMLParser(convert_charrefs=True)` applies to text and attribute values), ported with the full HTML5 entity table.
//!
//! Numeric references: the invalid ones of the HTML spec are replaced (`&#128;` is the euro sign, a surrogate or a value over U+10FFFF is U+FFFD, the
//! forbidden code points are dropped). Named references: the exact name (with its `;` when written), else the longest legacy prefix that is an entity
//! without a `;` (`&notit;` is `¬it;`), else the text as written.

use crate::entities::HTML5;

/// 0x80..=0x9f as browsers read them (Windows-1252), where the code point itself is a control character.
const C1: [char; 32] = [
    '\u{20ac}', '\u{81}', '\u{201a}', '\u{192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}', '\u{2c6}', '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{8d}', '\u{17d}', '\u{8f}', '\u{90}', '\u{2018}',
    '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}', '\u{2013}', '\u{2014}', '\u{2dc}', '\u{2122}', '\u{161}', '\u{203a}', '\u{153}', '\u{9d}', '\u{17e}', '\u{178}',
];

fn invalid_codepoint(n: u32) -> bool {
    matches!(n, 0x1..=0x8 | 0xb | 0xe..=0x1f | 0x7f..=0x9f | 0xfdd0..=0xfdef) || (n & 0xfffe == 0xfffe && n <= 0x10ffff)
}

fn named(name: &str) -> Option<&'static str> {
    HTML5.binary_search_by(|(k, _)| (*k).cmp(name)).ok().map(|i| HTML5[i].1)
}

/// The replacement for a numeric reference's value (None: the reference is dropped).
fn numeric(n: Option<u32>) -> Option<String> {
    let Some(n) = n else { return Some("\u{fffd}".to_string()) };
    if n == 0 {
        return Some("\u{fffd}".to_string());
    }
    if n == 0x0d {
        return Some("\r".to_string());
    }
    if (0x80..=0x9f).contains(&n) {
        return Some(C1[(n - 0x80) as usize].to_string());
    }
    if (0xd800..=0xdfff).contains(&n) || n > 0x10ffff {
        return Some("\u{fffd}".to_string());
    }
    if invalid_codepoint(n) {
        return None;
    }
    char::from_u32(n).map(|c| c.to_string())
}

/// `html.unescape(s)`.
pub fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        match reference(after) {
            Some((consumed, text)) => {
                out.push_str(&text);
                rest = &after[consumed..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// What follows an `&`: the length consumed after it and the replacement, or None when it is not a character reference (the `&` stays).
fn reference(after: &str) -> Option<(usize, String)> {
    let b = after.as_bytes();
    if b.first() == Some(&b'#') {
        // #[0-9]+;?   or   #[xX][0-9a-fA-F]+;?
        let (digits_at, radix) = if matches!(b.get(1), Some(b'x' | b'X')) { (2, 16) } else { (1, 10) };
        let len = b[digits_at.min(b.len())..].iter().take_while(|c| (**c as char).is_digit(radix)).count();
        if len == 0 {
            return None;
        }
        let end = digits_at + len;
        let value = u32::from_str_radix(&after[digits_at..end], radix).ok();
        let consumed = end + usize::from(b.get(end) == Some(&b';'));
        return Some((consumed, numeric(value).unwrap_or_default()));
    }
    // [^\t\n\f <&#;]{1,32};?
    let mut n = 0;
    let mut chars = 0;
    for c in after.chars() {
        if chars == 32 || matches!(c, '\t' | '\n' | '\x0c' | ' ' | '<' | '&' | '#' | ';') {
            break;
        }
        n += c.len_utf8();
        chars += 1;
    }
    if n == 0 {
        return None;
    }
    let consumed = n + usize::from(after.as_bytes().get(n) == Some(&b';'));
    let name = &after[..consumed];
    if let Some(v) = named(name) {
        return Some((consumed, v.to_string()));
    }
    // the longest prefix (at least two characters) that is an entity, then the rest as text
    let cuts: Vec<usize> = name.char_indices().map(|(i, _)| i).collect();
    for x in (2..name.chars().count()).rev() {
        let cut = cuts[x];
        if let Some(v) = named(&name[..cut]) {
            return Some((consumed, format!("{v}{}", &name[cut..])));
        }
    }
    Some((consumed, format!("&{name}")))
}
