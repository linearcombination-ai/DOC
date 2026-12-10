//! Port of python/docx/gen_docx.py: the parts' HTML to WordprocessingML paragraphs (one table maps tag and class to a Word style), links and bookmarks,
//! the numbering restarts, the cut of the body into continuous sections at the resource titles (`plan_sections`), and the assembly of the package. Every
//! rule of the Python is kept on purpose (the acceptance test is a byte comparison against it): the two passes (the first finds the ids a bookmark can be
//! written for and the anchors that are linked to), one relationship per distinct external URL, an empty bookmark where a linked id sits (the first holder of
//! an id wins), and a link whose bookmark is not written is plain text plus a warning.

use crate::base::{bidi_for, build_base_full, escape, sect, BIDI, W};
use crate::error::DocxError;
use crate::html::{tokenize_checked, Tok};
use crate::script::{self, LabelLang};
use crate::{Built, Job};
use doc_look::py_strip;
use doc_look::table::LOOK;
use sha1::{Digest, Sha1};
use std::collections::BTreeSet;

const FRAME: &str = r#"<w:framePr w:dropCap="drop" w:lines="2" w:hSpace="72" w:wrap="around" w:vAnchor="text" w:hAnchor="text"/>"#;
const LINK_RPR: &str = r#"<w:rStyle w:val="PlainHyperlinkChar0"/>"#;
/// The class of a cross-reference link (`doc_model::model::XREF_CLASS`; the writer depends on no stage, so the value is written once more here and a test pins them equal).
pub const XREF_CLASS: &str = "doc-xref";
/// The class of a note's paragraph (a footnote or cross reference under a chapter's text or a verse), of its caller (`sup`) and of the reference at its head (`b`): the table
/// maps the paragraph to `NoteText` and the caller to the character style `NoteCaller`; inside a note paragraph `b` is bold and `i` italic (nowhere else).
pub const NOTE_CLASS: &str = "doc-note";
/// The class of a title that starts a page (`doc_model::model::PAGE_BREAK_CLASS`, written once more here and pinned equal by a test): its paragraph is `w:pageBreakBefore`.
pub const PAGE_BREAK_CLASS: &str = "page-break-before";
const NOTE_CALLER_CLASS: &str = "doc-note-caller";
const NOTE_REF_CLASS: &str = "doc-note-ref";
const BLOCKS: [&str; 8] = ["h1", "h2", "h3", "h4", "h5", "h6", "p", "li"];
const REL_FONT_TABLE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/fontTable";
const DECL: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const CT: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";
const REL_HYPERLINK: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";

/// The one table: (tag, class) to a Word style id (python/docx/gen_docx.py `STYLE_FOR`; the CSS selectors in doc-look's table are the same keys).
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
        // the notice for a language with no verse text: Normal, with the quiet look written on its runs (no style of its own, so no other document changes)
        ("p", doc_look::html::VERSE_NOTICE_CLASS) => "Normal",
        ("p", "ulb-text") => "UlbText",
        ("p", "ulb-poetry-1") => "UlbPoetry1",
        ("p", "ulb-poetry-2") => "UlbPoetry2",
        ("p", "ulb-chapter-num") => "UlbChapterNumber",
        ("p", NOTE_CLASS) => "NoteText",
        ("li", "num-2") => "ListNumber2",
        ("li", "num-3") => "ListNumber3",
        ("li", "bullet-3") => "ListBullet3",
        _ => return None,
    })
}

