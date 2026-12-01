//! Helpers that read a generated docx the way a checker would (port of python/tests/docx_inspect.py): the XML parts as a small tree, paragraphs with their
//! style and text, resolved style properties, hyperlinks and bookmarks, and the section structure.
#![allow(dead_code)]

use doc_docx::{build_docx, Job};
use std::collections::BTreeMap;
use std::io::{Cursor, Read};

#[derive(Debug, Default, Clone)]
pub struct Node {
    pub name: String,
    pub attrs: BTreeMap<String, String>,
    pub children: Vec<Node>,
    pub text: String,
}

impl Node {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.get(name).map(String::as_str)
    }
    pub fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }
    /// Every descendant (document order) with this name.
    pub fn iter<'a>(&'a self, name: &str, out: &mut Vec<&'a Node>) {
        for c in &self.children {
            if c.name == name {
                out.push(c);
            }
            c.iter(name, out);
        }
    }
    pub fn all(&self, name: &str) -> Vec<&Node> {
        let mut v = Vec::new();
        self.iter(name, &mut v);
        v
    }
    /// The text of every `w:t` below.
    pub fn text_of(&self) -> String {
        self.all("w:t").iter().map(|t| t.text.as_str()).collect()
    }
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let e = rest[i..].find(';').unwrap_or_else(|| panic!("a bare & in XML text: {rest:?}")) + i;
        let name = &rest[i + 1..e];
        match name {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            n if n.starts_with("#x") => out.push(char::from_u32(u32::from_str_radix(&n[2..], 16).expect("hex")).expect("char")),
            n if n.starts_with('#') => out.push(char::from_u32(n[1..].parse().expect("dec")).expect("char")),
            other => panic!("unexpected entity &{other};"),
        }
        rest = &rest[e + 1..];
    }
    out.push_str(rest);
    out
}

/// Parse an XML part (names keep their prefix: `w:p`, `r:id`). Panics when the part is not well formed (balanced, quoted attributes, known entities):
/// the test for "a malformed part raises".
pub fn parse(xml: &[u8]) -> Node {
    let text = std::str::from_utf8(xml).expect("utf8");
    let mut stack: Vec<Node> = vec![Node::default()];
    let mut rest = text;
    while !rest.is_empty() {
        match rest.find('<') {
            None => {
                stack.last_mut().expect("stack").text.push_str(&unescape(rest));
                break;
            }
            Some(i) => {
                if i > 0 {
                    stack.last_mut().expect("stack").text.push_str(&unescape(&rest[..i]));
                }
                let close = rest[i..].find('>').expect("an unterminated tag") + i;
                let inner = &rest[i + 1..close];
                rest = &rest[close + 1..];
                if inner.starts_with('?') {
                    continue;
                }
                if let Some(name) = inner.strip_prefix('/') {
                    let n = stack.pop().expect("stack");
                    assert_eq!(n.name, name.trim(), "mismatched end tag");
                    stack.last_mut().expect("a closing tag with no open element").children.push(n);
                } else {
                    let empty = inner.ends_with('/');
                    let inner = inner.trim_end_matches('/');
                    let (name, mut attrs_text) = inner.split_once(' ').unwrap_or((inner, ""));
                    let mut node = Node { name: name.to_string(), ..Node::default() };
                    loop {
                        attrs_text = attrs_text.trim_start();
                        if attrs_text.is_empty() {
                            break;
                        }
                        let eq = attrs_text.find('=').expect("an attribute without a value");
                        let key = attrs_text[..eq].trim();
                        let after = &attrs_text[eq + 1..];
                        let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'').expect("an unquoted attribute value");
                        let end = after[1..].find(quote).expect("an unterminated attribute value") + 1;
                        node.attrs.insert(key.to_string(), unescape(&after[1..end]));
                        attrs_text = &after[end + 1..];
                    }
                    if empty {
                        stack.last_mut().expect("stack").children.push(node);
                    } else {
                        stack.push(node);
                    }
                }
            }
        }
    }
    assert_eq!(stack.len(), 1, "unclosed elements");
    let mut root = stack.pop().expect("root");
    assert_eq!(root.children.len(), 1, "one root element");
    root.children.remove(0)
}

