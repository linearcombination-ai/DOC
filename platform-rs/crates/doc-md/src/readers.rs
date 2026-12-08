//! C9 `md-readers`: DOC's `parsing.py` readers for Translation Notes (TN), Condensed TN
//! (TNC), Translation Questions (TQ), Translation Words (TW) and Bible Commentary (BC),
//! as pure functions over a [`Tree`]. The output is the typed-book seam of slice S1
//! (`model::NoteBook`, `TwBook`, `BcBook`), so S1's interleavers consume it unchanged.
//!
//! USFM is not read here (P3). The shell supplies, per found resource, a [`Dto`] (the
//! lookup result) and the resource's directory in the tree.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::links::{
    self, py_strip, transform_ta_and_tn_links, transform_tw_links, LinkEnv, PyError, ReaderCompat, Req, Res,
};
use crate::markdown;
use doc_model::model::{Finding, BcBook, BcChapter, BookCode, Chapters, Direction, NoteBook, NoteChapter, TwBook, TwEntry, Verse};
use doc_model::tables;
use doc_model::tree::{path_name, path_stem, Tree};

/// A found `ResourceLookupDto` plus the directory the shell cloned it into.
#[derive(Clone, Debug, Deserialize)]
pub struct Dto {
    pub lang_code: String,
    #[serde(default)]
    pub lang_name: String,
    pub resource_type: String,
    #[serde(default)]
    pub resource_type_name: String,
    pub book_code: String,
    #[serde(default)]
    pub lang_direction: Direction,
    /// Directory in the tree (relative to the assets root), e.g. `en_tn`.
    pub dir: String,
}

#[derive(Clone, Debug, Default)]
pub struct ReadBooks {
    pub tn: Vec<NoteBook>,
    pub tnc: Vec<NoteBook>,
    pub tq: Vec<NoteBook>,
    pub tw: Vec<TwBook>,
    pub bc: Vec<BcBook>,
    /// The Translation Notes references to another note that could not become a link (the note is not in the repository, its book is not requested; they are
    /// plain text), one `xref_dead_in_output` finding per language and resource type with a count and samples (only when `xref_links` is on). The
    /// interleaver adds the links whose target the finished document lacks, and the pipeline merges the two.
    pub xref_dead: Vec<Finding>,
    /// References written with an English book name in the source text of a non-English tn, tq or tw, one entry per
    /// (language, resource type, book), in reading order. The text itself is never changed, see [`EnglishRefs`].
    pub english_refs: Vec<EnglishRefs>,
}

/// What the readers saw in the source text of one resource: references (`Rom 12:18`, `(Jude 1:8)`) that start with an
/// English book name, abbreviation or USFM code, in a language that has its own name for that book. The source text is passed
/// through exactly as written (captain: DOC localizes what it generates, not what the resource says); this is only the
/// report the pipeline turns into the finding `english_book_name_in_source`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnglishRefs {
    pub lang: String,
    /// `tn`, `tq` or `tw` (never `tn-condensed`: English only).
    pub resource_type: String,
    /// The note's or question's book (lower case); `None` for Translation Words, whose articles are not book-specific.
    pub book: Option<String>,
    pub count: usize,
    /// The first (at most [`MAX_SAMPLES`]) distinct references as written, each cut to [`SAMPLE_CHARS`] characters.
    pub samples: Vec<String>,
}

pub const MAX_SAMPLES: usize = 2;
pub const SAMPLE_CHARS: usize = 40;

