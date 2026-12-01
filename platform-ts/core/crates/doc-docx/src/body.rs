//! Port of python/docxgen/gen_docx.py: the parts' HTML to WordprocessingML paragraphs (one style table maps tag and class to a Word style), links and
//! bookmarks, the numbering restarts, the cut of the body into continuous sections at the resource titles, and the assembly of the package.

use crate::base::{build_base, escape, escape_attr, running_header, sect};
use crate::error::DocxError;
use crate::html::{tokenize, Tok};
use crate::{Built, Job};
use doc_look::table::LOOK;
use doc_look::py_strip;
use sha1::{Digest, Sha1};
use std::collections::BTreeSet;

const FRAME: &str = r#"<w:framePr w:dropCap="drop" w:lines="2" w:hSpace="72" w:wrap="around" w:vAnchor="text" w:hAnchor="text"/>"#;
const LINK_RPR: &str = r#"<w:rPr><w:rStyle w:val="PlainHyperlinkChar0"/></w:rPr>"#;
const BLOCKS: [&str; 8] = ["h1", "h2", "h3", "h4", "h5", "h6", "p", "li"];
const REL_HYPERLINK: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";
const REL_HEADER: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header";
const HEADER_CT: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml";

/// The one table: (tag, class) to a Word style id (python/docxgen/gen_docx.py `STYLE_FOR`; the CSS selectors in doc-look's table are the same keys).
fn style_for(tag: &str, cls: &str) -> Option<&'static str> {
    Some(match (tag, cls) {
        ("h1", "resource-title") => "Heading1",
        ("h2", "") | ("h2", "tn-verse-ref") => "Heading2",
        ("h3", "") => "Heading3",
        ("h4", "") | ("h4", "tn-note") | ("h4", "bc-question") => "Heading4",
        ("h5", "") => "Heading5",
        ("p", "") | ("p", "tw-list") => "Normal",
        ("p", "indented") => "IndentedDefinitionText",
        ("p", "line-space") => "LineSpace",
        ("p", "ulb-text") => "UlbText",
        ("p", "ulb-poetry-1") => "UlbPoetry1",
        ("p", "ulb-poetry-2") => "UlbPoetry2",
        ("p", "ulb-chapter-num") => "UlbChapterNumber",
        ("li", "num-2") => "ListNumber2",
        ("li", "num-3") => "ListNumber3",
        ("li", "bullet-3") => "ListBullet3",
        _ => return None,
    })
}

/// A Word bookmark name for an HTML id: letters, digits and underscores, starts with a letter, at most 40 characters, and the same id always gives the same
/// name (a hash suffix keeps two ids that differ only in punctuation or length apart).
pub fn bookmark_name(anchor: &str) -> String {
    let safe: String = anchor.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).take(20).collect();
    let digest = Sha1::digest(anchor.as_bytes());
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!("doc_{safe}_{}", &hex[..10])
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Every `id="..."` / `id='...'` value in the parts' HTML (regex `\bid\s*=\s*("..."|'...')` over the raw text): the targets an internal link can point at.
pub fn known_ids(html: &str, into: &mut BTreeSet<String>) {
    let b = html.as_bytes();
    let mut i = 0;
    while let Some(p) = html[i..].find("id") {
        let s = i + p;
        i = s + 2;
        if html[..s].chars().next_back().is_some_and(is_word) {
            continue;
        }
        let mut j = s + 2;
        while html[j..].chars().next().is_some_and(doc_look::is_py_space) {
            j += html[j..].chars().next().map_or(1, char::len_utf8);
        }
        if b.get(j) != Some(&b'=') {
            continue;
        }
        j += 1;
        while html[j..].chars().next().is_some_and(doc_look::is_py_space) {
            j += html[j..].chars().next().map_or(1, char::len_utf8);
        }
        if let Some(q) = b.get(j).copied().filter(|c| *c == b'"' || *c == b'\'') {
            if let Some(e) = html[j + 1..].find(q as char) {
                if e > 0 {
                    into.insert(html[j + 1..j + 1 + e].to_string());
                }
                i = j + 1 + e + 1;
            }
        }
    }
}

/// What a paragraph is for the section planner.
#[derive(Clone, PartialEq, Debug)]
pub enum Kind {
    /// A Heading 1 paragraph, with its text.
    Title(String),
    /// A "Line space" paragraph.
    Space,
    Content,
}

enum Link {
    Anchor(String),
    Rid(String),
}