pub struct Docx {
    pub parts: Vec<(String, Vec<u8>)>,
    pub warnings: Vec<String>,
}

impl Docx {
    pub fn xml(&self, name: &str) -> Node {
        parse(&self.raw(name))
    }
    pub fn raw(&self, name: &str) -> Vec<u8> {
        self.parts.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("no part {name}")).1.clone()
    }
    pub fn names(&self) -> Vec<&str> {
        self.parts.iter().map(|(n, _)| n.as_str()).collect()
    }
}

pub const TITLE1: &str = "Cebuano (Cebuano): Translation Notes for Luke";
pub const TITLE2: &str = "English (English): Translation Notes for Luke";

pub fn build_with(parts: &[&str], book: &str, t1: &str, t2: &str) -> Docx {
    let (zip, built) = build_docx(&Job { book, title1: t1, title2: t2, parts }).expect("build");
    let mut archive = zip::ZipArchive::new(Cursor::new(zip)).expect("zip");
    let parts = (0..archive.len())
        .map(|i| {
            let mut f = archive.by_index(i).expect("entry");
            let mut data = Vec::new();
            f.read_to_end(&mut data).expect("read");
            (f.name().map(|n| n.to_string()).expect("name"), data)
        })
        .collect();
    Docx { parts, warnings: built.warnings }
}

pub fn build(parts: &[&str]) -> Docx {
    build_with(parts, "Luke", TITLE1, TITLE2)
}

#[derive(Debug, Clone)]
pub struct Para {
    pub style: String,
    pub text: String,
    /// Runs that carry their own bold, size, italic or font.
    pub run_overrides: usize,
    pub has_page_break: bool,
    pub has_section_break: bool,
}

fn style_of(p: &Node) -> String {
    p.child("w:pPr").and_then(|ppr| ppr.child("w:pStyle")).and_then(|s| s.attr("w:val")).unwrap_or("").to_string()
}

pub fn paragraphs(z: &Docx) -> Vec<Para> {
    let doc = z.xml("word/document.xml");
    doc.all("w:p")
        .into_iter()
        .map(|p| {
            let ppr = p.child("w:pPr");
            let overrides = p
                .all("w:r")
                .iter()
                .filter(|r| r.child("w:rPr").is_some_and(|rpr| ["w:b", "w:sz", "w:i", "w:rFonts"].iter().any(|n| rpr.child(n).is_some())))
                .count();
            Para {
                style: style_of(p),
                text: p.text_of(),
                run_overrides: overrides,
                has_page_break: p.all("w:br").iter().any(|b| b.attr("w:type") == Some("page")),
                has_section_break: ppr.is_some_and(|x| x.child("w:sectPr").is_some()),
            }
        })
        .collect()
}

/// Bold and size of a paragraph style as Word resolves them (own value, else the style it is based on).
pub fn style_props(z: &Docx, style_id: &str) -> BTreeMap<&'static str, String> {
    let styles_root = z.xml("word/styles.xml");
    let styles: BTreeMap<String, &Node> = styles_root.all("w:style").into_iter().filter_map(|s| s.attr("w:styleId").map(|id| (id.to_string(), s))).collect();
    let mut props = BTreeMap::new();
    let mut sid = Some(style_id.to_string());
    while let Some(id) = sid {
        let Some(s) = styles.get(&id) else { break };
        if let Some(rpr) = s.child("w:rPr") {
            if let Some(b) = rpr.child("w:b").filter(|_| !props.contains_key("bold")) {
                props.insert("bold", if matches!(b.attr("w:val"), Some("0" | "false")) { "false" } else { "true" }.to_string());
            }
            if let Some(sz) = rpr.child("w:sz").filter(|_| !props.contains_key("size")) {
                props.insert("size", sz.attr("w:val").unwrap_or("").to_string());
            }
        }
        sid = s.child("w:basedOn").and_then(|b| b.attr("w:val")).map(str::to_string);
    }
    props
}