pub struct ReaderSettings {
    pub generate_docx: bool,
    /// `settings.SHOW_TN_BOOK_INTRO`
    pub show_tn_book_intro: bool,
    pub compat: ReaderCompat,
    /// Option (a deployment setting, `DOC_XREF_LINKS`, on by default): the links in the notes of Translation Notes (a reference to another note, a Translation
    /// Words link in an introduction) are working links (`<a class="doc-xref" href="#id">`), the notes carry the `id` they point at, and the interleaver keeps a link
    /// only when its id is in the document. Off: every one of them is its text.
    pub xref_links: bool,
    /// The heading language's own name for a book, by `(lang_code, lower-case book code)`: what the
    /// verse heading of a TN/TNC/TQ verse (`Jude 1:3`) shows in place of the English name. Prepared
    /// by the caller (the language's own USFM name, else the shared names list; already fenced for a
    /// right-to-left language, see [`heading_book_name`]). Empty: every heading is English, as built.
    pub heading_names: BTreeMap<(String, String), String>,
    /// The language's own name for every book it has one for (and that differs from the English one), by `(lang_code,
    /// lower-case book code)`. Used only to decide whether a reference in the source text written with an English book name
    /// is worth a finding (`ReadBooks::english_refs`, see [`crate::bookrefs`]): the text itself is never changed. Empty: no
    /// finding.
    pub own_names: BTreeMap<(String, String), String>,
}

/// The name a verse heading shows for `book` in `lang`: the entry of [`ReaderSettings::heading_names`]
/// when the language is not English and has a (non-empty) name there, else the English name. Only the
/// heading goes through here; the body text and its links are never touched.
fn heading_name(cx: &Ctx<'_>, lang: &str, book: &str) -> Res<String> {
    let english = english_name(book)?;
    if lang == "en" || lang.starts_with("en-") {
        return Ok(english.to_string());
    }
    Ok(cx
        .settings
        .heading_names
        .get(&(lang.to_string(), book.to_lowercase()))
        .filter(|n| !n.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| english.to_string()))
}

/// A book name as it goes into a verse heading of a heading language that reads `rtl`: a name that
/// ends in a Latin (or other left-to-right) run would pull the number after it into that run
/// (`Name 1:3` read left to right: the number on the wrong side), so such a name is followed by one
/// right-to-left mark, the same invisible strong character that fences verse numbers in Word and in
/// the PDF (`doc_look::html::VERSE_NUMBER_MARK`). A name that ends right to left, and every
/// left-to-right language, is returned as it is.
pub fn heading_book_name(name: &str, rtl: bool) -> String {
    const RLM: char = '\u{200F}';
    if !rtl {
        return name.to_string();
    }
    let is_rtl_char = |c: char| matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF);
    match name.chars().rev().find(|c| c.is_alphabetic() || *c == RLM) {
        Some(c) if c != RLM && !is_rtl_char(c) => format!("{name}{RLM}"),
        _ => name.to_string(),
    }
}

fn english_name(code: &str) -> Res<&'static str> {
    tables::BOOKS
        .iter()
        .find(|(c, _, _)| *c == code)
        .map(|(_, n, _)| *n)
        .ok_or_else(|| PyError::new("KeyError", format!("'{code}'")))
}

/// Python `int(str)` for the strings DOC passes (digits, optional sign and whitespace).
pub fn py_int(s: &str) -> Res<i64> {
    let t = py_strip(s);
    let (neg, digits) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let mut value: i64 = 0;
    let mut prev_us = true; // leading underscore is invalid
    let mut any = false;
    for c in digits.chars() {
        if c == '_' {
            if prev_us {
                return Err(PyError::new("ValueError", format!("invalid literal for int() with base 10: '{s}'")));
            }
            prev_us = true;
            continue;
        }
        let d = c.to_digit(10).or_else(|| unicode_decimal(c));
        match d {
            Some(d) => {
                value = value.saturating_mul(10).saturating_add(i64::from(d));
                prev_us = false;
                any = true;
            }
            None => return Err(PyError::new("ValueError", format!("invalid literal for int() with base 10: '{s}'"))),
        }
    }
    if !any || prev_us {
        return Err(PyError::new("ValueError", format!("invalid literal for int() with base 10: '{s}'")));
    }
    Ok(if neg { -value } else { value })
}

/// Decimal digit value of a non-ASCII Unicode `Nd` character (Python's `int` accepts them).
fn unicode_decimal(c: char) -> Option<u32> {
    use unicode_general_category::{get_general_category, GeneralCategory};
    if get_general_category(c) != GeneralCategory::DecimalNumber {
        return None;
    }
    // Nd blocks are contiguous runs of ten starting at a code point whose offset is 0.
    let mut zero = c as u32;
    while zero > 0 {
        let prev = char::from_u32(zero - 1)?;
        if get_general_category(prev) == GeneralCategory::DecimalNumber && (c as u32 - (zero - 1)) < 10 {
            zero -= 1;
        } else {
            break;
        }
    }
    Some((c as u32 - zero) % 10)
}

