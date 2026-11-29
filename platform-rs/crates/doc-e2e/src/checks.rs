//! The checks of `tests/shared/utils.py` on a finished document's HTML, as pure functions.

/// `re.search(r"<body.*?>(.*?)</body>", html, re.DOTALL)` group 1: after the first `<body ...>` up to the first `</body>` after it.
pub fn body_of(html: &str) -> Option<&str> {
    let open = html.find("<body")?;
    let gt = html[open..].find('>')? + open + 1;
    let close = html[gt..].find("</body>")? + gt;
    Some(&html[gt..close])
}

/// `check_finished_document_with_verses_success`
pub fn with_verses(html: &str) -> Result<(), String> {
    let body = body_of(html).ok_or("Body not found in HTML")?;
    if body.contains("class=\"versemarker\"") { Ok(()) } else { Err("No verses found in HTML".into()) }
}

/// `check_finished_document_without_verses_success`
pub fn without_verses(html: &str) -> Result<(), String> {
    let body = body_of(html).ok_or("Body not found in HTML")?;
    if body.contains("class=\"verse\"") { Err("class=\"verse\" found in the body".into()) } else { Ok(()) }
}

/// `check_finished_document_with_body_success`: the regex `<body.*?>(\s*\S.*\S\s*|\s*\S\s*)</body>` needs some non-white text between the body tag and a `</body>`.
pub fn with_body(html: &str) -> Result<(), String> {
    let open = html.find("<body").ok_or("Body not found in HTML")?;
    let gt = html[open..].find('>').ok_or("Body not found in HTML")? + open + 1;
    let close = html.rfind("</body>").filter(|c| *c >= gt).ok_or("Body not found in HTML")?;
    if html[gt..close].trim().is_empty() { Err("Body not found in HTML (empty)".into()) } else { Ok(()) }
}

/// `is_within_distance`: both found, and their positions (in characters, as Python counts) at most `distance` apart.
pub fn is_within_distance(text: &str, a: &str, b: &str, distance: usize) -> bool {
    let chars = |needle: &str| text.find(needle).map(|byte| text[..byte].chars().count());
    match (chars(a), chars(b)) {
        (Some(i), Some(j)) => i.abs_diff(j) <= distance,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "<html><body class=\"x\"><span class=\"versemarker\">1</span></body></html>";

    #[test]
    fn body_is_found_after_the_open_tag() {
        assert_eq!(body_of(DOC), Some("<span class=\"versemarker\">1</span>"));
        assert_eq!(body_of("<html></html>"), None);
    }

    #[test]
    fn verse_checks() {
        assert!(with_verses(DOC).is_ok());
        assert!(with_verses("<body><p>none</p></body>").is_err());
        assert!(without_verses("<body><p>none</p></body>").is_ok());
        assert!(without_verses("<body><span class=\"verse\">x</span></body>").is_err());
    }

    #[test]
    fn body_check_needs_text() {
        assert!(with_body(DOC).is_ok());
        assert!(with_body("<body>  \n </body>").is_err());
        assert!(with_body("<html></html>").is_err());
    }

    #[test]
    fn distance_counts_characters() {
        assert!(is_within_distance("aé bb cc", "aé", "cc", 6));
        assert!(!is_within_distance("aé bb cc", "aé", "cc", 5));
        assert!(!is_within_distance("abc", "a", "z", 10));
    }
}
