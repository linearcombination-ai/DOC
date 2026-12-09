//! C13 Translation Words: the per-chapter word list (link out or in-document anchors) and
//! the appended definitions section (include mode).
//!
//! Matching reproduces DOC's `re.search(r"\b" + re.escape(word) + r"\b", html, IGNORECASE)`
//! over the chapter's *HTML* (tags included), with Python's notion of a word character.

use doc_model::model::{Part, TwBook, UsfmBook};
use doc_request::request::{ResourceRequest, TwMode};
use doc_model::text::{h1, prepare, PythonBoundary, WordRule};

/// UAX #29 word segmentation (`unicode-segmentation`): a match may start and end wherever the
/// standard puts a word boundary. Apostrophes inside words (`don't`) do not split; hyphens do.
pub struct Uax29;

impl WordRule for Uax29 {
    fn name(&self) -> &'static str {
        "uax29"
    }
    fn boundaries(&self, hay: &[char]) -> Vec<bool> {
        use unicode_segmentation::UnicodeSegmentation;
        let text: String = hay.iter().collect();
        let mut ok = vec![false; hay.len() + 1];
        // byte offset -> char index
        let mut char_at = std::collections::HashMap::new();
        let mut b = 0usize;
        for (i, c) in hay.iter().enumerate() {
            char_at.insert(b, i);
            b += c.len_utf8();
        }
        char_at.insert(b, hay.len());
        for (start, seg) in text.split_word_bound_indices() {
            if let Some(i) = char_at.get(&start) {
                ok[*i] = true;
            }
            if let Some(i) = char_at.get(&(start + seg.len())) {
                ok[*i] = true;
            }
        }
        ok
    }
}

/// `Path(path).stem`.
pub fn path_stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rfind('.') {
        Some(i) if i > 0 => &name[..i],
        _ => name,
    }
}

/// `(localized word, file stem)` for every TW entry found in `content`, de-duplicated
/// by word, in the TW book's own order (DOC sorts it by display word).
pub fn words_in(tw: &TwBook, content: &str, rule: &dyn WordRule) -> Vec<(String, String)> {
    let hay: Vec<char> = content.chars().collect();
    let prepared = prepare(rule, &hay);
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for entry in &tw.name_content_pairs {
        let needle: Vec<char> = entry.localized_word.chars().collect();
        if prepared.contains(rule, &needle) && !seen.contains(&entry.localized_word.as_str()) {
            seen.push(&entry.localized_word);
            out.push((entry.localized_word.clone(), path_stem(&entry.path).to_string()));
        }
    }
    out
}

/// The page of a language's Translation Words on Bible In Every Language: the one address every word link of link mode and the link-out page of a document with no Bible
/// use (`lang_code` as the request wrote it, for example `es-419`).
pub fn biel_tw_url(lang_code: &str) -> String {
    format!("https://bibleineverylanguage.org/resources/languages/{lang_code}?resource-type=tw")
}

/// The characters that make a left-to-right isolate: the address in a right-to-left paragraph is drawn left to right as one unit and does not wrap with its tail alone.
const LRI: char = '\u{2066}';
const PDI: char = '\u{2069}';

/// The page that stands in for the Translation Words of a language when the document has no Bible of that language (so no per-chapter list): a heading with the resource
/// type's name (`name_suffix`: ` (ceb)` when the document has several languages) and one paragraph with the sentence `common_tw_link_out` and the link to
/// [`biel_tw_url`], the address printed as the link text. `label_language` is the language of the document's labels for this language (English unless an approved text, or under
/// the draft switch a draft, exists).
pub fn link_out_parts(tw: &TwBook, label_language: &str, name_suffix: &str) -> Vec<Part> {
    // the sentence is DOC's own words: it is escaped as text, and the address is put in as the link after the escaping (a marker no message contains stands for it)
    const MARK: &str = "\u{e000}";
    let shown = doc_l10n::language_shown((!tw.lang_name.is_empty()).then_some(tw.lang_name.as_str()), &tw.lang_code);
    let url = biel_tw_url(&tw.lang_code);
    let text = doc_l10n::tw_link_out_text(label_language, &shown, MARK).unwrap_or_else(|| doc_l10n::fmt("common_tw_link_out", &[("language", shown.as_str().into()), ("url", MARK.into())]));
    let sentence = escape_text(&text);
    let rtl = tw.lang_direction.is_rtl();
    let link = format!("<a href='{url}'>{url}</a>");
    let link = if rtl { format!("{LRI}{link}{PDI}") } else { link };
    let mut parts = vec![
        Part::resource_heading(h1(&format!("{}{}", tw.resource_type_name, name_suffix)), &tw.resource_type, &tw.resource_type_name, rtl),
        Part::new(format!("<div>{}</div>", sentence.replace(MARK, &link)), rtl),
    ];
    for p in &mut parts {
        p.lang = Some(tw.lang_code.clone());
    }
    parts
}