/// `clean_numeric_string`: keep `str.isdigit()` characters.
fn clean_numeric_string(s: &str) -> String {
    use unicode_general_category::{get_general_category, GeneralCategory};
    s.chars()
        .filter(|c| c.is_ascii_digit() || get_general_category(*c) == GeneralCategory::DecimalNumber)
        .collect()
}

fn sub_heading(html: &str, from: &str, to: &str, compat: ReaderCompat) -> String {
    if compat.heading_substring_replace {
        // re.sub("h1", "h5", html): the literal two characters, anywhere
        html.replace(from, to)
    } else {
        html.replace(&format!("<{from}"), &format!("<{to}")).replace(&format!("</{from}"), &format!("</{to}"))
    }
}

struct Ctx<'a> {
    tree: &'a Tree,
    settings: &'a ReaderSettings,
    requests: &'a [Req],
    dirs: &'a [(Req, String)],
    dead: std::rc::Rc<std::cell::RefCell<doc_model::xref::Dead>>,
    /// `settings.own_names` grouped by language, built once.
    own_names: BTreeMap<String, BTreeMap<String, String>>,
    english_refs: std::cell::RefCell<Vec<EnglishRefs>>,
    /// Translation Words directories already looked at: every request of a language reads the same articles, which are counted once.
    tw_scanned: std::cell::RefCell<std::collections::BTreeSet<String>>,
}

impl<'a> Ctx<'a> {
    fn env<'b>(&'b self, tw_words: &'b BTreeMap<String, String>) -> LinkEnv<'b>
    where
        'a: 'b,
    {
        let mut env = LinkEnv::new(self.requests, tw_words, self.tree, self.settings.compat, self.dirs);
        env.xref_links = self.settings.xref_links;
        env.dead = self.dead.clone();
        env
    }

    /// [`Ctx::env`] for the notes of Translation Notes: the references that cannot become a link are counted.
    fn note_env<'b>(&'b self, tw_words: &'b BTreeMap<String, String>) -> LinkEnv<'b>
    where
        'a: 'b,
    {
        let mut env = self.env(tw_words);
        env.count_dead = true;
        env
    }

    fn read(&self, path: &str) -> Res<String> {
        match self.tree.read(path) {
            Ok(Some(t)) => Ok(t.to_string()),
            Ok(None) => Err(PyError::new("FileNotFoundError", path)),
            Err(e) => Err(PyError::new("UnicodeDecodeError", e)),
        }
    }

    /// `tw_resource_dir(lang_code)`: as built, a glob that assumes a nested clone layout.
    fn tw_resource_dir(&self, lang: &str) -> Option<String> {
        if self.settings.compat.nested_clone_layout {
            self.tree.glob(&format!("{lang}_tw*/{lang}_tw*")).into_iter().next()
        } else {
            self.dirs.iter().find(|(r, _)| r.lang_code == lang && r.resource_type == "tw").map(|(_, d)| d.clone())
        }
    }