/// Python's `repr()` of a string, as far as the warnings use it.
fn py_repr(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::from(quote);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || c as u32 == 0x7f => out.push_str(&format!("\\x{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

#[derive(Default)]
pub struct Body {
    anchors: BTreeSet<String>,
    cur_ids: Vec<String>,
    bookmarked: BTreeSet<String>,
    next_bookmark_id: i64,
    link: Option<Link>,
    link_runs: Vec<String>,
    pub rels: Vec<(String, String)>,
    pub links_internal: usize,
    pub links_external: usize,
    pub xml: Vec<String>,
    pub kinds: Vec<Kind>,
    plain: String,
    cur: Option<(String, String)>,
    runs: Vec<String>,
    sup: bool,
    list_num_id: i64,
    next_num_id: i64,
    pub nums: Vec<i64>,
    ordered: bool,
    pub warnings: Vec<String>,
}

impl Body {
    pub fn new(anchors: BTreeSet<String>) -> Body {
        Body { anchors, next_bookmark_id: 100, next_num_id: 20, ..Body::default() }
    }

    /// Feed the parts' HTML (all of it, as one document).
    pub fn feed(&mut self, html: &str) {
        for t in tokenize(html) {
            match t {
                Tok::Start { tag, attrs, self_close } => {
                    self.start(&tag, &attrs);
                    if self_close {
                        self.end(&tag);
                    }
                }
                Tok::End(tag) => self.end(&tag),
                Tok::Data(text) => self.data(&text),
            }
        }
    }

    fn add(&mut self, run: String) {
        if self.link.is_some() {
            self.link_runs.push(run)
        } else {
            self.runs.push(run)
        }
    }

    fn start(&mut self, tag: &str, attrs: &[(String, String)]) {
        let get = |k: &str| attrs.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str()).unwrap_or("");
        let cls = get("class").split(doc_look::is_py_space).find(|w| !w.is_empty()).unwrap_or("").to_string();
        if tag == "a" {
            self.open_link(get("href"));
        }
        if tag == "ol" || tag == "ul" {
            self.ordered = tag == "ol";
            if tag == "ol" {
                self.list_num_id = self.next_num_id;
                self.nums.push(self.list_num_id);
                self.next_num_id += 1;
            }
        } else if BLOCKS.contains(&tag) {
            self.cur = Some((tag.to_string(), cls));
            self.runs.clear();
            self.plain.clear();
        } else if tag == "sup" {
            self.sup = true;
        } else if tag == "br" {
            self.add("<w:r><w:br/></w:r>".into());
        }
        if !get("id").is_empty() {
            self.cur_ids.push(get("id").to_string());
        }
    }

    fn open_link(&mut self, href: &str) {
        self.link = None;
        if self.cur.is_none() {
            return;
        }
        if let Some(target) = href.strip_prefix('#') {
            if self.anchors.contains(target) {
                self.link = Some(Link::Anchor(bookmark_name(target)));
            } else {
                self.warnings.push(format!("internal link to #{target} has no target in the document; left as text"));
            }
        } else if href.starts_with("http://") || href.starts_with("https://") || href.starts_with("mailto:") {
            let rid = format!("rIdLink{}", self.rels.len() + 1);
            self.rels.push((rid.clone(), href.to_string()));
            self.link = Some(Link::Rid(rid));
        }
        self.link_runs.clear();
    }

    fn close_link(&mut self) {
        if let Some(l) = self.link.take() {
            if !self.link_runs.is_empty() {
                let (attr, val, internal) = match &l {
                    Link::Anchor(v) => ("w:anchor", v, true),
                    Link::Rid(v) => ("r:id", v, false),
                };
                self.runs.push(format!(r#"<w:hyperlink {attr}="{val}" w:history="1">{}</w:hyperlink>"#, self.link_runs.concat()));
                if internal {
                    self.links_internal += 1
                } else {
                    self.links_external += 1
                }
            }
        }
        self.link_runs.clear();
    }

    fn end(&mut self, tag: &str) {
        if tag == "a" {
            self.close_link();
        } else if tag == "sup" {
            self.sup = false;
        } else if tag == "ol" || tag == "ul" {
            self.ordered = false;
        } else if BLOCKS.contains(&tag) && self.cur.as_ref().is_some_and(|c| c.0 == tag) {
            self.close_link();
            self.emit();
            self.cur = None;
        }
    }

    fn data(&mut self, data: &str) {
        if self.cur.is_none() {
            return;
        }
        for (i, piece) in data.split('\t').enumerate() {
            if i > 0 {
                self.add("<w:r><w:tab/></w:r>".into());
            }
            if piece.is_empty() {
                continue;
            }
            let text = piece.replace('\n', " ");
            if py_strip(&text).is_empty() && self.runs.is_empty() && self.link_runs.is_empty() {
                continue;
            }
            let rpr = if self.link.is_some() {
                LINK_RPR
            } else if self.sup {
                r#"<w:rPr><w:rStyle w:val="VerseNumber"/></w:rPr>"#
            } else {
                ""
            };
            self.add(format!(r#"<w:r>{rpr}<w:t xml:space="preserve">{}</w:t></w:r>"#, escape(&text)));
            self.plain.push_str(&text);
        }
    }

    fn emit(&mut self) {
        let Some((tag, cls)) = self.cur.clone() else { return };
        let style = match style_for(&tag, &cls).or_else(|| style_for(&tag, "")) {
            Some(s) => s,
            None => {
                self.warnings.push(format!("no style for <{tag} class={}>", py_repr(&cls)));
                "Normal"
            }
        };
        let mut ppr = format!(r#"<w:pStyle w:val="{style}"/>"#);
        if style == "UlbChapterNumber" {
            ppr += &format!("<w:keepNext/>{FRAME}");
        }
        if tag == "li" {
            let num = if self.ordered { self.list_num_id } else { 3 };
            ppr += &format!(r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="{num}"/></w:numPr>"#);
        }
        let mut runs = self.runs.concat();
        if style == "LineSpace" {
            runs.clear();
        }
        if style == "Heading1" || !py_strip(&runs).is_empty() || style == "LineSpace" {
            let wrapped = self.bookmarked_runs(&runs);
            self.xml.push(format!("<w:p><w:pPr>{ppr}</w:pPr>{wrapped}</w:p>"));
            self.kinds.push(if style == "Heading1" {
                Kind::Title(py_strip(&self.plain).to_string())
            } else if style == "LineSpace" {
                Kind::Space
            } else {
                Kind::Content
            });
        }
        self.cur_ids.clear();
    }

    /// The runs wrapped in one bookmark per `id` of the element (the target of an internal link); the first holder of an id wins.
    fn bookmarked_runs(&mut self, runs: &str) -> String {
        let (mut starts, mut ends) = (String::new(), String::new());
        for id in self.cur_ids.clone() {
            if self.bookmarked.contains(&id) || !self.anchors.contains(&id) {
                continue;
            }
            self.bookmarked.insert(id.clone());
            let n = self.next_bookmark_id;
            self.next_bookmark_id += 1;
            starts += &format!(r#"<w:bookmarkStart w:id="{n}" w:name="{}"/>"#, bookmark_name(&id));
            ends += &format!(r#"<w:bookmarkEnd w:id="{n}"/>"#);
        }
        format!("{starts}{runs}{ends}")
    }
}

/// Cut the body into continuous sections at the resource titles, so the running header can name the resource in force at the top of a page. Returns the header
/// label of every section and the index of the last paragraph of every section but the last. A title that follows content starts a new section labelled with its
/// text (unless the section already has that label); titles that follow each other with nothing but line spaces between share one section, labelled with the last
/// of them; content before the first title belongs to a first section with the label "".
pub fn plan_sections(kinds: &[Kind]) -> (Vec<String>, Vec<usize>) {
    let mut labels = vec![String::new()];
    let mut ends = Vec::new();
    let mut has_content = false;
    for (i, k) in kinds.iter().enumerate() {
        match k {
            Kind::Content => has_content = true,
            Kind::Title(label) => {
                if !has_content {
                    if let Some(last) = labels.last_mut() {
                        *last = label.clone();
                    }
                } else if labels.last() != Some(label) {
                    ends.push(i.saturating_sub(1));
                    labels.push(label.clone());
                    has_content = false;
                }
            }
            Kind::Space => {}
        }
    }
    (labels, ends)
}

/// Add an abstractNum for List Number 2/3 and one `w:num` per ordered list to the numbering part.
pub fn numbering_patch(xml: &str, nums: &[i64]) -> Result<String, DocxError> {
    let lvl = r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>"#;
    let abstract_num = format!(r#"<w:abstractNum w:abstractNumId="10"><w:nsid w:val="5A00000A"/><w:multiLevelType w:val="singleLevel"/>{lvl}</w:abstractNum>"#);
    let nums_xml: String = nums.iter().map(|n| format!(r#"<w:num w:numId="{n}"><w:abstractNumId w:val="10"/></w:num>"#)).collect();
    let first = xml.find("<w:num ").ok_or_else(|| DocxError::render("the numbering part has no w:num"))?;
    Ok(format!("{}{}{}", &xml[..first], abstract_num, xml[first..].replace("</w:numbering>", &format!("{nums_xml}</w:numbering>"))))
}

/// The whole package (see the module comment), in the order the Python writes it.
pub fn build(job: &Job) -> Result<Built, DocxError> {
    let look = &LOOK;
    let mut base = build_base(look, job.title1, job.title2, "", job.book);
    let mut ids = BTreeSet::new();
    for p in job.parts {
        known_ids(p, &mut ids);
    }
    let mut p = Body::new(ids);
    p.feed(&job.parts.concat());
    let (labels, ends) = plan_sections(&p.kinds);
    let mut header_ids: Vec<(String, String)> = Vec::new();
    for label in &labels {
        if !label.is_empty() && !header_ids.iter().any(|(l, _)| l == label) {
            header_ids.push((label.clone(), format!("rIdHL{}", header_ids.len() + 1)));
        }
    }
    // the body section properties for section `index`: its resource's header part (header2 when it has no resource), the shared footer
    let sect_for = |index: usize, continuous: bool| -> String {
        let label = labels.get(index).map(String::as_str).unwrap_or("");
        let header = header_ids.iter().find(|(l, _)| l == label).map(|(_, r)| r.as_str()).unwrap_or("rIdH2");
        sect(look, false, header, "rIdF2", continuous)
    };
    let mut paragraphs = p.xml.clone();
    for (n, end) in ends.iter().enumerate() {
        // the section that ends at paragraph `end` is section n; the first body section starts on a new page (after the cover), the others are continuous
        let s = sect_for(n, n > 0);
        if let Some(par) = paragraphs.get_mut(*end) {
            *par = par.replacen("</w:pPr>", &format!("{s}</w:pPr>"), 1);
        }
    }
    for (name, data) in base.iter_mut() {
        let text = |d: &Vec<u8>| String::from_utf8(d.clone()).map_err(|e| DocxError::render(format!("{name} is not UTF-8: {e}")));
        match name.as_str() {
            "word/document.xml" => {
                let s = text(data)?;
                let cut = s.rfind("<w:sectPr>").ok_or_else(|| DocxError::render("the base document has no sectPr"))?;
                let tail = s[cut..].split_once("</w:sectPr>").ok_or_else(|| DocxError::render("the base document's sectPr is not closed"))?.1;
                *data = format!("{}{}{}{}", &s[..cut], paragraphs.concat(), sect_for(labels.len() - 1, labels.len() > 1), tail).into_bytes();
            }
            "word/numbering.xml" => *data = numbering_patch(&text(data)?, &p.nums)?.into_bytes(),
            "word/_rels/document.xml.rels" if !p.rels.is_empty() || !header_ids.is_empty() => {
                let mut rels: String = p.rels.iter().map(|(rid, url)| format!(r#"<Relationship Id="{rid}" Type="{REL_HYPERLINK}" Target="{}" TargetMode="External"/>"#, escape_attr(url))).collect();
                for (n, (_, rid)) in header_ids.iter().enumerate() {
                    rels += &format!(r#"<Relationship Id="{rid}" Type="{REL_HEADER}" Target="headerL{}.xml"/>"#, n + 1);
                }
                *data = text(data)?.replace("</Relationships>", &format!("{rels}</Relationships>")).into_bytes();
            }
            "[Content_Types].xml" if !header_ids.is_empty() => {
                let o: String = (1..=header_ids.len()).map(|n| format!(r#"<Override PartName="/word/headerL{n}.xml" ContentType="{HEADER_CT}"/>"#)).collect();
                *data = text(data)?.replace("</Types>", &format!("{o}</Types>")).into_bytes();
            }
            _ => {}
        }
    }
    for (n, (label, _)) in header_ids.iter().enumerate() {
        base.push((format!("word/headerL{}.xml", n + 1), running_header(job.book, label).into_bytes()));
    }
    Ok(Built {
        files: base,
        warnings: p.warnings.clone(),
        paragraphs: p.xml.len(),
        sections: labels.len(),
        header_parts: header_ids.len(),
        links_external: p.links_external,
        links_internal: p.links_internal,
    })
}
