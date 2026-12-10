//! C13 Translation Words: the per-chapter word list (link out or in-document anchors) and
//! the appended definitions section (include mode).
//!
//! Matching reproduces DOC's `re.search(r"\b" + re.escape(word) + r"\b", html, IGNORECASE)`
//! over the chapter's *HTML* (tags included), with Python's notion of a word character.

use std::collections::BTreeMap;

use doc_model::model::{BookCode, Part, TwBook, UsfmBook};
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

/// The id of an entry's heading and the target of the links to it, `{lang}-{stem}` (the stem is the entry's name from [`entry_slugs`]: the file stem unless two folders have one), for the Proposed look. An id is one token of an HTML attribute and a Word bookmark is made of
/// it: a file stem with a space or a bracket in it (`groan (3).md` is an article of es-419's Translation Words) must not put those in it, so every character that is not a letter, a digit,
/// `-`, `_` or `.` is a hyphen. A stem made of those characters (all of English's and Cebuano's) is what it was. The Python-parity compat writes the stem as it is (what the Python
/// writes), which is why this is not used there.
pub fn entry_id(lang: &str, stem: &str) -> String {
    let safe: String = stem.chars().map(|c| if c.is_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '-' }).collect();
    format!("{lang}-{safe}")
}

/// The folder an entry's file is in (`bible/kt/forsaken.md` is in `kt`).
fn path_folder(path: &str) -> &str {
    let mut parts = path.rsplit('/');
    parts.next();
    parts.next().unwrap_or("")
}

/// The place of a folder in the order the reader takes them (`translation_word_filepaths`: `kt`, then `names`, then `other`); any other folder after those, by its name.
fn folder_rank(folder: &str) -> (u8, &str) {
    match folder {
        "kt" => (0, ""),
        "names" => (1, ""),
        "other" => (2, ""),
        f => (3, f),
    }
}

/// What an entry is named by in the ids of the document (see [`entry_slugs`]), by the file's path.
pub type EntrySlugs = BTreeMap<String, String>;

/// The name each entry of a language's Translation Words has in the ids of the document, by the path of its file: the file stem (`forsaken`), and for the entry that has to give
/// way when two folders have a file of the same stem (`kt/forsaken.md` and `other/forsaken.md` in Hindi and Russian) the folder and the stem (`other-forsaken`). The ids of
/// the entry, of the links to it and of the "Used in" links are made of this name ([`entry_id`], [`use_id`]), so they are one id for one entry.
///
/// Which entry keeps the stem is not a matter of chance and not of the order of the titles: it is the file in the first folder in the order the reader takes the folders (`kt`,
/// `names`, `other`, then any other folder by name). So the word of `kt/` keeps `{lang}-forsaken` and the id of every entry that has no other file of its stem is what it always
/// was. The same holds when the stems differ only by the characters [`entry_id`] writes as hyphens (`groan (3)` and `groan--3-`): the ids would be one. A name already taken by
/// another entry gets a number after it (`other-forsaken-2`). Must be given the whole book (not the entries a mode keeps): the id of an entry must not depend on which of the others are printed.
pub fn entry_slugs(tw: &TwBook) -> EntrySlugs {
    let mut order: Vec<&doc_model::model::TwEntry> = tw.name_content_pairs.iter().collect();
    order.sort_by(|a, b| (folder_rank(path_folder(&a.path)), a.path.as_str()).cmp(&(folder_rank(path_folder(&b.path)), b.path.as_str())));
    let mut taken: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut slugs = EntrySlugs::new();
    let mut gave_way: Vec<&doc_model::model::TwEntry> = Vec::new();
    for entry in order {
        if slugs.contains_key(&entry.path) {
            continue;
        }
        if taken.insert(entry_id(&tw.lang_code, path_stem(&entry.path))) {
            slugs.insert(entry.path.clone(), path_stem(&entry.path).to_string());
        } else {
            gave_way.push(entry);
        }
    }
    // the second pass: a folder-qualified name is made only after every entry that keeps its stem has it, so it can never take the id of one of them
    for entry in gave_way {
        let base = format!("{}-{}", path_folder(&entry.path), path_stem(&entry.path));
        let mut slug = base.clone();
        let mut n = 2;
        while !taken.insert(entry_id(&tw.lang_code, &slug)) {
            slug = format!("{base}-{n}");
            n += 1;
        }
        slugs.insert(entry.path.clone(), slug);
    }
    slugs
}