    /// `translation_words_dict`.
    fn translation_words_dict(&self, dir: Option<&str>) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        if let Some(dir) = dir {
            for path in self.translation_word_filepaths(dir) {
                out.insert(path_stem(&path).to_string(), path);
            }
        }
        out
    }

    fn translation_word_filepaths(&self, dir: &str) -> Vec<String> {
        let mut v = self.tree.glob(&format!("{dir}/bible/kt/*.md"));
        v.extend(self.tree.glob(&format!("{dir}/bible/names/*.md")));
        v.extend(self.tree.glob(&format!("{dir}/bible/other/*.md")));
        v
    }

    fn glob_chapter_dirs(&self, dir: &str, book: &str) -> Vec<String> {
        let upper = book.to_uppercase();
        let mut found = self.tree.glob(&format!("{dir}/**/*{book}/*[0-9]*"));
        if found.is_empty() {
            found = self.tree.glob(&format!("{dir}/**/*{upper}/*[0-9]*"));
        }
        if found.is_empty() {
            found = self.tree.glob(&format!("{dir}/*{book}/*[0-9]*"));
        }
        if found.is_empty() {
            found = self.tree.glob(&format!("{dir}/*{upper}/*[0-9]*"));
        }
        found.sort();
        found
    }

    fn first_text(&self, md_glob: &str, txt_glob: &str) -> Res<Option<String>> {
        let mut paths = self.tree.glob(md_glob);
        if paths.is_empty() {
            paths = self.tree.glob(txt_glob);
        }
        match paths.first() {
            Some(p) => Ok(Some(self.read(p)?)),
            None => Ok(None),
        }
    }

    /// Look at the references in the visible text of `html` (a verse, an intro, an article) and note the ones written with an
    /// English book name where the language has its own (`bookrefs`). Reads only: the html is not changed, and neither are
    /// English (`en`, `en-*`), a language with no names, Condensed Notes (English only) or anything inside a tag.
    fn note_refs(&self, html: &str, lang: &str, resource: &str, book: Option<&str>) {
        if resource == "tn-condensed" || lang == "en" || lang.starts_with("en-") {
            return;
        }
        let Some(names) = self.own_names.get(lang) else { return };
        let found = crate::bookrefs::find_english_refs(html);
        let hits = crate::bookrefs::in_english_where_language_has_a_name(&found, names);
        if hits.is_empty() {
            return;
        }
        let mut all = self.english_refs.borrow_mut();
        let book = book.map(str::to_lowercase);
        let at = match all.iter().position(|e| e.lang == lang && e.resource_type == resource && e.book == book) {
            Some(i) => i,
            None => {
                all.push(EnglishRefs { lang: lang.to_string(), resource_type: resource.to_string(), book, count: 0, samples: Vec::new() });
                all.len() - 1
            }
        };
        let entry = &mut all[at];
        for h in hits {
            entry.count += 1;
            if entry.samples.len() < MAX_SAMPLES {
                let sample: String = h.reference.chars().take(SAMPLE_CHARS).collect();
                if !entry.samples.contains(&sample) {
                    entry.samples.push(sample);
                }
            }
        }
    }

    /// markdown to HTML, for a resource that is not Translation Notes (questions, words, commentary): the links to a note of Translation Notes (`#en-065-ch-001-v-005`) are
    /// marked with the shared class when links are on (the interleaver keeps one whose note is in the document and makes the others their text), and are their text when
    /// they are off; every other link is as built.
    fn html(&self, md: &str) -> String {
        let on = self.settings.xref_links;
        map_anchors(&markdown::to_html(md), |href, inner| {
            if href.starts_with('#') && doc_model::xref::is_note_id(&href[1..]) {
                return Some(if on { format!("<a class=\"{}\" href=\"{href}\">{inner}</a>", doc_model::model::XREF_CLASS) } else { inner.to_string() });
            }
            None
        })
    }

    /// markdown to HTML for a note, a note introduction or a book introduction of Translation Notes: the links in it are made what they can be.
    /// With `xref_links` on, an internal link (`#id`: a reference to another note, a Translation Words entry) is marked with the shared class
    /// (one CSS selector, or dropping this call, switches every link's look or existence; the interleaver keeps it when the id is in the document and makes it its text
    /// when it is not), and a link to a file of the repository (`../../luk/01/05.md`: a note of a book that is not in the document) is its text and is counted as dead.
    /// With it off every one of them is its text. External links (`https://...`) are as the note wrote them.
    fn note_html(&self, md: &str, lang: &str) -> String {
        let on = self.settings.xref_links;
        let mut dead = self.dead.borrow_mut();
        map_anchors(&markdown::to_html(md), |href, inner| {
            if href.starts_with('#') && href.len() > 1 {
                return Some(if on { format!("<a class=\"{}\" href=\"{href}\">{inner}</a>", doc_model::model::XREF_CLASS) } else { inner.to_string() });
            }
            if href.ends_with(".md") && !href.contains("://") {
                if on {
                    dead.add(Some(lang), "tn", doc_model::xref::sample(&plain_text(inner), href));
                }
                return Some(inner.to_string());
            }
            None
        })
    }

    /// The intro pipeline shared by chapter and book intros (TN, TNC): sections, TW links,
    /// TA/TN links, markdown.
    fn intro_markdown(&self, raw: &str, lang: &str, tw_words: &BTreeMap<String, String>) -> Res<String> {
        let env = self.note_env(tw_words);
        let s = links::remove_sections(raw);
        let s = transform_tw_links(&s, lang, &env)?;
        transform_ta_and_tn_links(&s, lang, &env)
    }
}

