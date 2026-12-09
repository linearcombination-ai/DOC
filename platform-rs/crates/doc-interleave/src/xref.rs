//! Cross-reference links in the finished document (P3, captain's TN-links question; decided 2026-12-08: a link is written only when its target is in the
//! document, otherwise it is plain text and a finding says so).
//!
//! The readers emit `<a class="doc-xref" href="#ID">text</a>` for a Translation Notes reference to another note (`ID` is the note's id,
//! `en-065-ch-001-v-005`) and for a Translation Words link in a note (`ID` is the word's id, `en-abomination`), and give the target note's heading and the word's
//! heading `id="ID"`. Whether the target survives depends on the request (the words are in the document only in the `include` modes) and on the strategy (notes for
//! verses the scripture lacks are dropped, a chapter may be filtered), so the check belongs on the finished parts: a link whose id no part defines is turned back
//! into its text. The dead ones are one finding per language and resource type of the target (`tn`, `tw`), with the count and the first few as samples, never one
//! per link. No regex engine: the shapes are fixed by the readers.

use std::collections::BTreeSet;

use doc_model::model::{Finding, Part, XREF_CLASS};
pub use doc_model::xref::{is_note_id, lang_of_id, sample, target_resource, Dead, MAX_SAMPLES};

fn opener() -> String {
    format!("<a class=\"{XREF_CLASS}\" href=\"#")
}

/// Every `id="..."` value in the text.
fn defined_ids(text: &str, out: &mut BTreeSet<String>) {
    let mut rest = text;
    while let Some(i) = rest.find(" id=\"") {
        let after = &rest[i + 5..];
        match after.find('"') {
            Some(j) => {
                out.insert(after[..j].to_string());
                rest = &after[j..];
            }
            None => break,
        }
    }
}

/// Resolve the links of all parts against the ids of all parts. Returns the number of live links and the findings for the dead ones, which are turned back into
/// their text. `langs` are the languages of the request (they tell which language a dead link's id belongs to).
pub fn resolve(parts: &mut [Part], langs: &[String]) -> (usize, Vec<Finding>) {
    let mut ids = BTreeSet::new();
    for p in parts.iter() {
        defined_ids(&p.content, &mut ids);
    }
    let open = opener();
    let (mut live, mut dead) = (0usize, Dead::default());
    for p in parts.iter_mut() {
        if !p.content.contains(&open) {
            continue;
        }
        let mut out = String::with_capacity(p.content.len());
        let mut rest = p.content.as_str();
        while let Some(i) = rest.find(&open) {
            out.push_str(&rest[..i]);
            let after = &rest[i + open.len()..];
            let (Some(q), Some(close)) = (after.find("\">"), after.find("</a>")) else {
                out.push_str(&rest[i..i + open.len()]);
                rest = after;
                continue;
            };
            let id = &after[..q];
            let text_start = q + 2;
            if ids.contains(id) && text_start <= close {
                live += 1;
                out.push_str(&rest[i..i + open.len() + close + 4]);
            } else {
                let text = &after[text_start.min(close)..close];
                out.push_str(text);
                dead.add(lang_of_id(id, langs), target_resource(id), sample(text, &format!("#{id}")));
            }
            rest = &after[close + 4..];
        }
        out.push_str(rest);
        p.content = out;
    }
    (live, dead.findings())
}