/// A Word bookmark name for an HTML id: `b_`, the id with every character outside `A-Za-z0-9` replaced by `_` (first 24 characters), `_`, and 8 hex digits of
/// the id's SHA-1.
pub fn bookmark_name(anchor: &str) -> String {
    let safe: String = anchor.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).take(24).collect();
    let digest = Sha1::digest(anchor.as_bytes());
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!("b_{safe}_{}", &hex[..8])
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
    xml: Vec<String>,
    cur: Option<(String, String)>,
    /// the open paragraph is the one that text outside any block opened (`open_implicit`), not one a block tag opened
    implicit: bool,
    runs: Vec<String>,
    sup: bool,
    /// the `sup` being read is a note caller (`class="doc-note-caller"`): the character style `NoteCaller`, not `VerseNumber`
    sup_caller: bool,
    /// inside a note paragraph: the text is in a `b` (the reference at the head of the note) or an `i` (a quotation or alternate translation)
    bold: bool,
    italic: bool,
    /// the `b` being read is the note's reference (`class="doc-note-ref"`): digits and a colon, fenced in a right-to-left part like a verse number
    note_ref: bool,
    /// the open block's class has the page break word (a title that starts a page)
    page_break: bool,
    list_num_id: i64,
    next_num_id: i64,
    /// the `w:numId` of every ordered list, in order
    pub nums: Vec<i64>,
    /// `ol`, `ul` or empty
    list_kind: String,
    pub warnings: Vec<String>,
    /// the tags the tokenizer found suspect (a quote never closed, a tag never closed): reported by `suspect_tag_warnings`, a few lines, never one per tag
    suspect_tags: Vec<String>,
    known_ids: BTreeSet<String>,
    /// the ids that get a bookmark (`None`: every id, the first pass)
    linked: Option<BTreeSet<String>>,
    /// the ids that got a bookmark: the first holder of an id wins, one bookmark per name
    written: BTreeSet<String>,
    /// every `#id` link target seen inside a block
    anchors: BTreeSet<String>,
    /// URL to relationship id, in the order first seen
    externals: Vec<(String, String)>,
    cur_ids: Vec<String>,
    pending_ids: Vec<String>,
    cur_text: Vec<String>,
    bookmark_id: i64,
    link_start: Option<usize>,
    link_target: String,
    /// the link being read is a cross-reference link (`class="doc-xref"`: a Translation Notes reference to another note, a Translation Words link in a note): a real
    /// internal hyperlink with no character style (captain: no underline and no colour on these in Word, the print stays clean)
    link_plain: bool,
    /// the id of an internal link that has no bookmark to go to
    link_dead: String,
    /// the ids of the internal links left as text (reported by `dead_link_warnings`, never one line per link)
    dead: BTreeSet<String>,
    /// one entry per body paragraph written: a resource title (with its text), a line space, or content
    kinds: Vec<Kind>,
    /// Whether a paragraph in the chapter style was written: the running header's chapter field (`STYLEREF`) needs one to read.
    has_chapter: bool,
    /// the book name of the part being fed, and of each entry of `kinds` (the running header's left text)
    cur_book: String,
    books: Vec<String>,
    links_internal: usize,
    links_external: usize,
    /// the faces the text's non-Latin scripts name (`script.rs`), for the font table
    fonts: BTreeSet<&'static str>,
    /// the right-to-left label language of the document (`Job::label_lang`), if it has one
    label: Option<&'static LabelLang>,
    /// whether the part being fed is right to left (`Job::rtl`, from the heart language's direction): every paragraph of it is `w:bidi`, and its verse numbers are fenced
    /// with right-to-left marks (see [`doc_look::html::VERSE_NUMBER_MARK`])
    part_rtl: bool,
}

#[derive(Clone, PartialEq)]
enum Kind {
    Title(String),
    Space,
    Content,
}

impl Body {
    fn new(known_ids: BTreeSet<String>, linked: Option<BTreeSet<String>>, label: Option<&'static LabelLang>) -> Body {
        Body { known_ids, linked, bookmark_id: 100, next_num_id: 20, label, ..Body::default() }
    }