/// The links of a piece of HTML, one by one: `<a href="H">inner</a>` as the markdown engine writes them (the `href` first, a `title` after it when the markdown had
/// one). `f(href, inner)` gives the HTML to put in place of the link, or `None` to leave it.
fn map_anchors(html: &str, mut f: impl FnMut(&str, &str) -> Option<String>) -> String {
    const OPEN: &str = "<a href=\"";
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find(OPEN) {
        out.push_str(&rest[..i]);
        let after = &rest[i + OPEN.len()..];
        let (Some(q), Some(close)) = (after.find('"'), after.find("</a>")) else {
            out.push_str(&rest[i..i + OPEN.len()]);
            rest = after;
            continue;
        };
        let Some(gt) = after[q..].find('>').map(|g| g + q) else {
            out.push_str(&rest[i..i + OPEN.len()]);
            rest = after;
            continue;
        };
        if gt > close || q > gt {
            out.push_str(&rest[i..i + OPEN.len()]);
            rest = after;
            continue;
        }
        let (href, inner) = (&after[..q], &after[gt + 1..close]);
        match f(href, inner) {
            Some(r) => out.push_str(&r),
            None => out.push_str(&rest[i..i + OPEN.len() + close + 4]),
        }
        rest = &after[close + 4..];
    }
    out.push_str(rest);
    out
}

/// The text of a piece of HTML: its tags taken out (a link's inner HTML is a word or two with perhaps an `em`).
fn plain_text(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"")
}

/// Insert keeping Python dict semantics: an existing key keeps its position.
fn dict_set<T>(chapters: &mut Vec<(u32, T)>, key: u32, value: T) {
    if let Some(slot) = chapters.iter_mut().find(|(k, _)| *k == key) {
        slot.1 = value;
    } else {
        chapters.push((key, value));
    }
}

fn verse_set(verses: &mut Vec<Verse>, label: String, html: String) {
    if let Some(slot) = verses.iter_mut().find(|v| v.label.raw == label) {
        slot.html = html;
    } else {
        verses.push(Verse::from((label, html)));
    }
}

fn to_u32(n: i64) -> u32 {
    u32::try_from(n.max(0)).unwrap_or(u32::MAX)
}

// ------------------------------------------------------------------------------ TN / TNC

fn tn_verses_html(cx: &Ctx<'_>, chapter_dir: &str, resource: &str, lang: &str, book: &str, target: bool, tw: &BTreeMap<String, String>) -> Res<Vec<Verse>> {
    let mut paths = cx.tree.glob(&format!("{chapter_dir}/*[0-9]*.md"));
    if paths.is_empty() {
        paths = cx.tree.glob(&format!("{chapter_dir}/*[0-9]*.txt"));
    }
    let env = cx.note_env(tw);
    let mut verses: Vec<Verse> = Vec::new();
    for path in paths {
        let verse_ref = path_stem(&path).to_string();
        let md = cx.read(&path)?;
        let md = transform_ta_and_tn_links(&md, lang, &env)?;
        let html = cx.note_html(&md, lang);
        cx.note_refs(&html, lang, resource, Some(book));
        let html = sub_heading(&html, "h1", "h5", cx.settings.compat);
        let chapter_num = py_int(path_stem(chapter_dir))?;
        let verse_num = py_int(&verse_ref)?;
        let id = if target && cx.settings.xref_links {
            format!(" id=\"{}\"", links::note_anchor_id(lang, book, path_stem(chapter_dir), &verse_ref)?)
        } else {
            String::new()
        };
        let formatted = format!("<h4{}>{} {}:{}</h4>\n{}", id, heading_name(cx, lang, book)?, chapter_num, verse_num, html);
        verse_set(&mut verses, verse_ref, formatted);
    }
    Ok(verses)
}