/// (kind, target, text) per w:hyperlink in the body: `anchor` (internal bookmark) or `external` (URL looked up in the relationships).
pub fn hyperlinks(z: &Docx) -> Vec<(String, String, String)> {
    let rels_root = z.xml("word/_rels/document.xml.rels");
    let rels: BTreeMap<String, String> = rels_root.children.iter().map(|r| (r.attr("Id").unwrap_or("").to_string(), r.attr("Target").unwrap_or("").to_string())).collect();
    let doc = z.xml("word/document.xml");
    doc.all("w:hyperlink")
        .into_iter()
        .filter_map(|h| {
            let text = h.text_of();
            if let Some(a) = h.attr("w:anchor") {
                Some(("anchor".to_string(), a.to_string(), text))
            } else {
                h.attr("r:id").map(|rid| ("external".to_string(), rels.get(rid).cloned().unwrap_or_else(|| format!("MISSING:{rid}")), text))
            }
        })
        .collect()
}

pub fn bookmark_names(z: &Docx) -> Vec<String> {
    z.xml("word/document.xml").all("w:bookmarkStart").iter().map(|b| b.attr("w:name").unwrap_or("").to_string()).collect()
}

#[derive(Debug, Clone)]
pub struct BodyPara {
    pub style: String,
    pub text: String,
    /// The resource name in the header of the section this paragraph is in ("" when the header has none).
    pub header_label: String,
    pub section: usize,
}

/// The resource name of a header part: its text without the book (first run) and the chapter field result.
fn header_label_text(z: &Docx, part_name: &str, book: &str) -> String {
    let root = z.xml(part_name);
    let texts: Vec<String> = root.all("w:t").iter().map(|t| t.text.clone()).filter(|t| t != book).collect();
    match texts.first() {
        Some(t) if !t.chars().all(|c| c.is_ascii_digit()) || t.is_empty() => t.clone(),
        _ => String::new(),
    }
}

/// Every paragraph after the cover section, each with the header label of the section it belongs to.
pub fn body_paragraphs(z: &Docx, book: &str) -> Vec<BodyPara> {
    let rels_root = z.xml("word/_rels/document.xml.rels");
    let rels: BTreeMap<String, String> = rels_root.children.iter().map(|r| (r.attr("Id").unwrap_or("").to_string(), r.attr("Target").unwrap_or("").to_string())).collect();
    let doc = z.xml("word/document.xml");
    let body = doc.child("w:body").expect("body");
    let mut sections: Vec<(Vec<(String, String)>, String)> = Vec::new();
    let mut current: Vec<(String, String)> = Vec::new();
    let mut close = |sect: &Node, current: &mut Vec<(String, String)>| {
        let rid = sect.child("w:headerReference").and_then(|r| r.attr("r:id")).expect("headerReference");
        sections.push((std::mem::take(current), rels.get(rid).cloned().expect("relationship")));
    };
    for child in &body.children {
        if child.name == "w:p" {
            current.push((style_of(child), child.text_of()));
            if let Some(sect) = child.child("w:pPr").and_then(|ppr| ppr.child("w:sectPr")) {
                close(sect, &mut current);
            }
        } else if child.name == "w:sectPr" {
            close(child, &mut current);
        }
    }
    let mut out = Vec::new();
    for (n, (paras, part_name)) in sections.iter().enumerate().skip(1) {
        let label = header_label_text(z, &format!("word/{part_name}"), book);
        out.extend(paras.iter().map(|(style, text)| BodyPara { style: style.clone(), text: text.clone(), header_label: label.clone(), section: n }));
    }
    out
}
