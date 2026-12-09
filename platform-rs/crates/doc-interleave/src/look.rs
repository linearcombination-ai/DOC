//! The "proposed look" structure option (P3b): heading levels and semantic classes chosen to match
//! `proposed-doc-format.docx`, Chapters 1 and 2, as measured from the sample (report section B3; every
//! rule below cites the count it comes from). The interleaving order is NOT touched: it stays whatever the
//! reverse-engineered algorithm produced, so the comparison with the sample shows where the algorithm and the
//! sample differ.
//!
//! The input is the interleaver's parts. A part belongs to the resource named by the last
//! `<h1 class='book-name'>` part; its kind (book intro, chapter intro, notes, commentary, word list, scripture)
//! is read from its content. (A production version would tag parts with a role instead of reading it back;
//! this file is the single place that does the reading, and it is removable: `structure` defaults to
//! `as_built`.)
//!
//! Output classes (the style table maps each to a Word style and a CSS rule):
//! `h1.resource-title` (Heading 1, a `p.line-space` is put before it except the first), `h2.tn-verse-ref`,
//! `h4.tn-note`, `h4.bc-question`, `p.indented` (Indented definition text), `p.tw-list`, `li.num-2`, `li.num-3`,
//! `li.bullet-3`; plain `h2`, `h3`, `h4`, `p` elsewhere.

use doc_model::model::Part;

use doc_model::model::PAGE_BREAK_CLASS;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Res {
    Tn,
    Bc,
    Tw,
    /// The Translation Words definitions block (the heading part the interleaver marks with `add_page_break`): the entries.
    TwDefs,
    Ulb,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    TnNotes,
    TnIntro,
    BcIntro,
    BcChapter,
    TwList,
    /// An entry of the definitions block: Heading 2 for the word, Heading 4 for its sections, bullets and nested bullets, the text under a section indented.
    TwDef,
    Scripture,
    Other,
}

struct El<'a> {
    tag: &'a str,
    attrs: &'a str,
    inner: &'a str,
}

/// Split a fragment into its top-level elements (`h1`..`h6`, `p`, `ul`, `ol`, `div`, `hr`). Text between
/// elements is ignored; the fragments the core produces are well formed.
fn elements(s: &str) -> Vec<El<'_>> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(lt) = s[i..].find('<') {
        let start = i + lt;
        let rest = &s[start + 1..];
        let name_end = rest.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len());
        let tag = &rest[..name_end];
        let Some(gt) = rest.find('>') else { break };
        let attrs = rest[name_end..gt].trim_end_matches('/').trim();
        if matches!(tag, "hr" | "br") || rest[..gt].ends_with('/') {
            i = start + 1 + gt + 1;
            if tag == "hr" {
                out.push(El { tag: "hr", attrs: "", inner: "" });
            }
            continue;
        }
        // find the matching close tag, counting nesting of the same tag
        let open = format!("<{tag}");
        let close = format!("</{tag}>");
        let body_start = start + 1 + gt + 1;
        let (mut depth, mut j, mut end) = (1usize, body_start, None);
        while depth > 0 {
            let next_close = s[j..].find(&close).map(|k| j + k);
            let next_open = s[j..].find(&open).map(|k| j + k).filter(|k| s[k + open.len()..].starts_with(|c: char| c == '>' || c == ' '));
            match (next_open, next_close) {
                (Some(o), Some(c)) if o < c => {
                    depth += 1;
                    j = o + open.len();
                }
                (_, Some(c)) => {
                    depth -= 1;
                    j = c + close.len();
                    if depth == 0 {
                        end = Some(c);
                    }
                }
                _ => break,
            }
        }
        let Some(end) = end else { break };
        out.push(El { tag, attrs, inner: &s[body_start..end] });
        i = end + close.len();
    }
    out
}

fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn heading_level(tag: &str) -> Option<u32> {
    let b = tag.as_bytes();
    if b.len() == 2 && b[0] == b'h' && (b'1'..=b'6').contains(&b[1]) {
        Some(u32::from(b[1] - b'0'))
    } else {
        None
    }
}

/// The verse notes of Translation Notes are one `<div>` whose first element is the verse heading, an `h4`. The heading may carry attributes
/// (`<h4 id="...">` when `xref_links` is on), so the tag is read as an element and not as the literal text `<h4>`.
fn is_tn_notes_part(content: &str) -> bool {
    elements(content).first().is_some_and(|e| e.tag == "div" && elements(e.inner).first().is_some_and(|c| c.tag == "h4"))
}