fn tn_chapters(cx: &Ctx<'_>, dir: &str, resource: &str, lang: &str, book: &str, target: bool) -> Res<Chapters<NoteChapter>> {
    let mut chapters: Vec<(u32, NoteChapter)> = Vec::new();
    let tw_dir = cx.tw_resource_dir(lang);
    let tw = cx.translation_words_dict(tw_dir.as_deref());
    for chapter_dir in cx.glob_chapter_dirs(dir, book) {
        let chapter_num = to_u32(py_int(path_name(&chapter_dir))?);
        let intro = cx.first_text(&format!("{chapter_dir}/*intro.md"), &format!("{chapter_dir}/*intro.txt"))?;
        let mut intro_html = String::new();
        if let Some(raw) = intro.filter(|s| !s.is_empty()) {
            let md = cx.intro_markdown(&raw, lang, &tw)?;
            intro_html = links::remove_pagination_symbols(&cx.note_html(&md, lang));
            cx.note_refs(&intro_html, lang, resource, Some(book));
        }
        let verses = tn_verses_html(cx, &chapter_dir, resource, lang, book, target, &tw)?;
        dict_set(&mut chapters, chapter_num, NoteChapter { intro_html, verses });
    }
    Ok(Chapters(chapters))
}

fn book_intro(cx: &Ctx<'_>, dir: &str, resource: &str, lang: &str, book: &str) -> Res<String> {
    if !cx.settings.show_tn_book_intro {
        return Ok(String::new());
    }
    let raw = cx.first_text(&format!("{dir}/*{book}/front/intro.md"), &format!("{dir}/*{book}/front/intro.txt"))?;
    match raw.filter(|s| !s.is_empty()) {
        Some(raw) => {
            let tw_dir = cx.tw_resource_dir(lang);
            let tw = cx.translation_words_dict(tw_dir.as_deref());
            let md = cx.intro_markdown(&raw, lang, &tw)?;
            let html = cx.note_html(&md, lang);
            cx.note_refs(&html, lang, resource, Some(book));
            Ok(html)
        }
        None => Ok(String::new()),
    }
}

fn note_book(dto: &Dto, chapters: Chapters<NoteChapter>, book_intro: String) -> Res<NoteBook> {
    Ok(NoteBook {
        lang_code: dto.lang_code.clone(),
        lang_name: dto.lang_name.clone(),
        book_code: BookCode::parse(&dto.book_code).ok_or_else(|| PyError::new("KeyError", format!("'{}'", dto.book_code)))?,
        resource_type_name: dto.resource_type_name.clone(),
        resource_type: dto.resource_type.clone(),
        lang_direction: dto.lang_direction,
        book_intro,
        chapters,
    })
}

// ------------------------------------------------------------------------------ TQ

fn tq_book(cx: &Ctx<'_>, dto: &Dto) -> Res<NoteBook> {
    let (lang, book) = (&dto.lang_code, &dto.book_code);
    let mut chapters: Vec<(u32, NoteChapter)> = Vec::new();
    let tw_dir = cx.tw_resource_dir(lang);
    let tw = cx.translation_words_dict(tw_dir.as_deref());
    let env = cx.env(&tw);
    for chapter_dir in cx.glob_chapter_dirs(&dto.dir, book) {
        let chapter_num = to_u32(py_int(path_name(&chapter_dir))?);
        let mut verses: Vec<Verse> = Vec::new();
        for path in cx.tree.glob(&format!("{chapter_dir}/*[0-9]*.md")) {
            let verse_ref = clean_numeric_string(path_stem(&path));
            let md = cx.read(&path)?;
            let md = transform_ta_and_tn_links(&md, lang, &env)?;
            let html = cx.html(&md);
            cx.note_refs(&html, lang, &dto.resource_type, Some(book));
            let html = sub_heading(&html, "h1", "h5", cx.settings.compat);
            let formatted = format!("<h4>{} {}:{}</h4>\n{}", heading_name(cx, lang, book)?, chapter_num, py_int(&verse_ref)?, html);
            verse_set(&mut verses, verse_ref, formatted);
            // as built: the chapter entry is (re)assigned inside the verse loop, so a
            // chapter directory without verse files produces no chapter at all
            dict_set(&mut chapters, chapter_num, NoteChapter { intro_html: String::new(), verses: verses.clone() });
        }
    }
    note_book(dto, Chapters(chapters), String::new())
}