/// The name of one entry in the ids ([`entry_slugs`]); the file stem for an entry the map does not have.
fn slug_of<'a>(slugs: &'a EntrySlugs, entry: &'a doc_model::model::TwEntry) -> &'a str {
    slugs.get(&entry.path).map(String::as_str).unwrap_or_else(|| path_stem(&entry.path))
}

/// A text as the markdown renderer writes it into HTML (`&`, `<`, `>` and `"` are escapes; the apostrophe is not): an entry's heading is found in the article's HTML by it.
fn html_text(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The start of an entry's heading in the article's HTML (`sub_heading` makes the title's `<h1>` an `<h3>`): the id is put on it, so it is where the entry's id is.
fn heading_start(entry: &doc_model::model::TwEntry) -> String {
    format!("<h3>{}", html_text(&entry.localized_word))
}

/// Whether the entry's heading can carry its id (the article starts with its title as the word says it): an entry that cannot has no id in the document, so a link to it would go
/// nowhere.
fn has_heading(entry: &doc_model::model::TwEntry) -> bool {
    entry.content.contains(&heading_start(entry))
}

/// `(localized word, file stem)` for every TW entry found in `content`, de-duplicated
/// by word, in the TW book's own order (DOC sorts it by display word).
pub fn words_in(tw: &TwBook, content: &str, rule: &dyn WordRule) -> Vec<(String, String)> {
    entries_in(tw, content, rule).into_iter().map(|e| (e.localized_word.clone(), path_stem(&e.path).to_string())).collect()
}

/// The entries [`words_in`] finds, in the same order.
fn entries_in<'a>(tw: &'a TwBook, content: &str, rule: &dyn WordRule) -> Vec<&'a doc_model::model::TwEntry> {
    let hay: Vec<char> = content.chars().collect();
    let prepared = prepare(rule, &hay);
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for entry in &tw.name_content_pairs {
        let needle: Vec<char> = entry.localized_word.chars().collect();
        if prepared.contains(rule, &needle) && !seen.contains(&entry.localized_word.as_str()) {
            seen.push(&entry.localized_word);
            out.push(entry);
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

/// The most links a definition's "Used in" paragraph carries; the uses after them are counted in the "and N more" that ends the paragraph. A word such as God is used in
/// most chapters of the Bible: a list of all of them would be longer than the definition.
pub const MAX_USE_LINKS: usize = 24;

/// Where a word list is in the document: the scope the id of each of its word links is made of (`use-{lang}-{book}-{chapter}-{stem}`, in the verse layouts
/// `use-{lang}-{book}-{chapter}-v-{verse}-{stem}`).
#[derive(Clone, Copy, Debug)]
pub struct UseScope<'a> {
    pub lang: &'a str,
    /// The resource type of the Bible the list follows, given only when the document has two Bibles of the language (the second repeats the book, chapter and verse of the
    /// first: without the type the two would have the same ids).
    pub resource_type: Option<&'a str>,
    pub book: BookCode,
    /// The book's name as the Bible of the document writes it (what the "Used in" paragraph prints).
    pub book_name: &'a str,
    pub chapter: u32,
    /// The verse label as the Bible writes it (`3`, `3-4`), in the verse layouts.
    pub verse: Option<&'a str>,
}

/// One place a word is used in the document: the id of the word link in the list (the target of the "Used in" link) and where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UseRef {
    pub book: BookCode,
    pub book_name: String,
    pub chapter: u32,
    pub verse: Option<String>,
    pub id: String,
}

/// The uses of the words of a document, by language and then by the word's file stem, in the order of the document.
pub type Uses = BTreeMap<String, BTreeMap<String, Vec<UseRef>>>;

/// A part of an id: lower case, every character that is not a letter or a digit (and not a hyphen) a hyphen. The ids are made of codes and file stems, so this only
/// matters for a verse label with a letter or a bridge (`3-4`, `3a`).
fn id_part(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).map(|c| if c.is_alphanumeric() || c == '-' { c } else { '-' }).collect()
}