fn kind_of(res: Res, content: &str, seen_scripture: bool) -> Kind {
    match res {
        Res::Ulb => Kind::Scripture,
        Res::Tw => Kind::TwList,
        Res::TwDefs => Kind::TwDef,
        Res::Tn => {
            if is_tn_notes_part(content) {
                Kind::TnNotes
            } else {
                Kind::TnIntro
            }
        }
        Res::Bc => {
            if content.contains("<h2>") && seen_scripture {
                Kind::BcChapter
            } else {
                Kind::BcIntro
            }
        }
        Res::Other => Kind::Other,
    }
}

/// Look level for a DOC heading level, per kind. Evidence (sample vs the algorithm's output, matched by heading
/// text, report B3): TN notes `h4`->H2 (42 of 57), `h5`->H4 (136 of 136); TN chapter intro `h2`->H2, `h4`->H3, `h5`->H4;
/// TN book intro identity; BC book intro `h3`->H2, `h4`->H3, `h5`->H3; BC chapter identity.
fn level_map(kind: Kind, doc_level: u32, chapter_intro: bool) -> u32 {
    match (kind, doc_level) {
        (Kind::TnNotes, 4) => 2,
        (Kind::TnNotes, 5) => 4,
        (Kind::TnIntro, 4) if chapter_intro => 3,
        (Kind::TnIntro, 5) if chapter_intro => 4,
        (Kind::BcIntro, 3) => 2,
        (Kind::BcIntro, 4 | 5) => 3,
        // a definition's word is a subheading (the Proposed format's Heading 2, as a note's verse reference); its sections stay Heading 4
        (Kind::TwDef, 3) => 2,
        (_, l) => l,
    }
}

/// The value of the attribute `name` in the text of a tag's attributes (`id="a b" class='x'`): a quoted value runs to its closing quote, spaces and all (an id may be made of a
/// file name with a space in it), an unquoted one to the next white space. `None` when the tag has no such attribute.
fn attr_value(attrs: &str, name: &str) -> Option<String> {
    let mut rest = attrs.trim_start();
    while !rest.is_empty() {
        let end = rest.find(|c: char| c == '=' || c.is_whitespace()).unwrap_or(rest.len());
        let (key, after) = rest.split_at(end);
        let after = after.trim_start();
        let (value, tail) = match after.strip_prefix('=') {
            Some(v) => {
                let v = v.trim_start();
                match v.chars().next() {
                    Some(q @ ('"' | '\'')) => match v[1..].find(q) {
                        Some(close) => (v[1..1 + close].to_string(), &v[close + 2..]),
                        None => (v[1..].to_string(), ""),
                    },
                    _ => {
                        let stop = v.find(char::is_whitespace).unwrap_or(v.len());
                        (v[..stop].to_string(), &v[stop..])
                    }
                }
            }
            None => (String::new(), after),
        };
        if key.eq_ignore_ascii_case(name) {
            return Some(value);
        }
        rest = tail.trim_start();
    }
    None
}

fn is_ref_line(text: &str) -> bool {
    text.starts_with('[') && text.ends_with(']') && text.len() < 40
}