// ------------------------------------------------------------------------------ TW

fn tw_book(cx: &Ctx<'_>, dto: &Dto) -> Res<TwBook> {
    let lang = &dto.lang_code;
    let tw = cx.translation_words_dict(Some(&dto.dir));
    let env = cx.env(&tw);
    let mut pairs: Vec<TwEntry> = Vec::new();
    let scan_refs = cx.tw_scanned.borrow_mut().insert(dto.dir.clone());
    for path in cx.translation_word_filepaths(&dto.dir) {
        let mut content = cx.read(&path)?;
        if let Some(rest) = content.strip_prefix("# \"") {
            content = format!("# {rest}");
        }
        let word = links::localized_translation_word(&content);
        if word.is_empty() {
            continue;
        }
        let md = links::remove_sections(&content);
        let md = transform_ta_and_tn_links(&md, lang, &env)?;
        let md = transform_tw_links(&md, lang, &env)?;
        let html = cx.html(&md);
        if scan_refs {
            cx.note_refs(&html, lang, "tw", None);
        }
        let html = sub_heading(&html, "h2", "h4", cx.settings.compat);
        let html = sub_heading(&html, "h1", "h3", cx.settings.compat);
        pairs.push(TwEntry { localized_word: word, path, content: html });
    }
    pairs.sort_by(|a, b| a.localized_word.cmp(&b.localized_word));
    Ok(TwBook {
        lang_code: dto.lang_code.clone(),
        lang_name: dto.lang_name.clone(),
        resource_type_name: dto.resource_type_name.clone(),
        resource_type: dto.resource_type.clone(),
        lang_direction: dto.lang_direction,
        name_content_pairs: pairs,
    })
}

// ------------------------------------------------------------------------------ BC