fn escape_text(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// `translation_words_content`: heading part and list part, or nothing.
pub fn content_parts(tw: &TwBook, content: &str, mode: TwMode, rule: &dyn WordRule) -> Vec<Part> {
    let words = words_in(tw, content, rule);
    if words.is_empty() {
        return Vec::new();
    }
    let rtl = tw.lang_direction.is_rtl();
    let spans: Vec<String> = words
        .iter()
        .map(|(word, stem)| match mode {
            TwMode::Link => format!(
                "<span><a href='{}'>{}</a></span>",
                biel_tw_url(&tw.lang_code),
                word
            ),
            TwMode::Include | TwMode::IncludeUsed => format!("<span><a href='#{}-{}'>{}</a></span>", tw.lang_code, stem, word),
        })
        .collect();
    vec![
        Part::resource_heading(h1(&tw.resource_type_name), &tw.resource_type, &tw.resource_type_name, rtl),
        Part::new(format!("<div>{}</div>", spans.join(", ")), rtl),
    ]
}

/// The class that marks a link inside a definition as an internal reference drawn plain (the shared cross-reference look: no colour, no underline in the PDF, no character
/// style in Word) without being one the cross-reference resolver reads: the resolver matches the exact text `class="doc-xref" href="#` (a Translation Notes link, which it
/// turns into its text and counts as a finding when its target is not in the document), and this link is not that text, so no finding is made for it.
pub const DEFINITION_LINK_CLASS: &str = "doc-xref doc-tw-link";

/// The title of a language's definitions block: the resource type's name, with ` (lang)` when the request has several languages; `None` when the language has no entry to print.
pub fn definitions_title(tw: &TwBook, requests: &[ResourceRequest]) -> Option<String> {
    if tw.name_content_pairs.is_empty() {
        return None;
    }
    let mut langs: Vec<&str> = Vec::new();
    for r in requests {
        if !langs.contains(&r.lang_code.as_str()) {
            langs.push(&r.lang_code);
        }
    }
    Some(if langs.len() > 1 { format!("{} ({})", tw.resource_type_name, tw.lang_code) } else { tw.resource_type_name.clone() })
}

/// The heading of a language's definitions block in the Proposed look: a Heading 1 with the resource type's name (the look classifies the entries after it by it) that starts
/// a page (`add_page_break`: the look turns it into the page break class). `None` when there is nothing to print.
pub fn definitions_heading(tw: &TwBook, requests: &[ResourceRequest]) -> Option<Part> {
    let title = definitions_title(tw, requests)?;
    let mut heading = Part::resource_heading(h1(&title), &tw.resource_type, &tw.resource_type_name, tw.lang_direction.is_rtl());
    heading.add_page_break = true;
    Some(heading)
}

/// `translation_words_section_for_book` (with `limit_words=False`, the only way DOC
/// calls it): the heading, then every definition with `<h3>` anchors.
///
/// With `look` (the Proposed look's section, [`definitions_heading`] is the heading) the `<h2>` is not written and the links to another entry carry
/// [`DEFINITION_LINK_CLASS`]; without it (the Python-parity compat) the section is what it always was.
pub fn definitions_section(tw: &TwBook, requests: &[ResourceRequest], _usfm: &[UsfmBook], look: bool) -> String {
    let mut out = String::new();
    if !look {
        if let Some(title) = definitions_title(tw, requests) {
            out.push_str(&format!("<h2>{title}</h2>"));
        }
    }
    for entry in &tw.name_content_pairs {
        let from = format!("<h3>{}", entry.localized_word);
        let to = format!("<h3 id=\"{}-{}\">{}", tw.lang_code, path_stem(&entry.path), entry.localized_word);
        let content = entry.content.replace(&from, &to);
        if look {
            out.push_str(&content.replace("<a href=\"#", &format!("<a class=\"{DEFINITION_LINK_CLASS}\" href=\"#")));
        } else {
            out.push_str(&content);
        }
    }
    out
}

/// `TwMode::IncludeUsed`: keep only the entries whose word occurs in `scripture_html`
/// (chapter HTML of the requested USFM books of the language), by the same matching rule
/// as the per-chapter lists.
pub fn used_entries(tw: &TwBook, scripture_html: &[&str], rule: &dyn WordRule) -> TwBook {
    let hays: Vec<_> = scripture_html.iter().map(|h| prepare(rule, &h.chars().collect::<Vec<char>>())).collect();
    let mut kept = tw.clone();
    kept.name_content_pairs.retain(|e| {
        let needle: Vec<char> = e.localized_word.chars().collect();
        hays.iter().any(|h| h.contains(rule, &needle))
    });
    kept
}

/// Languages whose scripts put no spaces between words. No word rule without a dictionary is right
/// for them (P3 report section 3.2), so applying a Unicode rule to them carries a finding.
pub const NO_SPACE_LANGS: &[&str] = &["th", "km", "lo", "my"];

/// True for a language code (`th`, `km`, `lo`, `my`, with or without a region subtag) that is written
/// without spaces between words.
pub fn is_no_space_lang(lang: &str) -> bool {
    let primary = lang.split(['-', '_']).next().unwrap_or(lang).to_ascii_lowercase();
    NO_SPACE_LANGS.contains(&primary.as_str())
}

/// The rule `compat` asks for when the caller supplies none. The shell's default is kitchen's
/// `words/1` (captain, 2026-11-25: "do it the kitchen way"), supplied by `doc-canon::run_json`;
/// this crate cannot name kitchen, so without a caller-supplied rule `fixed` falls back to UAX #29.
pub fn default_rule(python_boundary: bool) -> Box<dyn WordRule> {
    if python_boundary {
        Box::new(PythonBoundary)
    } else {
        Box::new(Uax29)
    }
}
