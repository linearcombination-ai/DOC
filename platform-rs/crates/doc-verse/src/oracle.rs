//! The Python side's reading of a verse's HTML, for tests that compare the model with what DOC's Python left.
//!
//! DOC's verse map holds `<span class="verse">...</span>` strings. Passages hands them to `html4docx`, STET to the same
//! converter and then takes each paragraph's text stripped. The model of that converter used here is the one the core
//! experiment measured (170 of 183 cells exact, 93 of 93 row decisions): a `div` or `p` starts a paragraph (its end does
//! not), text is added as it comes, a `br` is a line break, runs of whitespace collapse, a paragraph without text is dropped.
//! Only the three entities BeautifulSoup's minimal formatter writes (`&amp; &lt; &gt;`) are decoded.

fn py_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

fn collapse(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_ws = false;
    for c in s.chars() {
        if py_space(c) {
            if !in_ws {
                out.push(' ');
            }
            in_ws = true;
        } else {
            out.push(c);
            in_ws = false;
        }
    }
    out
}

fn decode(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// What the converter yields for one verse's HTML, before any trimming: paragraph texts with their edge spaces, whitespace
/// collapsed, blank paragraphs dropped.
pub fn verse_paragraphs_raw(html: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<String>| {
        let c = collapse(cur);
        if !c.trim_matches(py_space).is_empty() {
            out.push(c);
        }
        cur.clear();
    };
    let mut rest = html;
    while !rest.is_empty() {
        match rest.find('<') {
            None => {
                cur.push_str(&decode(rest));
                break;
            }
            Some(i) => {
                cur.push_str(&decode(&rest[..i]));
                let after = &rest[i + 1..];
                let Some(j) = after.find('>') else {
                    cur.push_str(&decode(&rest[i..]));
                    break;
                };
                let tag = &after[..j];
                rest = &after[j + 1..];
                let closing = tag.starts_with('/');
                let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
                match (name.as_str(), closing) {
                    ("div" | "p", false) => flush(&mut cur, &mut out),
                    ("br", _) => cur.push('\n'),
                    _ => {}
                }
            }
        }
    }
    flush(&mut cur, &mut out);
    out
}

/// The paragraphs STET and the planner work with: [`verse_paragraphs_raw`] with the spaces at their edges stripped.
pub fn verse_paragraphs(html: &str) -> Vec<String> {
    verse_paragraphs_raw(html).into_iter().map(|p| p.trim_matches(py_space).to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poetry_and_trailing_prose() {
        let h = "<span class=\"verse\">\n\"For who can know the mind of the Lord,  <div class=\"poetry-1\"> that he can instruct him?\" <br/><br/></div> <div class=\"resetmargin\"> But we have the mind of Christ. </div>\n</span>";
        assert_eq!(verse_paragraphs(h), vec!["\"For who can know the mind of the Lord,", "that he can instruct him?\"", "But we have the mind of Christ."]);
        assert_eq!(verse_paragraphs_raw(h)[0], " \"For who can know the mind of the Lord, ");
    }

    #[test]
    fn text_after_a_div_stays_in_its_paragraph() {
        assert_eq!(verse_paragraphs("<span><div>a</div> b</span>"), vec!["a b"]);
        assert_eq!(verse_paragraphs("<span>x &amp; y</span>"), vec!["x & y"]);
        assert!(verse_paragraphs("<span class=\"verse\">\n</span>").is_empty());
    }
}