/// `re.sub(r"<h1>(.*?)<\/h1>", r"<h1>\1 Commentary</h1>", html)`
fn modify_commentary_label(html: &str, chapter_num: u32) -> String {
    if chapter_num != 1 {
        return html.to_string();
    }
    let mut out = String::new();
    let mut rest = html;
    while let Some(start) = rest.find("<h1>") {
        let after = &rest[start + 4..];
        // `.` does not match a newline
        let line_end = after.find('\n').unwrap_or(after.len());
        match after[..line_end].find("</h1>") {
            Some(end) => {
                out.push_str(&rest[..start]);
                out.push_str("<h1>");
                out.push_str(&after[..end]);
                out.push_str(" Commentary</h1>");
                rest = &after[end + 5..];
            }
            None => {
                out.push_str(&rest[..start + 4]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

pub const BC_ARTICLE_URL: &str = "https://content.bibletranslationtools.org/WycliffeAssociates/en_bc/src/branch/master/";

/// `re.sub(r'<a\s+href="\/(.*?)">', ..., html)`
fn replace_relative_with_absolute_links(html: &str) -> String {
    let re = crate::pyre::PyRegex::new(r#"<a\s+href="\/(.*?)">"#, false);
    let re = match re {
        Ok(r) => r,
        Err(_) => return html.to_string(),
    };
    let mut out = String::new();
    let mut last = 0;
    for m in re.finditer(html).unwrap_or_default() {
        out.push_str(&html[last..m.start]);
        out.push_str(&format!("<a href=\"{}{}\" target=\"_blank\">", BC_ARTICLE_URL, m.group(1).unwrap_or("")));
        last = m.end;
    }
    out.push_str(&html[last..]);
    out
}

fn remove_links(html: &str) -> String {
    html.replace("<a ", "<span ").replace("</a>", "</span>")
}

fn bc_book(cx: &Ctx<'_>, dto: &Dto) -> Res<BcBook> {
    let (lang, book, dir) = (&dto.lang_code, &dto.book_code, &dto.dir);
    let no_tw = BTreeMap::new();
    let env = cx.env(&no_tw);
    // intro
    let intro_raw = match cx.tree.glob(&format!("{dir}/*{book}/intro.md")).first() {
        Some(p) => cx.read(p)?,
        None => String::new(),
    };
    let md = transform_ta_and_tn_links(&links::remove_sections(&intro_raw), lang, &env)?;
    let html = cx.html(&md);
    let html = doc_model::text::demote_headings_by_one(&html);
    let html = links::remove_pagination_symbols(&html);
    let book_intro = remove_links(&html);
    // chapters
    let mut chapters: Vec<(u32, BcChapter)> = Vec::new();
    for path in cx.tree.glob(&format!("{dir}/*{book}/*[0-9]*.md")) {
        let chapter_num = to_u32(py_int(path_stem(&path))?);
        let raw = cx.read(&path)?;
        let md = transform_ta_and_tn_links(&links::remove_sections(&raw), lang, &env)?;
        let html = cx.html(&md);
        let html = modify_commentary_label(&html, chapter_num);
        let html = links::remove_pagination_symbols(&html);
        let html = replace_relative_with_absolute_links(&html);
        let html = doc_model::text::demote_headings_by_one(&html);
        dict_set(&mut chapters, chapter_num, BcChapter { commentary: remove_links(&html) });
    }
    Ok(BcBook {
        lang_code: dto.lang_code.clone(),
        lang_name: dto.lang_name.clone(),
        book_code: BookCode::parse(book).ok_or_else(|| PyError::new("KeyError", format!("'{book}'")))?,
        resource_type_name: dto.resource_type_name.clone(),
        resource_type: dto.resource_type.clone(),
        lang_direction: dto.lang_direction,
        book_intro,
        chapters: Chapters(chapters),
    })
}

// ------------------------------------------------------------------------------ dispatcher

/// `parsing.books` for the non-USFM resource types, in request order.
pub fn read_books(dtos: &[Dto], requests: &[Req], tree: &Tree, settings: &ReaderSettings) -> Res<ReadBooks> {
    let dirs: Vec<(Req, String)> = dtos
        .iter()
        .map(|d| (Req { lang_code: d.lang_code.clone(), resource_type: d.resource_type.clone(), book_code: d.book_code.clone() }, d.dir.clone()))
        .collect();
    let mut own_names: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for ((lang, book), name) in &settings.own_names {
        own_names.entry(lang.clone()).or_default().insert(book.clone(), name.clone());
    }
    let cx = Ctx { tree, settings, requests, dirs: &dirs, dead: Default::default(), own_names, english_refs: Default::default(), tw_scanned: Default::default() };
    let mut out = ReadBooks::default();
    for dto in dtos {
        match dto.resource_type.as_str() {
            "tn" | "tn-condensed" => {
                // the link logic targets the FIRST matching tn request: only its notes carry ids
                let target = requests
                    .iter()
                    .find(|r| r.lang_code == dto.lang_code && r.resource_type.contains("tn") && r.book_code == dto.book_code)
                    .is_some_and(|r| r.resource_type == dto.resource_type);
                let chapters = tn_chapters(&cx, &dto.dir, &dto.resource_type, &dto.lang_code, &dto.book_code, target)?;
                let intro = book_intro(&cx, &dto.dir, &dto.resource_type, &dto.lang_code, &dto.book_code)?;
                let nb = note_book(dto, chapters, intro)?;
                if dto.resource_type == "tn" {
                    out.tn.push(nb)
                } else {
                    out.tnc.push(nb)
                }
            }
            "tq" => out.tq.push(tq_book(&cx, dto)?),
            "tw" => out.tw.push(tw_book(&cx, dto)?),
            "bc" => out.bc.push(bc_book(&cx, dto)?),
            _ => {}
        }
    }
    out.xref_dead = cx.dead.take().findings();
    out.english_refs = cx.english_refs.take();
    Ok(out)
}