/// The id of the link to the word `stem` in the list at `scope`: lower case, unique across languages, resource types, books, chapters and verses.
pub fn use_id(scope: &UseScope<'_>, stem: &str) -> String {
    let mut id = format!("use-{}", id_part(scope.lang));
    if let Some(t) = scope.resource_type {
        id += &format!("-{}", id_part(t));
    }
    id += &format!("-{}-{}", scope.book.as_str().to_lowercase(), scope.chapter);
    if let Some(v) = scope.verse {
        id += &format!("-v-{}", id_part(v));
    }
    format!("{id}-{}", id_part(stem))
}

/// `translation_words_content`: heading part and list part, or nothing.
pub fn content_parts(tw: &TwBook, content: &str, mode: TwMode, rule: &dyn WordRule) -> Vec<Part> {
    content_parts_with_uses(tw, content, mode, rule, None).0
}

/// [`content_parts`], and in an include mode with a `scope` each word link's `<span>` carries its own id ([`use_id`]) and the uses are returned as `(stem, use)` for the
/// "Used in" paragraphs of the definitions. Link mode, and no `scope`, are what [`content_parts`] always wrote.
pub fn content_parts_with_uses(tw: &TwBook, content: &str, mode: TwMode, rule: &dyn WordRule, scope: Option<&UseScope<'_>>) -> (Vec<Part>, Vec<(String, UseRef)>) {
    let found = entries_in(tw, content, rule);
    if found.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let slugs = entry_slugs(tw);
    let rtl = tw.lang_direction.is_rtl();
    let mut uses = Vec::new();
    let spans: Vec<String> = found
        .iter()
        .map(|entry| {
            let (word, stem) = (entry.localized_word.as_str(), slug_of(&slugs, entry));
            match mode {
                TwMode::Link => format!("<span><a href='{}'>{}</a></span>", biel_tw_url(&tw.lang_code), word),
                TwMode::Include | TwMode::IncludeUsed => match scope {
                    // the Proposed look: the link goes to the entry's id, and only an entry that can carry it is linked (a word without an entry in the document is plain text)
                    Some(scope) if has_heading(entry) => {
                        let id = use_id(scope, stem);
                        uses.push((stem.to_string(), UseRef { book: scope.book, book_name: scope.book_name.to_string(), chapter: scope.chapter, verse: scope.verse.map(str::to_string), id: id.clone() }));
                        format!("<span id='{id}'><a href='#{}'>{}</a></span>", entry_id(&tw.lang_code, stem), word)
                    }
                    Some(_) => format!("<span>{word}</span>"),
                    None => format!("<span><a href='#{}-{}'>{}</a></span>", tw.lang_code, path_stem(&entry.path), word),
                },
            }
        })
        .collect();
    let parts = vec![
        Part::resource_heading(h1(&tw.resource_type_name), &tw.resource_type, &tw.resource_type_name, rtl),
        Part::new(format!("<div>{}</div>", spans.join(", ")), rtl),
    ];
    (parts, uses)
}

/// The words of a definition's "Used in" paragraph and how it is written.
pub struct UsedIn<'a> {
    /// The uses of each word of the language, by the word's file stem.
    pub uses: &'a BTreeMap<String, Vec<UseRef>>,
    /// The heading (`doc_tw_used_in`) and the words after the last link when the list is cut (`doc_tw_used_in_more`, given the number left out).
    pub heading: String,
    pub more: &'a dyn Fn(usize) -> String,
    /// Between the chapters of a book (the language's list separator).
    pub separator: String,
    /// The part is right to left: the numbers and the book names are fenced like the verse references are.
    pub rtl: bool,
}

/// The place of a use in a book: a chapter number, or `chapter:verse` in the verse layouts.
fn place(u: &UseRef) -> String {
    match &u.verse {
        Some(v) => format!("{}:{v}", u.chapter),
        None => u.chapter.to_string(),
    }
}

/// The verse label's number for ordering: the digits it starts with.
fn verse_order(v: &Option<String>) -> (u32, &str) {
    match v {
        Some(v) => (v.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0), v.as_str()),
        None => (0, ""),
    }
}