    fn feed(&mut self, html: &str) {
        let (tokens, suspect) = tokenize_checked(html);
        self.suspect_tags.extend(suspect);
        for t in tokens {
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
        // a part is one `add_html_to_document` call of DOC's Python: the paragraph that text outside a block opened does not run on into the next part
        self.close_implicit();
    }

    /// Text outside any block (the verse layouts' `<span class="verse"><span class="verse">text</span></span>` is a part of its own) opens a Normal paragraph, as html4docx
    /// does (`add_paragraph` when text arrives and no paragraph is open); it takes the ids waiting for the next block, as a block would.
    fn open_implicit(&mut self) {
        self.cur = Some(("p".to_string(), String::new()));
        self.implicit = true;
        self.runs.clear();
        self.cur_text.clear();
        self.cur_ids = std::mem::take(&mut self.pending_ids);
    }

    /// Ends the paragraph that text outside a block opened: html4docx writes it stripped, so the white space the part has around the text is not in the paragraph.
    fn close_implicit(&mut self) {
        if !self.implicit {
            return;
        }
        self.implicit = false;
        const END: &str = "</w:t></w:r>";
        while let Some(last) = self.runs.last_mut() {
            let Some(body) = last.strip_suffix(END) else { break };
            let Some(at) = body.rfind('>') else { break };
            let text = &body[at + 1..];
            let kept = text.trim_end_matches(doc_look::is_py_space);
            if kept.len() == text.len() {
                break;
            }
            if kept.is_empty() {
                self.runs.pop();
                continue;
            }
            *last = format!("{}{kept}{END}", &body[..=at]);
            break;
        }
        self.end_link();
        self.emit();
        self.cur = None;
    }

    fn note_id(&mut self, value: &str) {
        if self.cur.is_some() {
            self.cur_ids.push(value.to_string());
        } else {
            self.pending_ids.push(value.to_string());
        }
    }

    fn start(&mut self, tag: &str, attrs: &[(String, String)]) {
        let cls = attrs.iter().find(|(k, _)| k == "class").map(|(_, v)| v.as_str()).unwrap_or("");
        if tag == "ol" || tag == "ul" {
            self.list_kind = tag.to_string();
            if tag == "ol" {
                self.list_num_id = self.next_num_id;
                self.nums.push(self.list_num_id);
                self.next_num_id += 1;
            }
        } else if BLOCKS.contains(&tag) {
            self.close_implicit();
            let first = cls.split(doc_look::is_py_space).find(|w| !w.is_empty()).unwrap_or("");
            self.cur = Some((tag.to_string(), first.to_string()));
            self.page_break = cls.split(doc_look::is_py_space).any(|w| w == PAGE_BREAK_CLASS);
            self.runs.clear();
            self.cur_text.clear();
            self.cur_ids = std::mem::take(&mut self.pending_ids);
        } else if tag == "sup" {
            self.sup = true;
            self.sup_caller = cls.split(doc_look::is_py_space).any(|w| w == NOTE_CALLER_CLASS);
        } else if (tag == "b" || tag == "i") && self.in_note() {
            if tag == "b" {
                self.bold = true;
                self.note_ref = cls.split(doc_look::is_py_space).any(|w| w == NOTE_REF_CLASS);
            } else {
                self.italic = true;
            }
        } else if tag == "br" {
            self.runs.push("<w:r><w:br/></w:r>".into());
        } else if tag == "a" && self.cur.is_some() {
            self.link_start = Some(self.runs.len());
            self.link_dead.clear();
            self.link_plain = cls.split(doc_look::is_py_space).any(|w| w == XREF_CLASS);
            let href = attrs.iter().find(|(k, _)| k == "href").map(|(_, v)| v.as_str()).unwrap_or("");
            self.link_target = self.link_target_of(href);
        }
        for (k, v) in attrs {
            if k == "id" && !v.is_empty() {
                self.note_id(v);
            }
        }
    }

    /// `#id` stays as it is (checked at the end of the link), an external URL is registered (one relationship per URL); anything else has no target (plain text).
    fn link_target_of(&mut self, href: &str) -> String {
        if href.starts_with('#') && href.len() > 1 {
            self.anchors.insert(href[1..].to_string());
            if !self.known_ids.contains(&href[1..]) {
                self.link_dead = href[1..].to_string(); // no bookmark will be written for it: plain text, not a link
                return String::new();
            }
            return href.to_string();
        }
        if href.starts_with("http://") || href.starts_with("https://") || href.starts_with("mailto:") {
            if let Some((_, rid)) = self.externals.iter().find(|(u, _)| u == href) {
                return rid.clone();
            }
            let rid = format!("rIdX{}", self.externals.len() + 1);
            self.externals.push((href.to_string(), rid.clone()));
            return rid;
        }
        String::new()
    }

    /// the open block is a note's paragraph
    fn in_note(&self) -> bool {
        self.cur.as_ref().is_some_and(|(t, c)| t == "p" && c == NOTE_CLASS)
    }

    fn end(&mut self, tag: &str) {
        if tag == "sup" {
            self.sup = false;
            self.sup_caller = false;
        } else if tag == "b" {
            self.bold = false;
            self.note_ref = false;
        } else if tag == "i" {
            self.italic = false;
        } else if tag == "a" {
            self.end_link();
        } else if tag == "ol" || tag == "ul" {
            self.list_kind.clear();
        } else if BLOCKS.contains(&tag) && self.cur.as_ref().is_some_and(|c| c.0 == tag) {
            self.end_link();
            self.emit();
            self.cur = None;
        }
    }

    fn end_link(&mut self) {
        let Some(start) = self.link_start.take() else { return };
        let target = std::mem::take(&mut self.link_target);
        let dead = std::mem::take(&mut self.link_dead);
        if start >= self.runs.len() {
            return;
        }
        if !dead.is_empty() {
            self.dead.insert(dead);
            return;
        }
        if target.is_empty() {
            return;
        }
        let open = if let Some(name) = target.strip_prefix('#') {
            self.links_internal += 1;
            format!(r#"<w:hyperlink w:anchor="{}" w:history="1">"#, bookmark_name(name))
        } else {
            self.links_external += 1;
            format!(r#"<w:hyperlink r:id="{target}" w:history="1">"#)
        };
        let inner: String = self.runs.drain(start..).collect();
        self.runs.push(format!("{open}{inner}</w:hyperlink>"));
    }

    fn data(&mut self, data: &str) {
        if self.cur.is_none() {
            if py_strip(data).is_empty() {
                return;
            }
            self.open_implicit();
        }
        for (i, piece) in data.split('\t').enumerate() {
            if i > 0 {
                self.runs.push("<w:r><w:tab/></w:r>".into());
            }
            if piece.is_empty() {
                continue;
            }
            let mut text = piece.replace('\n', " ");
            if py_strip(&text).is_empty() && self.runs.is_empty() {
                continue;
            }
            if self.implicit && self.runs.is_empty() {
                text = text.trim_start_matches(doc_look::is_py_space).to_string();
            }
            let style = if self.sup && self.sup_caller {
                r#"<w:rStyle w:val="NoteCaller"/>"#
            } else if self.sup {
                r#"<w:rStyle w:val="VerseNumber"/>"#
            } else if self.link_start.is_some() && !self.link_target.is_empty() && !self.link_plain {
                // an `a` with a target: the text is styled as a link, whether or not the hyperlink is written at the end
                LINK_RPR
            } else {
                ""
            };
            let notice = self.cur.as_ref().is_some_and(|(t, c)| t == "p" && c == doc_look::html::VERSE_NOTICE_CLASS);
            // a verse number in right-to-left text is fenced by a right-to-left mark on each side: the number is a run of digits, a weak character that the bidi algorithm joins to a
            // left-to-right neighbour (W7), so after a verse that ends in Latin letters (a name, a URL, a numeral run) the number would sit on the wrong side of that run's
            // full stop, and before a verse that begins with Latin letters it would read after them. The marks are strong right-to-left and invisible; see `VERSE_NUMBER_MARK`
            // (a note's caller and the reference at its head are fenced the same way: they are digits too)
            let verse_rtl = self.part_rtl && (self.sup || self.note_ref) && !py_strip(&text).is_empty();
            let run_text = if verse_rtl { doc_look::html::fence_verse_number(&text) } else { text.clone() };
            // text of a script the Latin face lacks (Gujarati, Arabic, ...) is a run that names a face Word has for it; Latin, Greek and Cyrillic text is one run as before
            for seg in script::segments_in(&run_text, self.label) {
                if let Some(s) = seg.script {
                    self.fonts.insert(s.font);
                }
                // the notice's quiet look: italic, grey, 9 pt, after `w:rFonts` in the schema's order (the complex-script twins only for text of a complex script, as `doc-wordtable` does).
                // In a document whose label language is right to left the notice is upright: Arabic script has no italic, and Word would slant the letters by shearing them (the PDF
                // does the same, `rtl_css`: `html[dir=rtl] p.verse-notice { font-style: normal }`), so there is no `w:i` and no `w:iCs` on its runs; the grey and the size stay.
                let complex = seg.script.is_some_and(|s| s.slot == script::Slot::ComplexScript);
                // a note's reference is bold and its quotation italic (`w:b`, `w:bCs` for complex-script text, `w:i`, `w:iCs`: the schema's order, after `w:rFonts`); in a right-to-left
                // part the quotation is upright (Arabic script has no italic and Word would shear the letters, as for the notice; the PDF's `div.rtl p.doc-note i` does the same)
                let italic = self.italic && !self.part_rtl;
                let note_face = format!("{}{}", if self.bold { if complex { "<w:b/><w:bCs/>" } else { "<w:b/>" } } else { "" }, if italic { if complex { "<w:i/><w:iCs/>" } else { "<w:i/>" } } else { "" });
                let after = if notice {
                    let h = doc_look::html::NOTICE_HALF_POINTS;
                    let italic = if self.label.is_some() { "" } else { "<w:i/>" };
                    let italic_cs = if complex && self.label.is_none() { "<w:iCs/>" } else { "" };
                    format!(r#"{italic}{italic_cs}<w:color w:val="{}"/><w:sz w:val="{h}"/>{}"#, doc_look::html::NOTICE_COLOR, if complex { format!(r#"<w:szCs w:val="{h}"/>"#) } else { String::new() })
                } else {
                    note_face
                };
                let mut inner = script::rpr_inner(style, &after, seg.script);
                // the number's run is itself right to left in a right-to-left part (`w:rtl`, the same condition as the paragraph's `w:bidi`): Word 2013 on Windows lays the run out by its own
                // direction, and with only the marks it put the number on the wrong side of a Latin word that begins the verse. `w:rtl` goes before `w:cs` and `w:lang` in the schema's order
                // (a number in Arabic-Indic digits already has it from its script's row)
                if verse_rtl && !inner.contains("<w:rtl/>") {
                    inner = match inner.find("<w:cs/>") {
                        Some(at) => format!("{}<w:rtl/>{}", &inner[..at], &inner[at..]),
                        None => format!("{inner}<w:rtl/>"),
                    };
                }
                let rpr = if inner.is_empty() { String::new() } else { format!("<w:rPr>{inner}</w:rPr>") };
                self.runs.push(format!(r#"<w:r>{rpr}<w:t xml:space="preserve">{}</w:t></w:r>"#, escape(seg.text)));
            }
            self.cur_text.push(text);
        }
    }

    /// An empty bookmark for each id of the element that a link points at (the first holder of an id gets it, a second holder gets none).
    fn bookmarks(&mut self) -> String {
        let mut out = String::new();
        for anchor in self.cur_ids.clone() {
            if self.linked.as_ref().is_none_or(|l| l.contains(&anchor)) && !self.written.contains(&anchor) {
                self.written.insert(anchor.clone());
                self.bookmark_id += 1;
                out += &format!(r#"<w:bookmarkStart w:id="{}" w:name="{}"/><w:bookmarkEnd w:id="{}"/>"#, self.bookmark_id, bookmark_name(&anchor), self.bookmark_id);
            }
        }
        out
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
        // a title that starts a page: `w:pageBreakBefore` follows `w:pStyle` (and `w:keepNext`, `w:keepLines`) and comes before `w:framePr`, `w:numPr` and `w:bidi` in the schema's order
        if self.page_break && style == "Heading1" {
            ppr += "<w:pageBreakBefore/>";
        }
        if style == "UlbChapterNumber" {
            self.has_chapter = true;
            ppr += &format!("<w:keepNext/>{FRAME}");
        }
        if tag == "li" {
            let num = if self.list_kind == "ol" { self.list_num_id } else { 3 };
            ppr += &format!(r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="{num}"/></w:numPr>"#);
        }
        // Direction. Every paragraph of a right-to-left part is `w:bidi` (the part's own text direction: Word then reads the styles' `w:ind left`, `w:firstLine` and a list's
        // `lvlJc left` as start edges, which is the mirror image the PDF writes out by hand; no style of the table has a `w:jc` of left or right, only centre). Otherwise the
        // paragraphs that are words of the label set (a resource's title, the verse notice) are `w:bidi` when the document's label language is right to left and the words
        // start right to left. `w:bidi` goes after `w:keepNext`, `w:framePr` and `w:numPr` and before `w:spacing`, `w:ind` and `w:jc` (the schema's order; none of those three
        // is written here, a section's `w:sectPr` is added after it)
        if self.part_rtl {
            ppr += BIDI;
        } else if self.label.is_some() && ((style == "Heading1" && cls == "resource-title") || cls == doc_look::html::VERSE_NOTICE_CLASS) {
            ppr += bidi_for(&self.cur_text.concat(), self.label);
        }
        let mut runs = self.runs.concat();
        if style == "LineSpace" {
            runs.clear();
        }
        let marks = self.bookmarks();
        if style == "Heading1" || !py_strip(&runs).is_empty() || !marks.is_empty() || style == "LineSpace" {
            self.kinds.push(if style == "Heading1" && cls == "resource-title" {
                Kind::Title(py_strip(&self.cur_text.concat()).to_string())
            } else if style == "LineSpace" {
                Kind::Space
            } else {
                Kind::Content
            });
            self.books.push(self.cur_book.clone());
            self.xml.push(format!("<w:p><w:pPr>{ppr}</w:pPr>{marks}{runs}</w:p>"));
        }
    }
}

/// Add an abstractNum for List Number 2/3 and one `w:num` per ordered list to the numbering part.
pub fn numbering_patch(xml: &str, nums: &[i64]) -> Result<String, DocxError> {
    let lvl = r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>"#;
    let abstract_num = format!(r#"<w:abstractNum w:abstractNumId="10"><w:nsid w:val="5A00000A"/><w:multiLevelType w:val="singleLevel"/>{lvl}</w:abstractNum>"#);
    let nums_xml: String = nums.iter().map(|n| format!(r#"<w:num w:numId="{n}"><w:abstractNumId w:val="10"/></w:num>"#)).collect();
    let first = xml.find("<w:num ").ok_or_else(|| DocxError::render("the numbering part has no w:num"))?;
    Ok(format!("{}{}{}", &xml[..first], abstract_num, xml[first..].replace("</w:numbering>", &format!("{nums_xml}</w:numbering>"))))
}

/// The relationship id of the header part of a resource title (`rIdH2`, the default header, when there is none).
fn header_rid(book: &str, title: &str, headers: &[(String, String)]) -> String {
    match headers.iter().position(|(b, t)| b == book && t == title).filter(|_| !title.is_empty()) {
        Some(i) => format!("rIdHR{i}"),
        None => "rIdH2".to_string(),
    }
}

const MAX_DEAD_LINK_WARNINGS: usize = 3;
const MAX_SUSPECT_TAG_WARNINGS: usize = 3;

/// The first few tags the tokenizer found suspect (an attribute value with a new line, `<` or `>` in it, or far too long: a quote that was never closed, which makes the reader
/// take everything up to the next quote for attributes; a tag never closed), then one line for the rest. A report only: what the writer makes of such a tag is Python's.
fn suspect_tag_warnings(suspect: &[String]) -> Vec<String> {
    let mut out: Vec<String> = suspect.iter().take(MAX_SUSPECT_TAG_WARNINGS).cloned().collect();
    if suspect.len() > MAX_SUSPECT_TAG_WARNINGS {
        out.push(format!("{} more tags like these were read with a quote or a bracket that never closed", suspect.len() - MAX_SUSPECT_TAG_WARNINGS));
    }
    out
}

/// One warning for each of the first few (sorted) ids that a link points at and the document does not have, then one line for the rest: a whole Bible has
/// thousands, and the report (the worker's answer, the findings) must stay small (python/docx/gen_docx.py `dead_link_warnings`).
fn dead_link_warnings(dead: &BTreeSet<String>) -> Vec<String> {
    let mut out: Vec<String> = dead.iter().take(MAX_DEAD_LINK_WARNINGS).map(|i| format!("internal link to #{i} has no target in the document; left as text")).collect();
    if dead.len() > MAX_DEAD_LINK_WARNINGS {
        out.push(format!("{} more internal links have no target in the document; left as text", dead.len() - MAX_DEAD_LINK_WARNINGS));
    }
    out
}

/// Cut the body into continuous sections at the resource titles, so the running header names the resource of the page, never a later one. Returns the
/// header label of every section and the index of the last paragraph of every section but the last. A title that follows content starts a new section
/// unless the section already has that label (two runs of one resource are one section); titles that follow each other with nothing but line spaces
/// between (a book name, then the resource title) share one section, labelled with the last; content before the first title belongs to a first section
/// with the label "" (python/docx/gen_docx.py `plan_sections`).
///
/// `books` has the book name of every entry of `kinds` (the running header's left text). A section has one book: the book of its title (of its first
/// content when it has no title yet); content of another book after content, or a title of another book, ends the section and starts one with the
/// same label and the new book (a chapter of the next language) (`plan_sections_by_book`). Returns (label, book) of every section and the ends.
fn plan_sections(kinds: &[Kind], books: &[String]) -> (Vec<(String, String)>, Vec<usize>) {
    let book_of = |i: usize| books.get(i).cloned().unwrap_or_default();
    let mut labels = vec![(book_of(0), String::new())]; // (book, label)
    let mut ends = Vec::new();
    let mut has_content = false;
    for (i, kind) in kinds.iter().enumerate() {
        let b = book_of(i);
        match kind {
            Kind::Content => {
                let last = labels.len() - 1;
                if !has_content {
                    if !labels[last].1.is_empty() {
                        labels[last].0 = b;
                    }
                } else if !labels[last].1.is_empty() && b != labels[last].0 {
                    ends.push(i - 1);
                    let label = labels[last].1.clone();
                    labels.push((b, label));
                }
                has_content = true;
            }
            Kind::Space => {}
            Kind::Title(label) => {
                let last = labels.len() - 1;
                if !has_content {
                    labels[last] = (b, label.clone());
                } else if labels[last].1 != *label || labels[last].0 != b {
                    ends.push(i - 1);
                    labels.push((b, label.clone()));
                    has_content = false;
                }
            }
        }
    }
    (labels, ends)
}

/// The whole package, in the order the Python writes it.
pub fn build(job: &Job) -> Result<Built, DocxError> {
    let look = &LOOK;
    // the book name of each part: its own, else the part before it, the first the job's
    let mut part_books: Vec<&str> = Vec::with_capacity(job.parts.len());
    let mut current = job.book;
    for i in 0..job.parts.len() {
        if let Some(b) = job.books.get(i).copied().filter(|b| !b.is_empty()) {
            current = b;
        }
        part_books.push(current);
    }
    // first pass: the ids a bookmark can be written for and the anchors that are linked to
    let label = job.label_lang.and_then(script::label_language);
    let mut probe = Body::new(BTreeSet::new(), None, label);
    for part in job.parts {
        probe.feed(part);
    }
    let linked: BTreeSet<String> = probe.anchors.intersection(&probe.written).cloned().collect();
    let mut p = Body::new(probe.written, Some(linked), label);
    for (i, (part, book)) in job.parts.iter().zip(&part_books).enumerate() {
        p.cur_book = (*book).to_string();
        p.part_rtl = job.rtl.get(i).copied().unwrap_or(false);
        p.feed(part);
    }

    let (labels, ends) = plan_sections(&p.kinds, &p.books);
    // one header per (book, resource title): the same resource of another language's book has its own
    let mut headers: Vec<(String, String)> = Vec::new();
    for l in &labels {
        if !l.1.is_empty() && !headers.contains(l) {
            headers.push(l.clone());
        }
    }
    let mut xml = p.xml.clone();
    for (i, last) in ends.iter().enumerate() {
        let s = sect(look, false, &header_rid(&labels[i].0, &labels[i].1, &headers), "rIdF2", i > 0);
        match xml.get_mut(*last) {
            Some(par) => *par = par.replacen("</w:pPr>", &format!("{s}</w:pPr>"), 1),
            None => return Err(DocxError::render("a section ends after the last paragraph")),
        }
    }
    let final_sect = sect(look, false, &header_rid(&labels[labels.len() - 1].0, &labels[labels.len() - 1].1, &headers), "rIdF2", labels.len() > 1);

    let titles: Vec<String> = headers.iter().map(|(_, t)| t.clone()).collect();
    let books: Vec<String> = headers.iter().map(|(b, _)| b.clone()).collect();
    let mut files = build_base_full(look, job.title1, job.title2, "", job.book, &titles, &books, job.year, job.page_footer, job.generated_on, label, p.has_chapter);
    // the faces of the titles and running headers (the body's are in `p.fonts`)
    let mut fonts = p.fonts.clone();
    fonts.extend(script::faces_of_in([job.title1, job.title2].into_iter().chain(titles.iter().map(String::as_str)).chain(books.iter().map(String::as_str)).chain([job.book]).chain(job.page_footer).chain(job.generated_on), label));
    let font_table = script::font_table(&fonts, W, DECL);
    for (name, data) in files.iter_mut() {
        let text = |d: &Vec<u8>| String::from_utf8(d.clone()).map_err(|e| DocxError::render(format!("{name} is not UTF-8: {e}")));
        match name.as_str() {
            "word/document.xml" => {
                let s = text(data)?;
                let cut = s.rfind("<w:sectPr>").ok_or_else(|| DocxError::render("the base document has no sectPr"))?;
                let tail = s[cut..].split_once("</w:sectPr>").ok_or_else(|| DocxError::render("the base document's sectPr is not closed"))?.1;
                *data = format!("{}{}{}{}", &s[..cut], xml.concat(), final_sect, tail).into_bytes();
            }
            "word/numbering.xml" => *data = numbering_patch(&text(data)?, &p.nums)?.into_bytes(),
            "[Content_Types].xml" if font_table.is_some() => {
                let o = format!(r#"<Override PartName="/word/fontTable.xml" ContentType="{CT}.fontTable+xml"/>"#);
                *data = text(data)?.replace("</Types>", &format!("{o}</Types>")).into_bytes();
            }
            "word/_rels/document.xml.rels" if font_table.is_some() => {
                let r = format!(r#"<Relationship Id="rIdFT" Type="{REL_FONT_TABLE}" Target="fontTable.xml"/>"#);
                let mut s = text(data)?.replace("</Relationships>", &format!("{r}</Relationships>"));
                if !p.externals.is_empty() {
                    let rels: String = p
                        .externals
                        .iter()
                        .map(|(url, rid)| format!(r#"<Relationship Id="{rid}" Type="{REL_HYPERLINK}" Target="{}" TargetMode="External"/>"#, escape(url).replace('"', "&quot;")))
                        .collect();
                    s = s.replace("</Relationships>", &format!("{rels}</Relationships>"));
                }
                *data = s.into_bytes();
            }
            "word/_rels/document.xml.rels" if !p.externals.is_empty() => {
                let rels: String = p
                    .externals
                    .iter()
                    .map(|(url, rid)| format!(r#"<Relationship Id="{rid}" Type="{REL_HYPERLINK}" Target="{}" TargetMode="External"/>"#, escape(url).replace('"', "&quot;")))
                    .collect();
                *data = text(data)?.replace("</Relationships>", &format!("{rels}</Relationships>")).into_bytes();
            }
            _ => {}
        }
    }
    if let Some(t) = font_table {
        files.push(("word/fontTable.xml".into(), t.into_bytes()));
    }
    Ok(Built {
        files,
        warnings: p.warnings.iter().cloned().chain(dead_link_warnings(&p.dead)).chain(suspect_tag_warnings(&p.suspect_tags)).collect(),
        paragraphs: p.xml.len(),
        sections: labels.len(),
        header_parts: headers.len(),
        rtl_parts: job.rtl.iter().take(job.parts.len()).filter(|r| **r).count(),
        links_external: p.links_external,
        links_internal: p.links_internal,
    })
}