/// With the links off (`xref_links` false) the links between the Translation Words entries that the definitions block carries (`tw::DEFINITION_LINK_CLASS`, a plain link
/// with no colour) are turned into their text like every other cross reference: the document has none. The links of the Python-parity compat have no class and stay as they were.
pub fn unlink_definitions(parts: &mut [Part]) {
    let open = format!("<a class=\"{}\" href=\"#", crate::tw::DEFINITION_LINK_CLASS);
    for p in parts.iter_mut() {
        if !p.content.contains(&open) {
            continue;
        }
        let mut out = String::with_capacity(p.content.len());
        let mut rest = p.content.as_str();
        while let Some(i) = rest.find(&open) {
            out.push_str(&rest[..i]);
            let after = &rest[i + open.len()..];
            match (after.find("\">"), after.find("</a>")) {
                (Some(q), Some(close)) if q + 2 <= close => {
                    out.push_str(&after[q + 2..close]);
                    rest = &after[close + 4..];
                }
                _ => {
                    out.push_str(&rest[i..i + open.len()]);
                    rest = after;
                }
            }
        }
        out.push_str(rest);
        p.content = out;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use doc_model::model::FindingCode;

    fn part(html: &str) -> Part {
        Part::new(html, false)
    }
    fn langs() -> Vec<String> {
        vec!["en".to_string(), "es".to_string(), "es-419".to_string()]
    }

    #[test]
    fn a_live_link_stays_and_a_dead_one_is_its_text() {
        let mut parts = vec![part("<h4 id=\"en-065-ch-001-v-004\">Jude 1:4</h4><p>see <a class=\"doc-xref\" href=\"#en-065-ch-001-v-004\">Jude 1:4</a> and <a class=\"doc-xref\" href=\"#en-065-ch-001-v-099\">Jude 1:99</a></p>")];
        let (live, findings) = resolve(&mut parts, &langs());
        assert_eq!(live, 1);
        assert_eq!(parts[0].content, "<h4 id=\"en-065-ch-001-v-004\">Jude 1:4</h4><p>see <a class=\"doc-xref\" href=\"#en-065-ch-001-v-004\">Jude 1:4</a> and Jude 1:99</p>");
        assert_eq!(findings.len(), 1);
        assert_eq!((findings[0].code, findings[0].resource.as_deref(), findings[0].lang.as_deref(), findings[0].count), (FindingCode::XrefDeadInOutput, Some("tn"), Some("en"), Some(1)));
        assert_eq!(findings[0].samples, vec!["Jude 1:99 (#en-065-ch-001-v-099)".to_string()]);
    }

    #[test]
    fn dead_links_are_one_finding_per_language_and_resource_with_a_count_and_three_samples() {
        let mut html = String::new();
        for v in 1..=7 {
            html += &format!("<a class=\"doc-xref\" href=\"#en-065-ch-001-v-00{v}\">Jude 1:{v}</a> ");
        }
        html += "<a class=\"doc-xref\" href=\"#en-abomination\">abomination</a> <a class=\"doc-xref\" href=\"#en-abomination\">abomination</a> <a class=\"doc-xref\" href=\"#es-419-066-ch-001-v-001\">Judas 1:1</a>";
        let mut parts = vec![part(&html)];
        let (live, findings) = resolve(&mut parts, &langs());
        assert_eq!(live, 0);
        assert!(!parts[0].content.contains("<a "), "{}", parts[0].content);
        let got: Vec<_> = findings.iter().map(|f| (f.lang.as_deref(), f.resource.as_deref(), f.count, f.samples.len())).collect();
        assert_eq!(got, vec![(Some("en"), Some("tn"), Some(7), 3), (Some("en"), Some("tw"), Some(2), 1), (Some("es-419"), Some("tn"), Some(1), 1)]);
    }

    #[test]
    fn a_link_that_is_not_ours_is_left_alone() {
        let mut parts = vec![part("<a href=\"#en-065-ch-001-v-001\">x</a> <a href='https://example.org/'>y</a>")];
        let (live, findings) = resolve(&mut parts, &langs());
        assert_eq!((live, findings.len()), (0, 0));
        assert!(parts[0].content.contains("<a href=\"#en-065-ch-001-v-001\">"));
    }

    #[test]
    fn note_ids_and_languages() {
        assert!(is_note_id("en-065-ch-001-v-005") && is_note_id("es-419-066-ch-012-v-110"));
        assert!(!is_note_id("en-abomination") && !is_note_id("en-065-ch-001-v-0055") && !is_note_id("en-065-ch-aaa-v-005"));
        assert_eq!(lang_of_id("es-419-066-ch-001-v-005", &langs()), Some("es-419"));
        assert_eq!(lang_of_id("es-adopt", &langs()), Some("es"));
        assert_eq!(lang_of_id("fr-adopt", &langs()), None);
    }

    #[test]
    fn the_links_of_the_definitions_are_their_text_with_the_links_off() {
        let mut parts = vec![part("<p>see <a class=\"doc-xref doc-tw-link\" href=\"#en-isaac\">Isaac</a> and <a class=\"doc-xref\" href=\"#en-065-ch-001-v-004\">Jude 1:4</a> and <a href=\"#en-x\">X</a></p>")];
        unlink_definitions(&mut parts);
        assert_eq!(parts[0].content, "<p>see Isaac and <a class=\"doc-xref\" href=\"#en-065-ch-001-v-004\">Jude 1:4</a> and <a href=\"#en-x\">X</a></p>");
    }
}