fn render(kind: Kind, content: &str, chapter_intro: bool) -> String {
    let mut out = String::new();
    fn walk(kind: Kind, els: &[El<'_>], chapter_intro: bool, out: &mut String, after_h4: &mut bool) {
        let mut idx = 0;
        while idx < els.len() {
            let e = &els[idx];
            idx += 1;
            if e.tag == "div" {
                if kind == Kind::TwList {
                    out.push_str(&format!("<p class=\"tw-list\">{}</p>\n", e.inner.trim()));
                } else {
                    walk(kind, &elements(e.inner), chapter_intro, out, after_h4);
                }
            } else if let Some(l) = heading_level(e.tag) {
                let nl = level_map(kind, l, chapter_intro);
                let cls = match (kind, nl) {
                    (Kind::TnNotes, 2) => " class=\"tn-verse-ref\"",
                    (Kind::TnNotes, 4) => " class=\"tn-note\"",
                    (Kind::BcChapter, 4) => " class=\"bc-question\"",
                    _ => "",
                };
                // BC: the bracketed reference paragraph after a question moves into the heading (sample, em space)
                let mut inner = e.inner.trim().to_string();
                if kind == Kind::BcChapter && nl == 4 {
                    if let Some(n) = els.get(idx) {
                        if n.tag == "p" && is_ref_line(&strip_tags(n.inner)) {
                            inner = format!("{inner}\u{2003}{}", strip_tags(n.inner));
                            idx += 1;
                        }
                    }
                }
                // keep the id attribute DOC puts on headings (cross-reference targets)
                let id = attr_value(e.attrs, "id").map(|v| format!(" id=\"{}\"", v.replace('"', "&quot;"))).unwrap_or_default();
                out.push_str(&format!("<h{nl}{cls}{id}>{inner}</h{nl}>\n"));
                *after_h4 = nl == 4;
            } else if e.tag == "p" {
                let see = strip_tags(e.inner).starts_with("See");
                let cls = if *after_h4 && !see { " class=\"indented\"" } else { "" };
                out.push_str(&format!("<p{cls}>{}</p>\n", e.inner.trim()));
            } else if e.tag == "ul" || e.tag == "ol" {
                let li_class = match (kind, e.tag) {
                    (Kind::TnIntro, "ol") => "num-2",
                    (Kind::BcIntro, "ol") => "num-3",
                    (_, "ol") => "num-2",
                    _ => "bullet-3",
                };
                out.push_str(&format!("<{}>\n", e.tag));
                for li in elements(e.inner).iter().filter(|x| x.tag == "li") {
                    if kind == Kind::TwDef {
                        // an item with a list inside it is the item, then the inner items (one level of bullets in the look): no `li` is left without a class
                        let mut items = Vec::new();
                        li_items(li.inner, &mut items);
                        for item in items {
                            out.push_str(&format!("<li class=\"{li_class}\">{item}</li>\n"));
                        }
                    } else {
                        out.push_str(&format!("<li class=\"{li_class}\">{}</li>\n", strip_li(li.inner)));
                    }
                }
                out.push_str(&format!("</{}>\n", e.tag));
                *after_h4 = false;
            } else if kind == Kind::TwDef && e.tag != "hr" {
                // an element the look has no rule for (a block quote, a table) is kept as it is: a definition is the resource's text and none of it is dropped
                out.push_str(&format!("<{}{}{}>{}</{}>\n", e.tag, if e.attrs.is_empty() { "" } else { " " }, e.attrs, e.inner, e.tag));
            }
        }
    }
    /// The items of a list item: its own text, then (flattened, in order) the items of the lists inside it.
    fn li_items(inner: &str, out: &mut Vec<String>) {
        let t = inner.trim();
        match ["<ul", "<ol"].iter().filter_map(|m| t.find(m)).min() {
            None => out.push(strip_li(t)),
            Some(at) => {
                let lead = strip_li(t[..at].trim());
                if !strip_tags(&lead).is_empty() {
                    out.push(lead);
                }
                for list in elements(&t[at..]).iter().filter(|e| e.tag == "ul" || e.tag == "ol") {
                    for li in elements(list.inner).iter().filter(|x| x.tag == "li") {
                        li_items(li.inner, out);
                    }
                }
            }
        }
    }
    fn strip_li(s: &str) -> String {
        // `<li><p>text</p></li>` (loose list) to the text
        let t = s.trim();
        match elements(t).as_slice() {
            [p] if p.tag == "p" => p.inner.trim().to_string(),
            _ => t.to_string(),
        }
    }
    let els = elements(content);
    let mut after_h4 = false;
    walk(kind, &els, chapter_intro, &mut out, &mut after_h4);
    out
}

/// Rewrite the parts in place into the proposed look.
pub fn restructure(parts: &mut Vec<Part>) {
    let mut res = Res::Other;
    let mut seen_scripture = false;
    let mut first_h1 = true;
    let mut out: Vec<Part> = Vec::with_capacity(parts.len() + 8);
    let mut tn_intro_seen_after_scripture = false;
    for p in parts.drain(..) {
        let c = p.content.trim();
        if let Some(title) = c.strip_prefix("<h1 class='book-name'>").and_then(|t| t.strip_suffix("</h1>")) {
            // by the resource type's code, which the heading's part carries, and not by the words of the heading (they will be in the document's language)
            res = match p.resource_type.as_deref() {
                Some("tn") => Res::Tn,
                Some("bc") => Res::Bc,
                // the heading of the definitions block (the interleaver marks it with `add_page_break`): the entries after it are classified as definitions
                Some("tw") if p.add_page_break => Res::TwDefs,
                Some("tw") => Res::Tw,
                Some("ulb") => Res::Ulb,
                _ => Res::Other,
            };
            if res == Res::Ulb {
                seen_scripture = true;
                tn_intro_seen_after_scripture = false;
            }
            // the definitions block starts a page: a page break class on its title, and no line space before it (the page break is the space). Nothing before it (a document of
            // the definitions alone): no page break either, as there is no line space before a document's first title
            let page_break = res == Res::TwDefs && !first_h1;
            if !first_h1 && !page_break {
                out.push(Part { content: "<p class=\"line-space\"></p>".to_string(), ..p.clone() });
            }
            first_h1 = false;
            let class = if page_break { format!("resource-title {PAGE_BREAK_CLASS}") } else { "resource-title".to_string() };
            out.push(Part { content: format!("<h1 class=\"{class}\">{title}</h1>"), ..p });
            continue;
        }
        if c == "&nbsp;" {
            continue; // DOC's spacer part: the line-space paragraph before each h1 replaces it
        }
        let kind = kind_of(res, c, seen_scripture);
        let chapter_intro = res == Res::Tn && seen_scripture_or_chapter(&out) && !tn_intro_seen_after_scripture;
        if kind == Kind::TnIntro && chapter_intro {
            tn_intro_seen_after_scripture = false;
        }
        let content = match kind {
            Kind::Scripture => p.content.clone(),
            Kind::Other => p.content.clone(),
            k => render(k, c, kind == Kind::TnIntro && is_chapter_intro(c)),
        };
        out.push(Part { content, ..p });
    }
    *parts = out;
}

fn seen_scripture_or_chapter(_out: &[Part]) -> bool {
    true
}

/// A TN chapter intro starts with `<h2>… General Notes`; the book intro with `<h2>Introduction to …`.
fn is_chapter_intro(content: &str) -> bool {
    elements(content).first().is_some_and(|e| e.tag == "h2" && strip_tags(e.inner).contains("General Notes"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heading(title: &str, resource_type: Option<&str>) -> Part {
        let mut p = Part::new(format!("<h1 class='book-name'>{title}</h1>"), false);
        p.resource_type = resource_type.map(str::to_string);
        p
    }

    fn notes_after(h: Part) -> Part {
        let mut parts = vec![h, Part::new("<div><h4>Note</h4><p>text</p></div>", false)];
        restructure(&mut parts);
        parts.remove(parts.len() - 1)
    }

    /// The section is classified by the resource type's code the heading's part carries, not by the words of the heading: a heading in any language works, and the
    /// English words without a code are no longer enough.
    #[test]
    fn a_heading_is_classified_by_its_resource_type_code_not_by_its_words() {
        let plain = "<div><h4>Note</h4><p>text</p></div>";
        let english = notes_after(heading("Translation Notes", Some("tn")));
        let spanish = notes_after(heading("Notas de traducci\u{f3}n", Some("tn")));
        let no_code = notes_after(heading("Translation Notes", None));
        assert_ne!(english.content, plain, "a Translation Notes section is restructured");
        assert_eq!(spanish.content, english.content, "the same section under a heading in Spanish");
        assert_eq!(no_code.content, plain, "the words alone no longer classify (the code does)");
        assert_eq!(notes_after(heading("Bible Commentary", Some("tq"))).content, plain, "a type the look does not restructure");
    }

    /// With `xref_links` on the verse heading is `<h4 id="...">`: the part is still the notes (verse reference level 2, note title level 4, the note text indented).
    #[test]
    fn notes_whose_verse_heading_carries_an_id_are_classified_as_notes() {
        let with_id = "<div><h4 id=\"en-065-ch-001-v-001\">Jude 1:1</h4><h5>Note</h5><p>text</p></div>";
        let without = "<div><h4>Jude 1:1</h4><h5>Note</h5><p>text</p></div>";
        let mut a = vec![heading("Translation Notes", Some("tn")), Part::new(with_id, false)];
        let mut b = vec![heading("Translation Notes", Some("tn")), Part::new(without, false)];
        restructure(&mut a);
        restructure(&mut b);
        assert_eq!(a[1].content, "<h2 class=\"tn-verse-ref\" id=\"en-065-ch-001-v-001\">Jude 1:1</h2>\n<h4 class=\"tn-note\">Note</h4>\n<p class=\"indented\">text</p>\n");
        assert_eq!(b[1].content, a[1].content.replace(" id=\"en-065-ch-001-v-001\"", ""), "the same look with and without the id");
    }

    /// A `div` that does not start with the heading is not the notes, whatever it contains further in.
    #[test]
    fn a_div_that_starts_with_something_else_is_not_the_notes() {
        assert!(!is_tn_notes_part("<div><p>x</p><h4>Note</h4></div>"));
        assert!(!is_tn_notes_part("<h4 id=\"a\">Jude 1:1</h4>"));
        assert!(is_tn_notes_part("<div><h4 id=\"a\" class=\"b\">Jude 1:1</h4></div>"));
    }

    #[test]
    fn the_heading_itself_is_written_as_before() {
        let mut parts = vec![heading("Translation Notes", Some("tn")), heading("Bible Commentary", Some("bc"))];
        restructure(&mut parts);
        let contents: Vec<&str> = parts.iter().map(|p| p.content.as_str()).collect();
        assert_eq!(contents, ["<h1 class=\"resource-title\">Translation Notes</h1>", "<p class=\"line-space\"></p>", "<h1 class=\"resource-title\">Bible Commentary</h1>"]);
    }
}