/// The "Used in" heading and paragraph of one word (`<h4>` and `<p>`), or an empty string when the word has no use in the document. Books are in the order the document
/// has them, chapters (verses) ascending, each a link to the word's link in that chapter's list; at most [`MAX_USE_LINKS`] links, then the words "and N more".
pub fn used_in_html(stem: &str, used: &UsedIn<'_>) -> String {
    let Some(uses) = used.uses.get(stem).filter(|u| !u.is_empty()) else { return String::new() };
    let mut books: Vec<(BookCode, &str, Vec<&UseRef>)> = Vec::new();
    for u in uses {
        match books.iter_mut().find(|(b, _, _)| *b == u.book) {
            Some((_, _, list)) => {
                if !list.iter().any(|x| x.chapter == u.chapter && x.verse == u.verse) {
                    list.push(u);
                }
            }
            None => books.push((u.book, u.book_name.as_str(), vec![u])),
        }
    }
    let total: usize = books.iter().map(|(_, _, l)| l.len()).sum();
    let mut left = MAX_USE_LINKS;
    let mut groups: Vec<String> = Vec::new();
    for (_, name, list) in &mut books {
        if left == 0 {
            break;
        }
        list.sort_by_key(|u| (u.chapter, verse_order(&u.verse)));
        let links: Vec<String> = list
            .iter()
            .take(left)
            .map(|u| {
                let text = place(u);
                format!("<a href=\"#{}\">{}</a>", u.id, if used.rtl { doc_look::html::fence_verse_number(&text) } else { text })
            })
            .collect();
        left -= links.len();
        let name = escape_text(name);
        let name = if used.rtl { doc_look::html::fence_ltr_parenthesized(&name) } else { name };
        groups.push(format!("{name} {}", links.join(&used.separator)));
    }
    let mut text = groups.join("; ");
    if total > MAX_USE_LINKS {
        text = format!("{text}{}{}", used.separator, (used.more)(total - MAX_USE_LINKS));
    }
    format!("<h4>{}</h4><p>{text}</p>", escape_text(&used.heading))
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
///
/// `slugs` is [`entry_slugs`] of the language's whole book (the entries a mode keeps are fewer, and an id must not depend on which of the others are printed); the compat does not use it.
pub fn definitions_section(tw: &TwBook, requests: &[ResourceRequest], _usfm: &[UsfmBook], look: bool, used_in: Option<&UsedIn<'_>>, slugs: &EntrySlugs) -> String {
    let mut out = String::new();
    if !look {
        if let Some(title) = definitions_title(tw, requests) {
            out.push_str(&format!("<h2>{title}</h2>"));
        }
    }
    for entry in &tw.name_content_pairs {
        // the Proposed look finds the heading as the HTML writes the title and makes the id of it ([`entry_id`]); the compat finds it as the Python does and uses the stem as it is
        let (from, to) = if look {
            (heading_start(entry), format!("<h3 id=\"{}\">{}", entry_id(&tw.lang_code, slug_of(slugs, entry)), html_text(&entry.localized_word)))
        } else {
            (format!("<h3>{}", entry.localized_word), format!("<h3 id=\"{}-{}\">{}", tw.lang_code, path_stem(&entry.path), entry.localized_word))
        };
        // the Proposed look puts the id on the first heading that begins with the title only (an article may have a later `#` or `###` line that begins with it: that stays a heading
        // with no id, so an id is written once); the compat writes it on every one, as the Python's `str.replace` does
        let content = if look { entry.content.replacen(&from, &to, 1) } else { entry.content.replace(&from, &to) };
        // the links to another entry are drawn plain (the paragraph of uses is put in after this, its links are the ones a reader looks for and keep the links' look)
        let mut content = if look { content.replace("<a href=\"#", &format!("<a class=\"{DEFINITION_LINK_CLASS}\" href=\"#")) } else { content };
        // under the entry's title: where the word is used in the document (an entry with no use has none)
        if let Some(used) = used_in {
            let paragraph = used_in_html(slug_of(slugs, entry), used);
            if let (false, Some(at)) = (paragraph.is_empty(), content.find(&to).and_then(|i| content[i..].find("</h3>").map(|j| i + j + 5))) {
                content.insert_str(at, &paragraph);
            }
        }
        out.push_str(&content);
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
