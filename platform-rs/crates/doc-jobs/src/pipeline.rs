//! The document job: DOC's `generate_docx_document` as stages, each with its own deadline, each setting
//! the legacy progress string first. Stage failures are classified: what can heal (catalog or clone
//! outage, a hung or crashed docx worker, a full disk) is transient; what cannot (an unknown resource,
//! input the core rejects) is permanent.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use doc_app::App;
use doc_l10n::{key_suffix, Group, LabelSet, Labeler, SourceNoteWords};
use doc_lookup::booklist;
use doc_lookup::locator::{self, RepoRef};
use doc_lookup::pytext::remove_xml_incompatible_chars;
use doc_lookup::reader::{RepoReader, Workspace};
use doc_md::links::{ReaderCompat, Req};
use doc_md::readers::{self, Dto, ReaderSettings};
use doc_model::tree::{Tree, TreeData};
use doc_ports::{Acquirer, Catalog, Deadline, Freshness, RepoRequest};
use serde_json::{json, Value};
use tracing::{info, warn};

use crate::core_stage::{run_core_child, run_core_with_readers, CoreConfig, CoreInput, CoreItem, CoreMode, CoreResult};
use crate::email::{self, Delivery, EmailConfig, Mail};
use crate::html::{self, Templates};
use crate::limits::Limits;
use crate::metrics;
use crate::model::{JobError, Progress};
use crate::output::{place_atomic, write_atomic, Dirs};
use crate::pdf::PdfConfig;
use crate::runner::{Handler, JobCtx};
use crate::seam::DocxJob;
use crate::store::JobStore;
use crate::titles::{title_page_strings_with, TitleDto};

pub const KIND_DOCX: &str = "docx";
pub const KIND_HTML: &str = "html";
const DOCX_MIME: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
const PDF_MIME: &str = "application/pdf";

#[derive(Clone, Debug)]
pub struct StageDeadlines {
    pub locate: Duration,
    pub provision: Duration,
    pub parse: Duration,
    pub assemble: Duration,
}

impl StageDeadlines {
    /// Generous: a request should end with a document, so a slow stage is waited for, not abandoned.
    pub fn production() -> StageDeadlines {
        StageDeadlines { locate: Duration::from_secs(300), provision: Duration::from_secs(900), parse: Duration::from_secs(300), assemble: Duration::from_secs(300) }
    }
}

#[derive(Clone, Debug)]
pub struct PipelineConfig {
    pub dirs: Dirs,
    /// `ASSET_CACHING_PERIOD`: a document younger than this is served again, not rebuilt.
    pub fresh_for: Duration,
    pub stages: StageDeadlines,
    /// The core's output structure for docx: `proposed_look` (what the template-free docx generator reads) or
    /// `as_built` (DOC's own HTML shapes, used to compare with the oracle). HTML jobs always use `as_built`.
    pub structure: String,
    /// `docx` (default): a PDF is made in the docx's look from the core's proposed-look parts (the shell writes the HTML for the PDF engine
    /// from the docx's own style table); `doc`: the PDF is DOC's own HTML through the engine, as before. The HTML output never changes.
    pub pdf_look: String,
    /// Write the interleaver's parts next to the findings (`<key>.parts.json`); for comparison and debugging.
    pub dump_parts: bool,
    /// `DOC_XREF_LINKS` (default on): see [`Prepared::xref_links`].
    pub xref_links: bool,
    pub core: CoreConfig,
    pub templates: Templates,
    pub limits: Limits,
    pub email: Option<EmailConfig>,
    pub email_body_template: Option<PathBuf>,
    /// The PDF engine; `None` = `POST /documents` with `generate_pdf` answers a typed 501.
    pub pdf: Option<PdfConfig>,
    /// The clock the generated documents read (the "generated on" time and the copyright year); tests inject a fixed time.
    pub clock: crate::clock::Clock,
    /// What resolves the label language of each requested language: the shipped catalogs in every process; a test gives one with a fixture language.
    pub labeler: Labeler,
    /// The findings setting (`DOC_FINDINGS`, read once at start; on by default): with it on the findings about the source text are collected, `<key>.findings.json` is written,
    /// and each chapter in which a reader sees a problem in the source gets a short note (docs/RUNBOOK.md, "Findings"). With it off no findings file is written, no chapter has a
    /// note, and the documents are byte for byte what they were before the setting existed. It is part of the cache key ([`prepare_with_findings`]).
    pub findings: bool,
}

/// A validated request, as the job stores it: the client's JSON, plus what validation derived.
pub struct Prepared {
    pub key: String,
    pub raw: Value,
    pub valid: doc_request::request::ValidRequest,
    /// The links of the notes of Translation Notes (a reference to another note, a Translation Words link in a note) are working links where their target is in the
    /// document, plain text and a finding where it is not; off: plain text. A deployment setting (`DOC_XREF_LINKS`, [`PipelineConfig::xref_links`]), on unless it says
    /// otherwise: not part of the request, so not of its key.
    pub xref_links: bool,
}

/// Validate a client request and compute its cache key (the same function as DOC's, pinned by the golden
/// hashes in `tests/unit/test_document_generator.py`). The error is the list of violations for a 422.
pub fn prepare(raw: &Value) -> Result<Prepared, Vec<doc_request::request::Violation>> {
    prepare_with(&Labeler::shipped(), raw)
}

/// The label sets of a request's languages, by the tag as the request gives it (one per language, request order does not matter here).
pub fn label_sets(labeler: &Labeler, valid: &doc_request::request::ValidRequest) -> BTreeMap<String, LabelSet> {
    labeler.resolve_all(Group::Doc, valid.resources.iter().map(|r| r.lang_code.as_str()))
}

/// The cache-key suffix of a request's labels: `_l<8 hex>` for each distinct non-English label set of its languages, in request order; empty when every label is
/// English, so the key is DOC's own (`request_key`) for every request whose labels are English.
pub fn label_suffix(sets: &BTreeMap<String, LabelSet>, valid: &doc_request::request::ValidRequest) -> String {
    key_suffix(valid.resources.iter().filter_map(|r| sets.get(r.lang_code.as_str())))
}

/// [`prepare`] with the labeler that resolves the label languages (tests give one with a fixture language; every process uses the shipped one). The key is DOC's own plus the
/// labels' suffix, as it was before the findings setting existed (the golden key tests; the product's key is [`prepare_with_findings`]).
pub fn prepare_with(labeler: &Labeler, raw: &Value) -> Result<Prepared, Vec<doc_request::request::Violation>> {
    let valid = doc_request::request::validate(raw)?;
    let sets = label_sets(labeler, &valid);
    let key = format!("{}{}", doc_request::request::request_key(&valid), label_suffix(&sets, &valid));
    Ok(Prepared { key, raw: raw.clone(), valid, xref_links: true })
}

/// The language of the words the notes of a document are written in: the first requested language's label set (the one the title page, the footer and the notice for a
/// language with no verse text come from), English when it has none.
pub fn note_language(sets: &BTreeMap<String, LabelSet>, valid: &doc_request::request::ValidRequest) -> String {
    valid.resources.first().and_then(|r| sets.get(&r.lang_code)).map(|s| s.language.clone()).unwrap_or_else(|| "en".to_string())
}

/// The cache-key suffix of the findings setting. The key of a document whose label language is English stays DOC's own (`request_key`, pinned by the golden hashes) with the
/// setting on, which is the default, so what compares keys with DOC's (the e2e suites, the Python stack) keeps working; the setting is told apart from it in the other
/// direction and by the notes' words:
///
/// * **off**: `_nf`, so a document made without the notes never shares a key with one made with them (the cache outlives a restart that flips the setting);
/// * **on, the notes' words are English** (every English label set, and every language whose words are the English ones: no draft is read under the approval switch `required`):
///   nothing, DOC's own key;
/// * **on, the notes' words are another language's**: `_n<8 hex>`, the hash of the words ([`SourceNoteWords::version`]: language, sentences, draft or not), so a reworded
///   sentence or a draft later approved is another key.
pub fn findings_suffix(findings: bool, words: &SourceNoteWords) -> String {
    if !findings {
        "_nf".to_string()
    } else if words.language == "en" {
        String::new()
    } else {
        format!("_n{}", words.version())
    }
}

/// [`prepare_with`] with the findings setting: the key carries [`findings_suffix`] at its end.
pub fn prepare_with_findings(labeler: &Labeler, findings: bool, raw: &Value) -> Result<Prepared, Vec<doc_request::request::Violation>> {
    let valid = doc_request::request::validate(raw)?;
    let sets = label_sets(labeler, &valid);
    let words = labeler.source_note_words(&note_language(&sets, &valid));
    let key = format!("{}{}{}", doc_request::request::request_key(&valid), label_suffix(&sets, &valid), findings_suffix(findings, &words));
    Ok(Prepared { key, raw: raw.clone(), valid, xref_links: true })
}

pub struct DocPipeline<C: Catalog, A: Acquirer, S: JobStore> {
    pub app: Arc<App<C, A>>,
    pub cfg: PipelineConfig,
    pub store: Arc<S>,
}

/// The name of a resource type as the document shows it: in the label language of the section's language when the request has a set for it (English otherwise).
pub fn resource_name(labels: &BTreeMap<String, LabelSet>, lang: &str, code: &str) -> String {
    labels.get(lang).and_then(|l| l.resource_type_name(code)).or_else(|| doc_l10n::resource_type_name(code).map(str::to_string)).unwrap_or_else(|| code.to_string())
}

/// The notes of the chapters are DOC's own words; when they are a machine draft nobody has approved (only under the approval switch `draft`) and the label set of the document
/// is not already marked so (its own words are approved, the draft is only the notes), the document says so with the same finding as for any machine-drafted label.
/// `shown` is how many chapters got a note: with none, nothing in the document is a draft of the notes.
pub fn note_draft_findings(labels: &BTreeMap<String, LabelSet>, valid: &doc_request::request::ValidRequest, words: Option<&SourceNoteWords>, shown: usize) -> Vec<Value> {
    let Some(words) = words.filter(|w| w.draft && shown > 0) else { return Vec::new() };
    let Some(set) = valid.resources.first().and_then(|r| labels.get(&r.lang_code)).filter(|s| !s.draft && s.language == words.language) else { return Vec::new() };
    LabelSet { draft: true, ..set.clone() }.draft_finding(Group::Doc).into_iter().collect()
}

/// The info findings for the languages whose labels fell back (one per language, request order): code `labels_fell_back`, naming the language and the step.
pub fn label_findings(sets: &BTreeMap<String, LabelSet>, valid: &doc_request::request::ValidRequest) -> Vec<Value> {
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for r in &valid.resources {
        if seen.contains(&r.lang_code.as_str()) {
            continue;
        }
        seen.push(&r.lang_code);
        out.extend(sets.get(r.lang_code.as_str()).into_iter().flat_map(|set| set.findings(Group::Doc)));
    }
    out
}

/// The page footer of the whole document, which belongs to no one language's section: the first requested language's (the one the title page names first). `None`
/// when those labels are English: the footer is then written as it always was.
pub fn footer_of(sets: &BTreeMap<String, LabelSet>, valid: &doc_request::request::ValidRequest) -> Option<String> {
    let set = sets.get(valid.resources.first()?.lang_code.as_str())?;
    (!set.is_english()).then(|| doc_look::css::marked_footer(set))
}

/// The "Generated on ..." line of the page footer: the first requested language's label set (the footer's and the title page's), the generation time from the clock
/// (UTC; `DOC_JOBD_FIXED_CLOCK_UNIX` in tests) in ISO form ([`doc_l10n::Labeler::generated_on`]). Every document has it, English included; a document
/// served from the cache keeps the time it was made at, because the file is not made again.
pub fn generated_on_of(labeler: &Labeler, sets: &BTreeMap<String, LabelSet>, valid: &doc_request::request::ValidRequest, clock: &crate::clock::Clock) -> Option<String> {
    let set = sets.get(valid.resources.first()?.lang_code.as_str())?;
    let (year, month, day, hour, minute, second) = clock.parts();
    Some(labeler.generated_on(set, &doc_l10n::Moment { year, month, day, hour, minute, second }))
}

/// The language code of the words the label paragraphs of the document are in: the first requested language's label set (the one the footer and the title page come
/// from), lower case (`arb`, `fa`, `ur`, `fr`); `None` when those words are English. The Word writer reads it (`doc_docx::Job::label_lang`): only a right-to-left label
/// language changes its output, every other value writes what `None` writes.
pub fn label_lang_of(sets: &BTreeMap<String, LabelSet>, valid: &doc_request::request::ValidRequest) -> Option<String> {
    let set = sets.get(valid.resources.first()?.lang_code.as_str())?;
    (!set.is_english()).then(|| set.language.clone())
}

/// The direction of a language as the API's lookup gives it (`ltr`, `rtl`, any case): anything but `rtl` is left to right. This is what a heart language's resources are
/// written in; it reaches the interleaver as the book's `lang_direction` and so the part's `is_rtl`.
pub fn direction_of(api: &str) -> doc_model::model::Direction {
    if api.trim().eq_ignore_ascii_case("rtl") {
        doc_model::model::Direction::Rtl
    } else {
        doc_model::model::Direction::Ltr
    }
}

/// The language of the PDF's `<html lang>`: Simplified Chinese (`zh-Hans`) when the first requested language's labels are Chinese or the first requested language is
/// itself Chinese (a Chinese Bible with English labels), else `None`. Every other document gets no `lang` and no font rule, as before: its PDF is byte for byte what it was.
pub fn document_lang(sets: &BTreeMap<String, LabelSet>, valid: &doc_request::request::ValidRequest) -> Option<&'static str> {
    let first = valid.resources.first()?;
    let requested = first.lang_code.to_lowercase();
    let chinese_tag = requested.starts_with("zh") || requested.starts_with("cmn");
    if chinese_tag && doc_look::html::han_lang(&requested).is_none() {
        return None; // Traditional (`zh-TW`, `zh-Hant`): its labels read `zh`, but its text is not drawn in Simplified forms
    }
    sets.get(first.lang_code.as_str()).and_then(|set| doc_look::html::han_lang(&set.language)).or_else(|| doc_look::html::han_lang(&first.lang_code))
}

/// The right-to-left language of the document's label set, as the PDF's `<html lang>` (`ar`, `fa` or `ur`; [`doc_look::html::rtl_label_language`]): the first requested
/// language's label words (the footer and title page come from the same set) are Arabic, Persian or Urdu. `None` for every other document, whose PDF is then exactly what it was.
/// Under the approval switch `required` the label words are English (drafts are hidden), so this is `None` too: no Arabic-script language is served until a draft is.
pub fn document_rtl_lang(sets: &BTreeMap<String, LabelSet>, valid: &doc_request::request::ValidRequest) -> Option<&'static str> {
    let first = valid.resources.first()?;
    doc_look::html::rtl_label_language(&sets.get(first.lang_code.as_str())?.language)
}

fn is_text(path: &str) -> bool {
    let l = path.to_lowercase();
    l.ends_with(".md") || l.ends_with(".txt") || l.ends_with(".yaml") || l.ends_with(".yml")
}

/// DOC's `filter_usfm_files`: the first file's suffix decides how the book code is looked for: in the stem of a `.usfm` file, in the
/// whole path (which includes the repository directory's name) of a `.txt` file.
pub fn filter_usfm_files(files: &[String], book: &str) -> Vec<String> {
    let code = book.to_lowercase();
    let Some(first) = files.first() else { return Vec::new() };
    if first.ends_with(".usfm") {
        files.iter().filter(|f| doc_model::tree::path_stem(f).to_lowercase().contains(&code)).cloned().collect()
    } else if first.ends_with(".txt") {
        files.iter().filter(|f| f.to_lowercase().contains(&code)).cloned().collect()
    } else {
        Vec::new()
    }
}

/// What a USFM resource turned out to be on disk.
pub enum UsfmFound {
    /// No USFM file names the book: DOC builds an empty book and goes on.
    None,
    /// One file holds the book.
    Single(String),
    /// A Writer repository: chapter directories of chunk files; the core stitches them into one USFM text.
    Writer(Vec<(String, Vec<u8>)>),
}

/// DOC's `usfm_asset_file` over one repository: the `.usfm` files one level below its directory, else its `.txt` files, else the `.txt`
/// files two levels below it (`title.txt` excluded); the files of the book are those named for the book code; more than one file is a Writer
/// repository whose files (the chunk files and `front/title.txt`) are handed to the stitcher.
pub fn find_usfm(ws: &Workspace, reader: &dyn RepoReader, segment: &str, book: &str) -> Result<UsfmFound, JobError> {
    let found = booklist::find_usfm_files(ws, segment);
    let chosen = filter_usfm_files(&found, book);
    match chosen.len() {
        0 => Ok(UsfmFound::None),
        1 => Ok(UsfmFound::Single(chosen[0].clone())),
        _ => {
            let mut rels: Vec<String> = reader.files().into_iter().filter(|f| (f.ends_with(".usfm") || f.ends_with(".txt")) && f.matches('/').count() <= 1).collect();
            rels.sort();
            let mut files = Vec::with_capacity(rels.len());
            for rel in rels {
                match reader.read_text(&rel) {
                    Ok(Some(t)) => files.push((rel, t.into_bytes())),
                    Ok(None) => {}
                    Err(e) => return Err(JobError::permanent("usfm_unreadable", format!("{segment}/{rel}: {e}"))),
                }
            }
            Ok(UsfmFound::Writer(files))
        }
    }
}

/// The scripture the Translation Words definitions of `include_used` are chosen from when the request prints none of it: for each language that has Translation Words in the
/// request and no scripture, the books its Translation Words were asked for, as `(language, book)` in request order. Empty for every other request (another `tw_mode`, no
/// Translation Words, a language with scripture in the request: the words of the printed text are the words used, as before). A function of the request alone, so the parent
/// that locates the repositories and the core that parses them agree on the list and its order; a [`RepoInfo`] whose `index` is `resources.len() + n` is the n-th of them.
pub fn filter_scripture(valid: &doc_request::request::ValidRequest) -> Vec<(String, doc_model::model::BookCode)> {
    use doc_request::request::{ResourceKind, TwMode};
    let mut out: Vec<(String, doc_model::model::BookCode)> = Vec::new();
    if valid.tw_mode != TwMode::IncludeUsed {
        return out;
    }
    for r in valid.resources.iter().filter(|r| r.kind == ResourceKind::Tw) {
        let has_scripture = valid.resources.iter().any(|u| u.kind == ResourceKind::Usfm && u.lang_code == r.lang_code);
        if !has_scripture && !out.iter().any(|(l, b)| *l == r.lang_code && *b == r.book) {
            out.push((r.lang_code.clone(), r.book));
        }
    }
    out
}

/// The scripture types tried, in this order, for the text a filter-only book is read from: the unfoldingWord Literal Bible first, then the others.
fn filter_scripture_types() -> impl Iterator<Item = &'static str> {
    std::iter::once("ulb").chain(doc_model::tables::USFM_TYPES.iter().copied().filter(|t| *t != "ulb"))
}

/// The repository each `(language, book)` of [`filter_scripture`] is read from, by the first scripture type the catalog has for it, as `(n, repository)` for the n-th.
/// A book none of the types is found for is left out: its language's words are then all printed, with the warning `tw_used_words_without_scripture`, as before.
pub fn locate_filter_scripture(filter: &[(String, doc_model::model::BookCode)], rows: &[doc_lookup::catalog::RepoEntry]) -> Vec<(usize, RepoRef)> {
    filter.iter().enumerate().filter_map(|(n, (lang, book))| filter_scripture_types().find_map(|t| locator::resource_lookup(lang, t, book.as_str(), rows)).map(|found| (n, found))).collect()
}

struct Located {
    /// The requests that resolved to a repository, as `(index into the request list, repository)`, in request order.
    resolved: Vec<(usize, RepoRef)>,
    /// Requests DOC's lookup finds nothing for: they are left out of the document, each with a finding (DOC drops them silently).
    unresolved: Vec<usize>,
    unique: Vec<RepoRef>,
    findings: Vec<Value>,
}

/// What the core needs to know about the repository of one resolved resource request.
#[derive(Clone, Debug)]
pub struct RepoInfo {
    /// Index of the request in the validated request list.
    pub index: usize,
    pub url: String,
    pub segment: String,
    pub resource_type: String,
    pub lang_name: String,
    pub localized_lang_name: String,
    pub direction: String,
}

/// What the parse stage returns: the typed books, the findings it produced, and DOC's title page strings.
pub struct Parsed {
    pub books: Value,
    pub findings: Vec<Value>,
    pub title1: String,
    pub title2: String,
    /// `(lang_code, lower-case book code, national book name)` of the parsed USFM books: what the docx's running header names per language.
    pub book_names: Vec<(String, String, String)>,
    /// The languages that were asked for verse text (a USFM resource) and have none anywhere in the document: `(code, English name or "")`, request order.
    pub empty_verse_langs: Vec<(String, String)>,
    /// How many chapters got a note about a problem in their source text (the findings setting is on and a reader sees the problem); the chapters' own `note` carries the text.
    pub source_notes_shown: usize,
}

/// The languages that were asked for scripture and whose verses are all empty in every book of the document: no resource found, a book the repository does not
/// have, or a book whose verses carry no text. `usfm_books` is the parse stage's list of books (`chapters`: `[number, {content, verses: [[label, html]]}]`). A
/// language with verse text in any of its books, however few verses, is not named; a request with no scripture names no language.
pub fn empty_verse_languages(resources: &[doc_request::request::ResourceRequest], infos: &[RepoInfo], usfm_books: &[Value]) -> Vec<(String, String)> {
    /// Whether `html` has a visible character outside its tags.
    fn has_text(html: &str) -> bool {
        let mut in_tag = false;
        for c in html.replace("&nbsp;", " ").chars() {
            match c {
                '<' => in_tag = true,
                '>' => in_tag = false,
                c if !in_tag && !c.is_whitespace() && c != '\u{a0}' => return true,
                _ => {}
            }
        }
        false
    }
    let lang_has_text = |lang: &str| {
        usfm_books.iter().filter(|b| b["lang_code"] == lang).any(|b| b["chapters"].as_array().is_some_and(|cs| cs.iter().any(|c| c[1]["verses"].as_array().is_some_and(|vs| vs.iter().any(|v| v[1].as_str().is_some_and(has_text))))))
    };
    let mut out: Vec<(String, String)> = Vec::new();
    for r in resources.iter().filter(|r| r.kind == doc_request::request::ResourceKind::Usfm) {
        let lang = r.lang_code.as_str();
        if out.iter().any(|(l, _)| l == lang) || lang_has_text(lang) {
            continue;
        }
        // the English name the catalog gave the language, when any of its requests resolved to a repository
        let name = infos.iter().find(|n| resources.get(n.index).is_some_and(|x| x.lang_code == r.lang_code)).map(|n| n.lang_name.clone()).unwrap_or_default();
        out.push((lang.to_string(), name));
    }
    out
}

struct Provisioned {
    readers: HashMap<String, Arc<dyn RepoReader>>,
    roots: HashMap<String, PathBuf>,
    reused: u64,
}

/// Resource files to books: ULB through the USFM model, TN (and the other markdown resources) through
/// the readers. Pure CPU; runs in the core child (or on the blocking pool in inline mode).
/// `html_shapes`: chapters in DOC's own HTML shape (`div.chapter`, `span.verse`: what DOC's CSS styles) for the
/// HTML output; the docx path takes the model's semantic markup.
///
/// A book a repository has no file for is an empty book and a finding (DOC builds the document and goes on); only a request whose every
/// resource is an absent USFM book is an error, because there is nothing to build a document from.
///
/// `source_notes`: `Some` when the findings setting is on. The findings about the source text of every USFM book are then collected (one record per resource, book and code), and
/// each chapter of a book in which a reader sees a problem (verses run together, no verse numbers, verses missing, repeated or out of order) gets a `note` in these words
/// ([`crate::source_notes`]); `None`: nothing is collected and no chapter has a note, the books are what they were before the setting existed.
pub fn parse(p: &Prepared, infos: &[RepoInfo], readers_by_segment: &HashMap<String, Arc<dyn RepoReader>>, generate_docx: bool, html_shapes: bool, labels: &BTreeMap<String, LabelSet>, source_notes: Option<&SourceNoteWords>) -> Result<Parsed, JobError> {
    // the repositories past the request's own resources are the scripture read for the words of `include_used` ([`filter_scripture`]): parsed below, never printed
    let printed = p.valid.resources.len();
    let (infos, filter_infos): (Vec<RepoInfo>, Vec<RepoInfo>) = infos.iter().cloned().partition(|i| i.index < printed);
    let infos = infos.as_slice();
    let mut usfm_books: Vec<Value> = Vec::new();
    let mut dtos: Vec<Dto> = Vec::new();
    let mut tree = Tree::default();
    let mut seen: HashSet<String> = HashSet::new();
    let mut findings: Vec<Value> = Vec::new();
    let mut usfm_names: Vec<(String, String, String)> = Vec::new();
    let mut empty_usfm = 0usize;
    let mut source_notes_shown = 0usize;
    let ws = Workspace::new(readers_by_segment.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
    // A repository can serve several requests (the same language and type for two books): read the files of every book asked of it, once.
    let mut books_of: HashMap<&str, Vec<&str>> = HashMap::new();
    for repo in infos {
        let req = &p.valid.resources[repo.index];
        if req.kind != doc_request::request::ResourceKind::Usfm {
            books_of.entry(repo.segment.as_str()).or_default().push(req.book.as_str());
        }
    }
    // findings about the source text are reported once per (language, resource type, book), however many requests read the same book
    let mut source_seen: HashSet<(String, String, String)> = HashSet::new();
    let mut name_seen: HashSet<(String, String, String)> = HashSet::new();
    // the USFM books (language, book code) whose repository gave no name: entered with the English one, kitchen may name them
    let mut usfm_unnamed: HashSet<(String, String)> = HashSet::new();
    for repo in infos {
        let req = &p.valid.resources[repo.index];
        let book = req.book.as_str();
        let Some(reader) = readers_by_segment.get(&repo.segment) else {
            return Err(JobError::transient("repo_unavailable", format!("{} was not provisioned", repo.url)));
        };
        let rt_name = resource_name(labels, &req.lang_code, &req.resource_type);
        if req.kind == doc_request::request::ResourceKind::Usfm {
            let ref_ = RepoRef {
                url: repo.url.clone(),
                segment: repo.segment.clone(),
                resource_type: req.resource_type.clone(),
                components: Vec::new(),
                language: doc_lookup::catalog::Language { english_name: repo.lang_name.clone(), ietf_code: req.lang_code.clone(), national_name: repo.localized_lang_name.clone(), direction: repo.direction.clone() },
            };
            let source = match find_usfm(&ws, reader.as_ref(), &repo.segment, book)? {
                UsfmFound::None => {
                    findings.push(json!({"code": "usfm_not_found", "severity": "warning", "lang": req.lang_code, "book": book, "repo": repo.url, "message": doc_l10n::fmt("finding_usfm_not_found_doc", &[("repo", repo.url.to_string().as_str().into()), ("book", book.to_string().as_str().into())])}));
                    empty_usfm += 1;
                    String::new()
                }
                UsfmFound::Single(path) => match ws.read(&path) {
                    Ok(Some(s)) => s,
                    Ok(None) => return Err(JobError::transient("repo_unavailable", format!("{path} vanished from {}", repo.url))),
                    Err(e) => return Err(JobError::permanent("usfm_unreadable", format!("{path}: {e}"))),
                },
                UsfmFound::Writer(files) => doc_canon::stitch::stitch_writer_book(&files, book, ""),
            };
            let source = remove_xml_incompatible_chars(&source);
            // DOC does not repair USFM (captain, 2026-12-08): the text is parsed as the source has it, and what is wrong with it is reported below as findings.
            // The `\cl` lines come out unless the request asks for chapter labels (Python's `ensure_no_chapter_labels`: a label, not a defect).
            let source = if p.valid.options.use_chapter_labels { source } else { doc_canon::chapter_labels::remove_chapter_labels(&source) };
            let model = doc_canon::usfm::parse_book(&source);
            // The findings setting: with it off nothing about the source text is collected and no chapter has a note. With it on, the observations are found once per book; the findings
            // file gets one record per (resource, book, code) the first time a book is read, and every chapter in which a reader sees a problem gets its note.
            let mut chapter_notes: BTreeMap<u32, String> = BTreeMap::new();
            if let (Some(words), false) = (source_notes, source.is_empty()) {
                let hits = doc_canon::source_findings::hits(&source, &model);
                if source_seen.insert((req.lang_code.clone(), req.resource_type.clone(), book.to_lowercase())) {
                    let ctx = doc_canon::source_findings::Context { lang: &req.lang_code, resource: &req.resource_type, repo: Some(repo.url.as_str()), book };
                    findings.extend(doc_canon::source_findings::groups(hits.clone()).iter().map(|g| doc_canon::source_findings::record(&source, g, &ctx)));
                }
                chapter_notes = crate::source_notes::notes_for_book(&hits, words, html_shapes);
            }
            let opts = doc_canon::look::UlbOptions::default();
            let note_ids = doc_canon::notes::NoteIds::new(&[req.lang_code.as_str(), req.resource_type.as_str(), book]);
            let chapters: Vec<Value> = model
                .chapters
                .iter()
                .map(|c| {
                    // The notes (footnotes and cross references) print: the caller where the note stood, the notes after the chapter's text in a chapter layout, under each verse in a
                    // verse layout. The ids are unique in the whole document: the language, resource type and book of this USFM, then the chapter and the note's place in it.
                    let shape = if html_shapes { doc_canon::notes::Shape::Doc } else { doc_canon::notes::Shape::Look };
                    let rows = doc_canon::notes::chapter_verses(c, &note_ids, shape);
                    let verses: Vec<Value> = rows.iter().map(|r| if r.notes.is_empty() { json!([r.label, r.html]) } else { json!([r.label, r.html, r.notes]) }).collect();
                    let content = if html_shapes { doc_canon::notes::chapter_html_doc(c, &note_ids) } else { doc_canon::look::ulb_chapter_html_with(c, &opts, &note_ids) };
                    let mut chapter = json!({"content": content, "verses": verses});
                    if let Some(note) = chapter_notes.get(&c.number) {
                        chapter["note"] = json!(note);
                        source_notes_shown += 1;
                    }
                    json!([c.number, chapter])
                })
                .collect();
            // DOC's name for the book in the title: its own markers, the manifest, `front/title.txt`; else the English name of the book code
            let (localized, name_findings, from_toc) = booklist::usfm_book_name_choice(&ws, &ref_, &req.lang_code, book, &source, false, &doc_canon::KitchenCanon::new());
            for f in name_findings {
                findings.push(serde_json::to_value(f).unwrap_or(Value::Null));
            }
            // the capital-case rule fired (`\h` all capitals, `\toc1`/`\toc2` the same word in capital case): one info record per (language, resource, book), about the source
            if let Some(c) = from_toc {
                if name_seen.insert((req.lang_code.clone(), req.resource_type.clone(), book.to_lowercase())) {
                    let mut v = serde_json::to_value(booklist::toc_finding(&req.lang_code, &repo.url, book, &c, &localized)).unwrap_or(Value::Null);
                    v["origin"] = json!("source");
                    v["resource"] = json!(req.resource_type);
                    v["h"] = json!(c.h);
                    v["shown"] = json!(localized);
                    v["marker"] = json!(c.marker);
                    v["message"] = v["detail"].clone();
                    findings.push(v);
                }
            }
            if localized.is_empty() {
                usfm_unnamed.insert((req.lang_code.clone(), book.to_lowercase()));
            }
            let national = if localized.is_empty() { req.book.english_name().to_string() } else { localized };
            usfm_names.push((req.lang_code.clone(), book.to_lowercase(), national.clone()));
            let mut book_json = json!({
                "lang_code": req.lang_code, "lang_name": repo.lang_name, "book_code": book,
                "national_book_name": national, "resource_type_name": rt_name, "resource_type": req.resource_type, "chapters": chapters
            });
            // the heart language's direction, so the interleaver's part says `is_rtl`; written only when it is right to left (the key's default is left to right), so the books of
            // every left-to-right language are the JSON they always were
            if crate::direction::content_direction(&req.lang_code, &repo.direction).is_rtl() {
                book_json["lang_direction"] = json!("rtl");
            }
            usfm_books.push(book_json);
        } else {
            if seen.insert(repo.segment.clone()) {
                let files = reader.files();
                let mut texts: HashMap<String, Option<String>> = HashMap::new();
                let wanted_books = books_of.get(repo.segment.as_str()).map(Vec::as_slice).unwrap_or(&[]);
                for f in files.iter().filter(|f| is_text(f)) {
                    if wanted_books.iter().any(|b| wanted_text(f, b)) {
                        texts.insert(f.clone(), reader.read_text(f).ok().flatten());
                    }
                }
                tree.add_dir(&repo.segment, &TreeData { files, texts });
            }
            dtos.push(Dto {
                lang_code: req.lang_code.clone(),
                lang_name: repo.lang_name.clone(),
                resource_type: req.resource_type.clone(),
                resource_type_name: rt_name,
                book_code: book.to_string(),
                lang_direction: crate::direction::content_direction(&req.lang_code, &repo.direction),
                dir: repo.segment.clone(),
            });
        }
    }
    let usfm_for_filter = parse_filter_scripture(p, &filter_infos, readers_by_segment, html_shapes, labels)?;
    // Nothing to build a document from: every resource that resolved is a USFM book its repository does not have. Not transient.
    if dtos.is_empty() && !usfm_books.is_empty() && empty_usfm == usfm_books.len() {
        return Err(JobError::permanent("resource_unavailable", "none of the requested resources has content for the requested books".to_string()));
    }
    let reqs: Vec<Req> = p.valid.resources.iter().map(|r| Req { lang_code: r.lang_code.clone(), resource_type: r.resource_type.clone(), book_code: r.book.as_str().to_string() }).collect();
    // The language's own names, read before the books: the verse headings of the notes and questions use the same names the running header and the
    // title page show (the language's own scripture, else kitchen's name for it; English when neither has one). Headings only: the notes' own
    // text and links are as the resource wrote them.
    let (book_names, name_fell_back) = header_book_names_with(&p.valid.resources, usfm_names, &usfm_unnamed, &doc_canon::KitchenCanon::new());
    let heading_names = heading_names_for(&dtos, &book_names);
    let own_names = own_names_for(&dtos, &book_names, &doc_canon::KitchenCanon::new());
    let settings = ReaderSettings {
        generate_docx,
        show_tn_book_intro: p.valid.options.show_tn_book_intro,
        compat: ReaderCompat::fixed(),
        xref_links: p.xref_links,
        heading_names,
        own_names,
    };
    let rb = readers::read_books(&dtos, &reqs, &tree, &settings).map_err(|e| JobError::permanent("resource_unreadable", format!("{e:?}")))?;
    findings.extend(english_book_name_findings(&rb.english_refs));
    // a language other than English whose book name is the English one because nothing names it: one warning per language and book (captain, 2026-12-08)
    findings.extend(name_fallback_findings(&name_fell_back));
    findings.extend(rb.xref_dead.iter().map(|f| serde_json::to_value(f).unwrap_or(Value::Null)));
    let titles: Vec<TitleDto> = infos
        .iter()
        .map(|i| {
            let r = &p.valid.resources[i.index];
            TitleDto { lang_code: r.lang_code.clone(), lang_name: i.lang_name.clone(), localized_lang_name: i.localized_lang_name.clone(), resource_type_name: resource_name(labels, &r.lang_code, &r.resource_type), book_code: r.book.as_str().to_string() }
        })
        .collect();
    // The title page names its books with the same names the running header shows (the language's own scripture, else kitchen's name for the
    // language, else English): DOC's `get_languages_title_page_strings` only ever looked at the USFM books, so a request with no scripture for a
    // language (a Translation Notes, Questions or Words document alone) named the book in English there.
    let (title1, title2) = title_page_strings_with(&titles, &book_names, labels);
    let empty_verse_langs = empty_verse_languages(&p.valid.resources, infos, &usfm_books);
    Ok(Parsed { books: json!({"tn": rb.tn, "tnc": rb.tnc, "tq": rb.tq, "tw": rb.tw, "bc": rb.bc, "usfm": usfm_books, "usfm_for_filter": usfm_for_filter}), findings, title1, title2, book_names, empty_verse_langs, source_notes_shown })
}

/// The books of [`filter_scripture`] as the interleaver's `usfm_for_filter`: each one's chapters as the printed chapters of the same request would be (the same HTML, so the
/// words found are the words a printed Bible gives), and nothing else (no verses, notes, names or findings: nothing of it is printed). A book its repository has no file for
/// gives nothing: the words are then all printed with the warning, as when no repository was found. A repository that was not provisioned is the failure it is for a printed one.
fn parse_filter_scripture(p: &Prepared, filter_infos: &[RepoInfo], readers_by_segment: &HashMap<String, Arc<dyn RepoReader>>, html_shapes: bool, labels: &BTreeMap<String, LabelSet>) -> Result<Vec<Value>, JobError> {
    if filter_infos.is_empty() {
        return Ok(Vec::new());
    }
    let wanted = filter_scripture(&p.valid);
    let ws = Workspace::new(readers_by_segment.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
    let mut out: Vec<Value> = Vec::new();
    for repo in filter_infos {
        let Some((lang, book)) = wanted.get(repo.index - p.valid.resources.len()) else { continue };
        let book = book.as_str();
        let Some(reader) = readers_by_segment.get(&repo.segment) else {
            return Err(JobError::transient("repo_unavailable", format!("{} was not provisioned", repo.url)));
        };
        let source = match find_usfm(&ws, reader.as_ref(), &repo.segment, book)? {
            UsfmFound::None => continue,
            UsfmFound::Single(path) => match ws.read(&path) {
                Ok(Some(s)) => s,
                Ok(None) => return Err(JobError::transient("repo_unavailable", format!("{path} vanished from {}", repo.url))),
                Err(e) => return Err(JobError::permanent("usfm_unreadable", format!("{path}: {e}"))),
            },
            UsfmFound::Writer(files) => doc_canon::stitch::stitch_writer_book(&files, book, ""),
        };
        let source = remove_xml_incompatible_chars(&source);
        let source = if p.valid.options.use_chapter_labels { source } else { doc_canon::chapter_labels::remove_chapter_labels(&source) };
        let model = doc_canon::usfm::parse_book(&source);
        let opts = doc_canon::look::UlbOptions::default();
        let note_ids = doc_canon::notes::NoteIds::new(&[lang.as_str(), repo.resource_type.as_str(), book]);
        let chapters: Vec<Value> = model
            .chapters
            .iter()
            .map(|c| {
                let content = if html_shapes { doc_canon::notes::chapter_html_doc(c, &note_ids) } else { doc_canon::look::ulb_chapter_html_with(c, &opts, &note_ids) };
                json!([c.number, {"content": content, "verses": []}])
            })
            .collect();
        out.push(json!({
            "lang_code": lang, "lang_name": repo.lang_name, "book_code": book, "national_book_name": book,
            "resource_type_name": resource_name(labels, lang, &repo.resource_type), "resource_type": repo.resource_type, "chapters": chapters
        }));
    }
    Ok(out)
}

/// The verse-heading names of the notes and questions books to read: for each non-English `(language, book)` among them the name of `book_names`
/// when it differs from the English one (a name equal to the English one, or none, leaves the heading as built), fenced for a right-to-left
/// heading language. English and every request with no differing name give an empty map: those headings are byte for byte what they were.
fn heading_names_for(dtos: &[Dto], book_names: &[(String, String, String)]) -> BTreeMap<(String, String), String> {
    let mut out = BTreeMap::new();
    for d in dtos {
        if d.lang_code == "en" || d.lang_code.starts_with("en-") {
            continue;
        }
        let code = d.book_code.to_lowercase();
        let Some((_, _, name)) = book_names.iter().find(|(l, b, _)| *l == d.lang_code && *b == code) else { continue };
        if name.trim().is_empty() || doc_model::tables::is_english_name(&code, name) {
            continue;
        }
        out.insert((d.lang_code.clone(), code), readers::heading_book_name(name, d.lang_direction.is_rtl()));
    }
    out
}

/// The language's own name for every book it has one for, for each non-English language among the resources: the name `book_names` holds for a book of the
/// request (the language's own scripture, else kitchen), else kitchen's name for the language. A name equal to the English one, or none, gives no entry.
/// English gives nothing. Not used to change any text: the readers only compare it with the book names written in the source text of tn, tq and tw
/// (`english_book_name_findings`); unlike the headings' names these are not fenced for a right-to-left language.
fn own_names_for(dtos: &[Dto], book_names: &[(String, String, String)], kitchen: &dyn doc_model::names::NameProvider) -> BTreeMap<(String, String), String> {
    let mut out = BTreeMap::new();
    for d in dtos {
        if d.lang_code == "en" || d.lang_code.starts_with("en-") {
            continue;
        }
        for (code, _, _) in doc_model::tables::BOOKS.iter() {
            let key = (d.lang_code.clone(), (*code).to_string());
            if out.contains_key(&key) {
                continue;
            }
            let own = book_names.iter().find(|(l, b, _)| *l == d.lang_code && b == code).map(|(_, _, n)| n.clone());
            let name = own.filter(|n| !n.trim().is_empty()).or_else(|| {
                doc_model::model::BookCode::parse(code)
                    .and_then(|c| kitchen.national_name(&d.lang_code, c))
                    .filter(|p| !p.is_fallback && !p.text.trim().is_empty())
                    .map(|p| p.text)
            });
            if let Some(n) = name.filter(|n| !doc_model::tables::is_english_name(code, n)) {
                out.insert(key, n);
            }
        }
    }
    out
}

/// The findings file's report of the references the source text wrote with an English book name in a language that has its own (captain: DOC localizes what it
/// generates and leaves the source text as written, so a user who can edit the resource is told where it needs fixing). One info finding per (language, resource
/// type, book) the readers counted: `code` `english_book_name_in_source`, `lang`, `resource` (`tn`, `tq` or `tw`), `book` (the note's book; absent for Translation
/// Words, whose articles are not book-specific), `count`, `samples` (the first one or two distinct references as written) and the sentence in `message` and `detail`.
pub fn english_book_name_findings(found: &[readers::EnglishRefs]) -> Vec<Value> {
    found
        .iter()
        .map(|e| {
            let message = doc_l10n::fmt(
                "finding_english_book_name_in_source",
                &[("count", e.count.to_string().as_str().into()), ("lang", e.lang.as_str().into()), ("resource", e.resource_type.as_str().into()), ("samples", e.samples.join(", ").as_str().into())],
            );
            let mut f = json!({"code": "english_book_name_in_source", "severity": "info", "lang": e.lang, "resource": e.resource_type, "count": e.count, "samples": e.samples, "message": message, "detail": message});
            if let (Some(book), Some(o)) = (&e.book, f.as_object_mut()) {
                o.insert("book".into(), json!(book));
            }
            f
        })
        .collect()
}

/// The names the running header can show: the USFM books' own (`usfm_names`), then, for each requested resource of a language the scripture of
/// which is not in the request (Translation Notes, Questions, Words, Contents or the like on their own), the name kitchen holds for that book in
/// that language: the source `/book_codes_for_lang` uses for a book no resource of the language names. English only when the language is English
/// or kitchen has nothing for it (the part is then named by `attach_book_names` from the English table). A name taken from kitchen is logged at debug level, not raised as a finding.
fn header_book_names(resources: &[doc_request::request::ResourceRequest], usfm_names: Vec<(String, String, String)>, names: &dyn doc_model::names::NameProvider) -> Vec<(String, String, String)> {
    header_book_names_with(resources, usfm_names, &HashSet::new(), names).0
}

/// [`header_book_names`] and, besides, the (language, book code) pairs of a language other than English whose name was taken from the English table because
/// nothing named the book: no resource of the language in the request (`usfm_unnamed` lists the USFM books whose repository gave no name) and no name in the shared
/// names list. Each pair once, however many resources of the language ask for the book: the document raises one `name_fell_back_to_english` finding for it
/// ([`name_fallback_findings`]). The name chosen is the one [`header_book_names`] always chose.
fn header_book_names_with(
    resources: &[doc_request::request::ResourceRequest],
    usfm_names: Vec<(String, String, String)>,
    usfm_unnamed: &HashSet<(String, String)>,
    names: &dyn doc_model::names::NameProvider,
) -> (Vec<(String, String, String)>, Vec<(String, String)>) {
    let mut out = usfm_names;
    let mut fell_back: Vec<(String, String)> = Vec::new();
    for r in resources {
        let code = r.book.as_str().to_lowercase();
        let english = r.lang_code == "en" || r.lang_code.starts_with("en-");
        // a USFM book whose repository gave no name was entered with the English one: kitchen may know better
        let known = out.iter().position(|(l, b, _)| *l == r.lang_code && *b == code);
        if known.is_some_and(|i| english || !doc_model::tables::is_english_name(&code, &out[i].2)) {
            continue;
        }
        let provided = if english { None } else { names.national_name(&r.lang_code, r.book) };
        let name = match provided {
            Some(n) if !n.is_fallback && !n.text.is_empty() => {
                // not a finding: the document ends with the right name in the right language and the reader has nothing to do; the log says where it came from
                tracing::debug!(lang = %r.lang_code, book = %code, name = %n.text, locale = ?n.locale, "book name taken from the shared names list: no resource of the language in this request names the book");
                n.text
            }
            _ => {
                // the English name of a language that is not English, with nothing of the language to name the book: a USFM name that merely equals the English one
                // (`name_looks_english`, the language writes it so) is the language's own, not a fallback
                let unnamed = known.is_none() || usfm_unnamed.contains(&(r.lang_code.clone(), code.clone()));
                let pair = (r.lang_code.clone(), code.clone());
                if !english && unnamed && !fell_back.contains(&pair) {
                    fell_back.push(pair);
                }
                r.book.english_name().to_string()
            }
        };
        match known {
            Some(i) => out[i].2 = name,
            None => out.push((r.lang_code.clone(), code, name)),
        }
    }
    (out, fell_back)
}

/// The warning `name_fell_back_to_english` for each (language, book) of [`header_book_names_with`]: the header and the title show the English name of the book. The text is
/// plain; the web panel shows its own message for the code (`common_finding_name_english_*`).
fn name_fallback_findings(fell_back: &[(String, String)]) -> Vec<Value> {
    fell_back
        .iter()
        .map(|(lang, book)| {
            let message = "No name for this book in this language was found, so the English name is used.";
            json!({"code": "name_fell_back_to_english", "severity": "warning", "lang": lang, "book": book, "message": message, "detail": message})
        })
        .collect()
}

/// Replaces the `lang` and `book` the interleaver tagged each part with by `book_name`, the book's name in that part's language: the name the
/// language's own scripture gives (what the body's heading shows), else, for a language with no scripture in the request, the English name of the book.
/// A part tagged with a language only (a Translation Words definitions section) gets the name of that language's first book; an untagged part gets none
/// (the writer keeps the name of the part before it).
pub fn attach_book_names(parts: &mut Value, names: &[(String, String, String)]) {
    let Some(list) = parts.as_array_mut() else { return };
    for part in list {
        let Some(obj) = part.as_object_mut() else { continue };
        let lang = obj.remove("lang").and_then(|v| v.as_str().map(str::to_string));
        let book = obj.remove("book").and_then(|v| v.as_str().map(str::to_string));
        let name = match (&lang, &book) {
            (Some(l), Some(b)) => names
                .iter()
                .find(|(nl, nb, _)| nl == l && nb == b)
                .map(|(_, _, n)| n.clone())
                .or_else(|| doc_model::tables::BOOKS.iter().find(|(c, _, _)| c == b).map(|(_, n, _)| (*n).to_string())),
            (Some(l), None) => names.iter().find(|(nl, _, _)| nl == l).map(|(_, _, n)| n.clone()),
            _ => None,
        };
        if let Some(n) = name {
            obj.insert("book_name".into(), Value::String(n));
        }
    }
}

/// The name of the first requested resource's book in its language, for a document none of whose parts names a book (Translation Words in link mode
/// leave the body empty): kitchen's name for the language, else the English one.
fn first_book_fallback(first: &doc_request::request::ResourceRequest) -> String {
    let names = header_book_names(std::slice::from_ref(first), Vec::new(), &doc_canon::KitchenCanon::new());
    names.into_iter().next().map_or_else(|| first.book.english_name().to_string(), |(_, _, n)| n)
}

/// The book the document as a whole is about: the name of the first part that has one, else the English name of the first requested book.
pub fn document_book_name(parts: &Value, first_book_english: &str) -> String {
    parts
        .as_array()
        .and_then(|l| l.iter().find_map(|p| p.get("book_name").and_then(Value::as_str)))
        .map_or_else(|| first_book_english.to_string(), str::to_string)
}

pub fn assemble(p: &Prepared, books: Value, structure: &str, unresolved: &[Value], parse_findings: Vec<Value>, book_names: &[(String, String, String)], labels: &BTreeMap<String, LabelSet>) -> Result<(Value, Value), JobError> {
    let mut request = p.raw.clone();
    if let Some(o) = request.as_object_mut() {
        o.entry("tw_mode").or_insert(json!("link"));
    }
    let input = json!({"request": request, "books": books, "bug_compat": "fixed", "structure": structure, "unresolved": unresolved, "tag_scope": structure == "proposed_look", "labels": labels, "xref_links": p.xref_links}).to_string();
    let out = doc_canon::run_json(&input);
    let v: Value = serde_json::from_str(&out).map_err(|e| JobError::permanent("core_output", e.to_string()))?;
    if v["ok"] != json!(true) {
        return Err(JobError::permanent("core_rejected", out.chars().take(400).collect::<String>()));
    }
    let mut findings = v["findings"].clone();
    if let Some(list) = findings.as_array_mut() {
        list.extend(parse_findings);
        merge_xref_findings(list);
    }
    let mut parts = v["parts"].clone();
    if structure == "proposed_look" {
        attach_book_names(&mut parts, book_names);
        // a document whose first part carries no language or book (Translation Words on their own are not book-specific) is named by the first
        // requested resource: its book in its language, not the English name the writer would otherwise fall back to
        if let (Some(first_part), Some(r)) = (parts.as_array_mut().and_then(|l| l.first_mut()).and_then(Value::as_object_mut), p.valid.resources.first()) {
            if !first_part.contains_key("book_name") {
                let code = r.book.as_str().to_lowercase();
                if let Some((_, _, n)) = book_names.iter().find(|(l, b, _)| *l == r.lang_code && *b == code) {
                    first_part.insert("book_name".into(), Value::String(n.clone()));
                }
            }
        }
    }
    Ok((parts, findings))
}

/// The dead cross-reference links of the document as ONE finding per language and resource type of the target, `xref_dead_in_output`, with `count`, `samples` (the first
/// three) and the sentence in `message` and `detail`. Two stages count them: the readers (a reference to a note that is not in the repository or whose book is not
/// requested: plain text from the start) and the interleaver (a link whose target the finished document lacks, which it made its text); this adds the two counts of a
/// (language, resource type) and takes the findings of the two out of the list, the merged one in the place of the first.
pub fn merge_xref_findings(list: &mut Vec<Value>) {
    const CODE: &str = "xref_dead_in_output";
    type Merged = (Option<String>, Option<String>, u64, Vec<String>);
    let mut merged: Vec<Merged> = Vec::new();
    let mut first_at: Option<usize> = None;
    let mut kept: Vec<Value> = Vec::with_capacity(list.len());
    for f in list.drain(..) {
        if f["code"] != json!(CODE) {
            kept.push(f);
            continue;
        }
        first_at.get_or_insert(kept.len());
        let (lang, resource) = (f["lang"].as_str().map(str::to_string), f["resource"].as_str().map(str::to_string));
        let at = match merged.iter().position(|m| m.0 == lang && m.1 == resource) {
            Some(i) => i,
            None => {
                merged.push((lang, resource, 0, Vec::new()));
                merged.len() - 1
            }
        };
        merged[at].2 += f["count"].as_u64().unwrap_or(1);
        for sample in f["samples"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            if merged[at].3.len() < doc_model::xref::MAX_SAMPLES && !merged[at].3.iter().any(|x| x == sample) {
                merged[at].3.push(sample.to_string());
            }
        }
    }
    merged.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    let out: Vec<Value> = merged
        .into_iter()
        .map(|(lang, resource, count, samples)| {
            let l = lang.clone().unwrap_or_default();
            let r = match resource.as_deref() {
                Some("tn") => "Translation Notes".to_string(),
                Some("tw") => "Translation Words".to_string(),
                other => other.unwrap_or_default().to_string(),
            };
            let message = doc_l10n::fmt("finding_xref_dead_in_output", &[("count", count.to_string().as_str().into()), ("lang", l.as_str().into()), ("resource", r.as_str().into()), ("samples", samples.join("; ").as_str().into())]);
            let mut f = json!({"code": CODE, "severity": "info", "resource": resource, "count": count, "samples": samples, "message": message, "detail": message});
            if let (Some(lang), Some(o)) = (lang, f.as_object_mut()) {
                o.insert("lang".into(), json!(lang));
            }
            f
        })
        .collect();
    let at = first_at.unwrap_or(kept.len()).min(kept.len());
    kept.splice(at..at, out);
    *list = kept;
}

/// The notice of each language with no verse text, in the label set of the document's first language (English unless an approved translation exists).
pub fn verse_notices(labels: &BTreeMap<String, LabelSet>, valid: &doc_request::request::ValidRequest, empty: &[(String, String)]) -> Vec<String> {
    let label_language = valid.resources.first().and_then(|r| labels.get(&r.lang_code)).map(|s| s.language.clone()).unwrap_or_else(|| "en".to_string());
    empty.iter().map(|(code, name)| doc_l10n::no_verse_text_notice(&label_language, &doc_l10n::language_shown((!name.is_empty()).then_some(name.as_str()), code))).collect()
}

/// Put the notices into the document's parts: one quiet paragraph each (`p.verse-notice`), in one part right after the first part (the first title of the document,
/// so the notice sits near the top and in the section of that title, not on a page of its own). The docx and the PDF in its look are made from these same parts.
pub fn insert_verse_notices(parts: &mut Value, notices: &[String]) {
    let Some(list) = parts.as_array_mut() else { return };
    if notices.is_empty() {
        return;
    }
    let content: String = notices.iter().map(|n| format!("<p class=\"{}\">{}</p>", doc_look::html::VERSE_NOTICE_CLASS, html::escape_html(n))).collect();
    let at = list.len().min(1);
    list.insert(at, json!({"content": content, "is_rtl": false, "add_page_break": false}));
}

/// The findings file's record that the notices were shown: one info finding per language (a DOC document has no cells to count; the reasons are the findings
/// next to it: resource_not_in_catalog, usfm_not_found, ...).
pub fn verse_notice_findings(empty: &[(String, String)]) -> Vec<Value> {
    empty.iter().map(|(code, _)| json!({"code": "no_verse_text_notice", "severity": "info", "lang": code, "message": doc_l10n::fmt("finding_no_verse_text_notice_doc", &[("language", code.as_str().into())])})).collect()
}

/// Which text files of a markdown resource repository the readers may need for `book`: the files at the top level,
/// the book's own directory (`jud`, or Bible Commentary's `66-jud`), the shared article directories of the
/// commentary and Translation Words repositories (`articles/`, `bible/`), and nothing else (a Translation Notes
/// repository has a directory per book, and reading all of them would read the whole Bible).
fn wanted_text(path: &str, book: &str) -> bool {
    let Some((first, _)) = path.split_once('/') else { return true };
    let first_l = first.to_ascii_lowercase();
    let book_l = book.to_ascii_lowercase();
    let numbered = first_l.split_once('-').is_some_and(|(n, rest)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && rest == book_l);
    first_l == book_l || numbered || first_l == "articles" || first_l == "bible"
}

impl<C: Catalog, A: Acquirer, S: JobStore> DocPipeline<C, A, S> {
    /// One stage: its own deadline, one structured log line (request id, task, attempt, stage, duration, result)
    /// and a duration observation for the metrics.
    async fn stage<T>(&self, ctx: &JobCtx, key: &str, name: &'static str, limit: Duration, fut: impl std::future::Future<Output = Result<T, JobError>>) -> Result<T, JobError> {
        let t = Instant::now();
        let r = match tokio::time::timeout(limit, fut).await {
            Ok(r) => r,
            Err(_) => Err(JobError::transient("stage_timeout", format!("stage '{name}' did not finish in {} s", limit.as_secs()))),
        };
        let ms = t.elapsed().as_millis() as u64;
        match &r {
            Ok(_) => info!(request_id = %ctx.request_id, task_id = %ctx.task_id, attempt = ctx.attempt, key, stage = name, ms, ok = true, "stage finished"),
            Err(e) => warn!(request_id = %ctx.request_id, task_id = %ctx.task_id, attempt = ctx.attempt, key, stage = name, ms, ok = false, error = %e, "stage failed"),
        }
        metrics::observe_stage(&*self.store, name, t.elapsed().as_secs_f64()).await;
        r
    }

    /// DOC's `resource_lookup_dto` for every request, over the primary catalog plus DOC's augmentation. A request the lookup finds nothing for
    /// is left out of the document with a finding, as DOC leaves it out (silently); a request that resolves to nothing at all still ends with a
    /// document.
    async fn locate(&self, p: &Prepared) -> Result<Located, JobError> {
        let deadline = Deadline::after(self.cfg.stages.locate);
        let rows = self.app.catalog_rows(deadline).await.map_err(|e| JobError::transient("catalog_unavailable", e.to_string()))?;
        let mut resolved: Vec<(usize, RepoRef)> = Vec::new();
        let mut unresolved: Vec<usize> = Vec::new();
        let mut unique: Vec<RepoRef> = Vec::new();
        let mut findings: Vec<Value> = Vec::new();
        for (i, r) in p.valid.resources.iter().enumerate() {
            match locator::resource_lookup(&r.lang_code, &r.resource_type, r.book.as_str(), &rows) {
                Some(found) => {
                    if !unique.iter().any(|u| u.url == found.url) {
                        unique.push(found.clone());
                    }
                    resolved.push((i, found));
                }
                None => {
                    unresolved.push(i);
                    findings.push(json!({"code": "resource_not_in_catalog", "severity": "warning", "lang": r.lang_code, "book": r.book.as_str(), "message": doc_l10n::fmt("finding_resource_not_in_catalog_doc", &[("resource_type", r.resource_type.to_string().as_str().into()), ("lang", r.lang_code.to_string().as_str().into())])}));
                }
            }
        }
        // the chosen books' text for the words of `include_used` when the request prints no scripture of the language (read, never printed)
        let filter = filter_scripture(&p.valid);
        for (n, found) in locate_filter_scripture(&filter, &rows) {
            if !unique.iter().any(|u| u.url == found.url) {
                unique.push(found.clone());
            }
            resolved.push((p.valid.resources.len() + n, found));
        }
        Ok(Located { resolved, unresolved, unique, findings })
    }

    async fn provision(&self, located: &Located) -> Result<Provisioned, JobError> {
        let requests: Vec<RepoRequest> = located.unique.iter().map(|r| RepoRequest { url: r.url.clone(), segment: r.segment.clone() }).collect();
        let acq = self.app.acquirer().acquire(&requests, Deadline::after(self.cfg.stages.provision)).await;
        if let Some(f) = acq.failed.first() {
            return Err(JobError::transient("repo_unavailable", format!("{}: {:?} after {} attempt(s): {}", f.url, f.kind, f.attempts, f.message)));
        }
        let mut out = Provisioned { readers: HashMap::new(), roots: HashMap::new(), reused: 0 };
        for a in acq.acquired {
            if a.freshness == Freshness::Cached {
                out.reused += 1;
            }
            if let Some(r) = &a.root {
                out.roots.insert(a.segment.clone(), r.clone());
            }
            out.readers.insert(a.segment.clone(), a.reader.clone());
        }
        Ok(out)
    }

    /// The words of the chapter notes when the findings setting is on (`None`: off, nothing is collected and no chapter has a note).
    fn source_note_words(&self, p: &Prepared, labels: &BTreeMap<String, LabelSet>) -> Option<SourceNoteWords> {
        self.cfg.findings.then(|| self.cfg.labeler.source_note_words(&note_language(labels, &p.valid)))
    }

    async fn append_findings(&self, key: &str, extra: Vec<Value>) {
        if extra.is_empty() || !self.cfg.findings {
            return;
        }
        let path = self.cfg.dirs.findings_path(key);
        let mut all: Vec<Value> = tokio::fs::read(&path).await.ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        all.extend(extra);
        if let Ok(bytes) = serde_json::to_vec_pretty(&all) {
            let _ = write_atomic(&path, &bytes).await;
        }
    }

    /// The findings of `code` in the findings file replaced by `extra` (a PDF made again must not say it twice).
    async fn replace_findings(&self, key: &str, code: &str, extra: Vec<Value>) {
        if !self.cfg.findings {
            return;
        }
        let path = self.cfg.dirs.findings_path(key);
        let Some(mut all) = tokio::fs::read(&path).await.ok().and_then(|b| serde_json::from_slice::<Vec<Value>>(&b).ok()) else { return };
        let before = all.len();
        all.retain(|f| f["code"] != code);
        if all.len() == before && extra.is_empty() {
            return;
        }
        all.extend(extra);
        if let Ok(bytes) = serde_json::to_vec_pretty(&all) {
            let _ = write_atomic(&path, &bytes).await;
        }
    }

    /// The email step for a docx request: idempotent per task (see [`crate::email`]).
    async fn send_email(&self, ctx: &JobCtx, p: &Prepared, doc_path: &Path, mime: &'static str) -> Result<(), JobError> {
        let (Some(cfg), Some(to)) = (self.cfg.email.as_ref(), p.valid.email_address.as_deref()) else { return Ok(()) };
        if !cfg.enabled {
            metrics::incr(&*self.store, "doc_email_total", &[("outcome", "skipped")]).await;
            return Ok(());
        }
        ctx.progress(Progress::SendingEmail).await;
        let body = email::email_body(self.cfg.email_body_template.as_deref(), &p.key);
        let mail = Mail { to, message_id: format!("{}.{}", ctx.task_id, p.key), body, attachment: Some((doc_path, mime)) };
        let owner = format!("{}#a{}", ctx.task_id, ctx.attempt);
        let last = ctx.attempt >= ctx.max_attempts;
        let outcome = email::deliver(&*self.store, cfg, &ctx.task_id, &owner, &mail, last).await;
        let (label, finding): (&str, Option<(&str, String)>) = match &outcome {
            Delivery::Sent => ("sent", None),
            Delivery::AlreadySent => ("already_sent", None),
            Delivery::Skipped => ("skipped", None),
            Delivery::InDoubt => ("in_doubt", Some(("email_in_doubt", doc_l10n::text("finding_email_in_doubt").to_string()))),
            Delivery::Failed(m) => ("failed", Some(("email_not_sent", m.clone()))),
            Delivery::RetryLater(_) => ("retry", None),
        };
        if label != "retry" {
            metrics::incr(&*self.store, "doc_email_total", &[("outcome", label)]).await;
        }
        if let Some((code, message)) = finding {
            self.append_findings(&p.key, vec![json!({"code": code, "severity": "warning", "message": message})]).await;
        }
        match outcome {
            Delivery::RetryLater(m) => Err(JobError::transient("email_retry", m)),
            _ => Ok(()),
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn core(&self, ctx: &JobCtx, p: &Prepared, located: &Located, prov: &Provisioned, structure: &str, generate_docx: bool, scratch: &Path, labels: &BTreeMap<String, LabelSet>) -> Result<CoreResult, JobError> {
        let infos: Vec<RepoInfo> = located
            .resolved
            .iter()
            .map(|(i, r)| RepoInfo {
                index: *i,
                url: r.url.clone(),
                segment: r.segment.clone(),
                resource_type: r.resource_type.clone(),
                lang_name: r.language.english_name.clone(),
                localized_lang_name: r.language.national_name.clone(),
                direction: r.language.direction.clone(),
            })
            .collect();
        let unresolved: Vec<Value> = located
            .unresolved
            .iter()
            .map(|i| {
                let r = &p.valid.resources[*i];
                json!({"lang_code": r.lang_code, "resource_type": r.resource_type, "book_code": r.book.as_str()})
            })
            .collect();
        let all_on_disk = infos.iter().all(|i| prov.roots.contains_key(&i.segment));
        if self.cfg.core.mode == CoreMode::Child && all_on_disk {
            let items = infos
                .iter()
                .map(|i| CoreItem {
                    index: i.index,
                    url: i.url.clone(),
                    segment: i.segment.clone(),
                    resource_type: i.resource_type.clone(),
                    lang_name: i.lang_name.clone(),
                    localized_lang_name: i.localized_lang_name.clone(),
                    direction: i.direction.clone(),
                    dir: prov.roots.get(&i.segment).cloned().unwrap_or_default(),
                })
                .collect();
            let input = CoreInput { request: p.raw.clone(), items, unresolved, structure: structure.to_string(), generate_docx, html_shapes: !generate_docx, labels: labels.clone(), source_notes: self.source_note_words(p, labels), xref_links: p.xref_links };
            return run_core_child(&self.cfg.core, &input, scratch, Some(ctx)).await;
        }
        let (request, readers, structure, labels, words, xref_links) = (p.raw.clone(), prov.readers.clone(), structure.to_string(), labels.clone(), self.source_note_words(p, &labels), p.xref_links);
        tokio::task::spawn_blocking(move || run_core_with_readers(&request, &infos, &unresolved, &readers, &structure, generate_docx, !generate_docx, &labels, words.as_ref(), xref_links))
            .await
            .map_err(|e| JobError::transient("internal_panic", e.to_string()))?
    }
}

impl<C: Catalog, A: Acquirer, S: JobStore> DocPipeline<C, A, S> {
    /// Locate, provision, run the core, make the document (docx or HTML) and place it with its findings. Returns the
    /// findings this step adds to the core's (a finding that belongs to the HTML wrapper, for instance).
    async fn build_main(&self, ctx: &JobCtx, p: &Prepared, kind: &str, doc_path: &Path, scratch: &Path, started: Instant) -> Result<(), JobError> {
        let key = p.key.clone();
        let labels = label_sets(&self.cfg.labeler, &p.valid);
        let is_docx = kind == KIND_DOCX;
        let scratch_path: PathBuf = scratch.to_path_buf();
        ctx.progress(Progress::LocatingAssets).await;
        let located = self.stage(ctx, &key, "locate", self.cfg.stages.locate, self.locate(p)).await?;

        ctx.progress(Progress::ProvisioningAssetFiles).await;
        let prov = self.stage(ctx, &key, "provision", self.cfg.stages.provision, self.provision(&located)).await?;
        if prov.reused > 0 {
            let _ = self.store.metric_add(&[(metrics::counter("doc_cache_hits_total", &[("kind", "repository")]), prov.reused)]).await;
        }

        // The core (parse and assemble) is one unit that can run in a killable child; its two progress strings
        // are published around it so the legacy status order is kept.
        ctx.progress(Progress::ParsingAssetFiles).await;
        let structure = if is_docx { self.cfg.structure.clone() } else { "as_built".to_string() };
        let core_limit = self.cfg.stages.parse + self.cfg.stages.assemble;
        let core_out = self.stage(ctx, &key, "core", core_limit, self.core(ctx, p, &located, &prov, &structure, is_docx, &scratch_path, &labels)).await?;
        ctx.progress(Progress::AssemblingContent).await;
        let CoreResult { mut parts, mut findings, title1, title2, empty_verse_langs, source_notes_shown } = core_out;
        // a language with no verse text in the whole document: the docx says so in a note near its top (the PDF in the docx's look, below, the same); DOC's own HTML is as it was
        if is_docx {
            insert_verse_notices(&mut parts, &verse_notices(&labels, &p.valid, &empty_verse_langs));
        }
        if let Some(list) = findings.as_array_mut() {
            if is_docx {
                list.extend(verse_notice_findings(&empty_verse_langs));
            }
            list.extend(located.findings.iter().cloned());
            // the labels of a language fell back (to a parent, a gateway or English): an info finding names the language and the step
            list.extend(label_findings(&labels, &p.valid));
            list.extend(note_draft_findings(&labels, &p.valid, self.source_note_words(p, &labels).as_ref(), source_notes_shown));
        }
        let findings_bytes = serde_json::to_vec_pretty(&findings).map_err(|e| JobError::permanent("findings_encode", e.to_string()))?;
        let mut extra: Vec<Value> = Vec::new();

        if is_docx {
            ctx.progress(Progress::ConvertingToDocx).await;
            let first = &p.valid.resources[0];
            let out_scratch: PathBuf = scratch_path.join("out.docx");
            let job = DocxJob {
                version: crate::seam::DOCX_JOB_VERSION,
                job_id: ctx.task_id.clone(),
                request_id: ctx.request_id.clone(),
                request_key: key.clone(),
                output_path: out_scratch.clone(),
                book_name: document_book_name(&parts, &first_book_fallback(first)),
                title1: title1.clone(),
                title2: title2.clone(),
                year: self.cfg.clock.year(),
                page_footer: footer_of(&labels, &p.valid).unwrap_or_default(),
                generated_on: generated_on_of(&self.cfg.labeler, &labels, &p.valid, &self.cfg.clock).unwrap_or_default(),
                label_lang: label_lang_of(&labels, &p.valid).unwrap_or_default(),
                parts,
            };
            let report = self.stage(ctx, &key, "docx", Duration::from_secs(3600), crate::docx_core::run_core(&job, Some(ctx))).await?;
            if ctx.is_cancelled() {
                return Err(JobError::transient("docx_worker_cancelled", "cancelled before placement"));
            }
            if self.cfg.dump_parts {
                let bytes = serde_json::to_vec_pretty(&job.parts).map_err(|e| JobError::permanent("parts_encode", e.to_string()))?;
                write_atomic(&self.cfg.dirs.output.join(format!("{key}.parts.json")), &bytes).await?;
                // CI: exactly the writer's inputs, for the Python reference generator (python/docx/gen_docx.py) to be run on and compared part by part
                let dumped = json!({"book_name": job.book_name, "title1": job.title1, "title2": job.title2, "year": job.year, "generated_on": job.generated_on, "parts": job.parts});
                write_atomic(&self.cfg.dirs.output.join(format!("{key}.docx-job.json")), &serde_json::to_vec(&dumped).map_err(|e| JobError::permanent("parts_encode", e.to_string()))?).await?;
            }
            // The findings first, then the document: when the document exists, its findings do. With the findings setting off there is no findings file.
            if self.cfg.findings {
                write_atomic(&self.cfg.dirs.findings_path(&key), &findings_bytes).await?;
            }
            place_atomic(&out_scratch, doc_path).await?;
            info!(request_id = %ctx.request_id, key = %key, task_id = %ctx.task_id, total_ms = started.elapsed().as_millis() as u64, docx_wall_ms = report.wall.as_millis() as u64, worker_pid = report.pid, "document placed");
            if !report.result.warnings.is_empty() {
                // the first lines, not only the count: a tag the writer read with a quote that never closes (it swallows the text up to the next quote) must be seen in the log (they are a few lines each, capped by the writer)
                let first = report.result.warnings.iter().take(5).map(String::as_str).collect::<Vec<_>>().join(" | ");
                warn!(request_id = %ctx.request_id, key = %key, warnings = report.result.warnings.len(), first = %first, "docx worker warnings");
            }
        } else {
            let (timestring, year) = (self.cfg.clock.ctime(), self.cfg.clock.year());
            if self.cfg.dump_parts {
                let bytes = serde_json::to_vec_pretty(&parts).map_err(|e| JobError::permanent("parts_encode", e.to_string()))?;
                write_atomic(&self.cfg.dirs.output.join(format!("{key}.parts.json")), &bytes).await?;
            }
            let mut content = html::compose_document(&parts);
            if p.valid.resources.iter().any(|r| r.kind == doc_request::request::ResourceKind::Usfm) {
                let (c, replaced) = html::check_content_for_issues(content);
                content = c;
                if replaced {
                    extra.push(json!({"code": "html_no_verses", "severity": "warning", "message": doc_l10n::text("finding_html_no_verses")}));
                }
            }
            let header = self.cfg.templates.header(false, &html::escape_html(&title1), &html::escape_html(&title2), "", &timestring, year)?;
            // DOC's template underlines every link; the cross-reference links of the notes are not underlined and not coloured (the print stays clean)
            let header = if p.xref_links { html::with_xref_css(&header) } else { header };
            let doc = html::enclose(&content, &header);
            let out_scratch = scratch_path.join("out.html");
            tokio::fs::write(&out_scratch, doc.as_bytes()).await.map_err(|e| JobError::transient("scratch_io", format!("{}: {e}", out_scratch.display())))?;
            if self.cfg.findings {
                write_atomic(&self.cfg.dirs.findings_path(&key), &findings_bytes).await?;
            }
            place_atomic(&out_scratch, doc_path).await?;
            info!(request_id = %ctx.request_id, key = %key, task_id = %ctx.task_id, total_ms = started.elapsed().as_millis() as u64, bytes = doc.len(), "document placed");
        }
        self.append_findings(&key, extra).await;
        Ok(())
    }

    /// The parts the PDF in the docx's look is made from: the core run a second time with the structure the docx generator reads (`proposed_look`),
    /// next to the first run that made DOC's own HTML (which DOC's tests parse and which is unchanged). Locating and provisioning are repeated
    /// (a lookup and the on-disk clones, no new download).
    async fn pdf_look_parts(&self, ctx: &JobCtx, p: &Prepared, scratch: &Path) -> Result<LookData, JobError> {
        let key = &p.key;
        let located = self.stage(ctx, key, "locate", self.cfg.stages.locate, self.locate(p)).await?;
        let prov = self.stage(ctx, key, "provision", self.cfg.stages.provision, self.provision(&located)).await?;
        let core_limit = self.cfg.stages.parse + self.cfg.stages.assemble;
        let labels = label_sets(&self.cfg.labeler, &p.valid);
        let out = self.stage(ctx, key, "core", core_limit, self.core(ctx, p, &located, &prov, "proposed_look", true, scratch, &labels)).await?;
        let first = &p.valid.resources[0];
        let mut parts = out.parts;
        let book = document_book_name(&parts, &first_book_fallback(first));
        insert_verse_notices(&mut parts, &verse_notices(&labels, &p.valid, &out.empty_verse_langs));
        let rtl_lang = document_rtl_lang(&labels, &p.valid);
        Ok(LookData { parts, book, title1: out.title1, title2: out.title2, footer: footer_of(&labels, &p.valid), generated_on: generated_on_of(&self.cfg.labeler, &labels, &p.valid, &self.cfg.clock), lang: document_lang(&labels, &p.valid).or(rtl_lang), rtl: rtl_lang.is_some(), empty_verse_langs: out.empty_verse_langs })
    }

    /// HTML to PDF with Prince or WeasyPrint; the PDF is placed under the request key.
    ///
    /// With `look` the PDF is made in the docx's look from the core's parts (`doc-look`, the port of `python/pdf_look.py`); `html_path` (DOC's own HTML) stays the
    /// request's HTML output and is not rendered then. The engine command is run here.
    async fn convert_pdf(&self, ctx: &JobCtx, key: &str, html_path: &Path, look: Option<LookData>, scratch: &Path, use_prince: bool) -> Result<PathBuf, JobError> {
        let Some(cfg) = self.cfg.pdf.as_ref() else { return Err(JobError::permanent("pdf_not_configured", "no PDF engine is configured")) };
        ctx.progress(Progress::ConvertingToPdf).await;
        let out_scratch = scratch.join("out.pdf");
        let engine = cfg.engine_for(use_prince).to_string();
        let year = self.cfg.clock.year();
        // the HTML the engine renders: the docx's look written here from the parts, or DOC's own HTML
        let src = match &look {
            Some(l) => {
                let body = look_body(&l.parts, l.rtl);
                let doc = doc_look::html::pdf_document_full(&body, &l.book, &l.title1, &l.title2, year, l.footer.as_deref(), l.generated_on.as_deref(), l.lang, l.rtl);
                let path = scratch.join("out.pdf.look.html");
                tokio::fs::write(&path, doc.as_bytes()).await.map_err(|e| JobError::transient("scratch_io", format!("{}: {e}", path.display())))?;
                if self.cfg.dump_parts {
                    // CI: the PDF's source and the parts it was made from, kept beside the PDF (the Python's pdf_look.py is run on the same parts and the two compared)
                    let dumped = json!({"parts": l.parts, "book_name": l.book, "title1": l.title1, "title2": l.title2, "year": year, "generated_on": l.generated_on});
                    write_atomic(&self.cfg.dirs.output.join(format!("{key}.look-parts.json")), &serde_json::to_vec(&dumped).map_err(|e| JobError::permanent("parts_encode", e.to_string()))?).await?;
                    write_atomic(&self.cfg.dirs.output.join(format!("{key}.look.html")), doc.as_bytes()).await?;
                }
                path
            }
            None => html_path.to_path_buf(),
        };
        let d = self.stage(ctx, key, "pdf", Duration::from_secs(3600), crate::pdf::run_pdf_direct(cfg, &engine, &src, &out_scratch, &ctx.request_id, Some(ctx))).await?;
        if let Some(why) = &d.fallback {
            self.pdf_fallback_finding(key, d.engine, Some(why)).await;
        }
        let report = d.report;
        let dest = self.cfg.dirs.pdf_path(key);
        place_atomic(&out_scratch, &dest).await?;
        info!(request_id = %ctx.request_id, key, bytes = report.bytes, pdf_wall_ms = report.wall.as_millis() as u64, "pdf placed");
        Ok(dest)
    }

    /// Prince was asked for and the PDF is WeasyPrint's: a counter and a finding next to the document.
    async fn pdf_fallback_finding(&self, key: &str, used: &str, why: Option<&str>) {
        let _ = self.store.metric_add(&[(metrics::counter("doc_pdf_engine_fallbacks_total", &[("engine", used)]), 1)]).await;
        let message = match why {
            Some(w) => doc_l10n::fmt("finding_pdf_engine_fallback_reason", &[("engine", used.into()), ("reason", w.into())]),
            None => doc_l10n::fmt("finding_pdf_engine_fallback", &[("engine", used.into())]),
        };
        self.append_findings(key, vec![json!({"code": "pdf_engine_fallback", "severity": "warning", "message": message})]).await;
    }
}

/// The body of the PDF in the docx's look: the parts' `content` in order, each put in a `div` that sets its direction when it is not the document's ([`doc_look::html::part_html`]:
/// a left-to-right part of a left-to-right document is its own string, so the body of every document that has no right-to-left part is what it always was). The parts' `is_rtl` is the
/// interleaver's flag, set from the heart language's direction.
pub fn look_body(parts: &Value, document_rtl: bool) -> String {
    let Some(list) = parts.as_array() else { return String::new() };
    list.iter()
        .filter_map(|p| {
            let content = p.get("content").and_then(Value::as_str)?;
            let rtl = p.get("is_rtl").and_then(Value::as_bool).unwrap_or(false);
            Some(doc_look::html::part_html(content, rtl, document_rtl, p.get("lang").and_then(Value::as_str)))
        })
        .collect()
}

/// What the PDF in the docx's look is made from: the core's proposed-look parts (the very ones the docx is made from) and the strings around them.
struct LookData {
    parts: Value,
    book: String,
    title1: String,
    title2: String,
    /// The page footer's text, counters marked (`None`: English, as always).
    footer: Option<String>,
    /// The footer's "Generated on ..." line as printed ([`generated_on_of`]).
    generated_on: Option<String>,
    /// The document's `<html lang>` ([`document_lang`], else the right-to-left label language); `None` for every document that is neither Simplified Chinese nor labelled in
    /// Arabic, Persian or Urdu.
    lang: Option<&'static str>,
    /// The label set is right to left ([`document_rtl_lang`]): `<html dir="rtl">`.
    rtl: bool,
    /// The languages the notice names (the findings file says so).
    empty_verse_langs: Vec<(String, String)>,
}

impl<C: Catalog, A: Acquirer, S: JobStore> Handler for DocPipeline<C, A, S> {
    async fn run(&self, ctx: JobCtx) -> Result<String, JobError> {
        let started = Instant::now();
        let kind = ctx.kind.clone();
        ctx.progress(Progress::ReceivingRequest).await;
        let raw: Value = serde_json::from_str(&ctx.payload).map_err(|e| JobError::permanent("invalid_request", e.to_string()))?;
        let mut p = prepare_with_findings(&self.cfg.labeler, self.cfg.findings, &raw).map_err(|v| JobError::permanent("invalid_request", v.iter().map(|x| x.message.clone()).collect::<Vec<_>>().join("; ")))?;
        p.xref_links = self.cfg.xref_links;
        let key = p.key.clone();
        metrics::observe_request_weight(&*self.store, &kind, p.valid.resources.len() as u64).await;
        let doc_path = self.cfg.dirs.path_for(&kind, &key);
        let is_docx = kind == KIND_DOCX;
        let want_pdf = !is_docx && p.valid.generate_pdf && self.cfg.pdf.is_some();
        let main_fresh = self.cfg.dirs.fresh(&kind, &key, self.cfg.fresh_for).await;
        let pdf_fresh = !want_pdf || self.cfg.dirs.fresh("pdf", &key, self.cfg.fresh_for).await;
        if main_fresh && pdf_fresh {
            info!(request_id = %ctx.request_id, task_id = %ctx.task_id, key = %key, kind = %kind, "cache hit: a fresh document exists");
            metrics::incr(&*self.store, "doc_cache_hits_total", &[("kind", "document")]).await;
            let attach = if is_docx { Some((doc_path.clone(), DOCX_MIME)) } else if want_pdf { Some((self.cfg.dirs.pdf_path(&key), PDF_MIME)) } else { None };
            if let Some((path, mime)) = attach {
                self.send_email(&ctx, &p, &path, mime).await?;
            }
            return Ok(key);
        }
        if let Some(free) = self.cfg.dirs.free_bytes() {
            if free < self.cfg.limits.min_free_bytes {
                return Err(JobError::transient("disk_space_low", format!("{} MB free on the output filesystem, {} MB required", free / 1_048_576, self.cfg.limits.min_free_bytes / 1_048_576)));
            }
        }
        tokio::fs::create_dir_all(&self.cfg.dirs.output).await.map_err(|e| JobError::transient("output_io", e.to_string()))?;
        let removed = self.cfg.dirs.remove_stale_attempts(&ctx.task_id, ctx.attempt);
        if removed > 0 {
            info!(request_id = %ctx.request_id, task_id = %ctx.task_id, removed, "removed scratch directories of earlier attempts");
        }
        let scratch = self.cfg.dirs.new_scratch(&ctx.task_id, ctx.attempt)?;
        if !main_fresh {
            self.build_main(&ctx, &p, &kind, &doc_path, &scratch.path, started).await?;
        }
        let mut attach: Option<(PathBuf, &'static str)> = if is_docx { Some((doc_path.clone(), DOCX_MIME)) } else { None };
        if want_pdf {
            let look = if self.cfg.pdf_look == "docx" { Some(self.pdf_look_parts(&ctx, &p, &scratch.path).await?) } else { None };
            let notices = look.as_ref().map(|l| verse_notice_findings(&l.empty_verse_langs)).unwrap_or_default();
            let pdf = self.convert_pdf(&ctx, &key, &doc_path, look, &scratch.path, p.valid.options.use_prince).await?;
            self.replace_findings(&key, "no_verse_text_notice", notices).await;
            attach = Some((pdf, PDF_MIME));
        }
        if let Some((path, mime)) = attach {
            self.send_email(&ctx, &p, &path, mime).await?;
        }
        Ok(key)
    }
}


#[cfg(test)]
mod header_name_tests {
    use super::*;
    use doc_model::model::BookCode;
    use doc_model::names::{NameProvider, ProvidedName};
    use doc_request::request::{ResourceKind, ResourceRequest};

    /// Knows `ceb` Luke only ("Lucas"); answers in English (a fallback) for anything else.
    struct Fake;
    impl NameProvider for Fake {
        fn national_name(&self, lang: &str, book: BookCode) -> Option<ProvidedName> {
            if lang == "ceb" && book.as_str() == "luk" {
                Some(ProvidedName { text: "Lucas".into(), locale: "ceb".into(), is_fallback: false })
            } else {
                Some(ProvidedName { text: "Luke".into(), locale: "en".into(), is_fallback: true })
            }
        }
        fn chapter_count(&self, _book: BookCode) -> Option<u32> {
            None
        }
    }

    fn req(lang: &str, rt: &str, kind: ResourceKind, book: &str) -> ResourceRequest {
        ResourceRequest { lang_code: lang.into(), resource_type: rt.into(), kind, book: BookCode::parse(book).unwrap() }
    }

    #[test]
    fn every_single_resource_type_of_a_language_gets_the_localized_name() {
        for (rt, kind) in [("tn", ResourceKind::Tn), ("tn-condensed", ResourceKind::Tnc), ("tq", ResourceKind::Tq), ("bc", ResourceKind::Bc), ("tw", ResourceKind::Tw)] {
            let names = header_book_names(&[req("ceb", rt, kind, "luk")], Vec::new(), &Fake);
            assert_eq!(names, vec![("ceb".to_string(), "luk".to_string(), "Lucas".to_string())], "{rt}");
        }
    }

    #[test]
    fn english_and_unknown_languages_keep_the_english_name_and_usfm_names_win() {
        let res = [req("en", "tn", ResourceKind::Tn, "luk"), req("zzz", "tn", ResourceKind::Tn, "luk"), req("ceb", "ulb", ResourceKind::Usfm, "luk")];
        let usfm = vec![("ceb".to_string(), "luk".to_string(), "Ang Lucas".to_string())];
        let names = header_book_names(&res, usfm, &Fake);
        assert!(names.contains(&("en".to_string(), "luk".to_string(), "Luke".to_string())));
        assert!(names.contains(&("zzz".to_string(), "luk".to_string(), "Luke".to_string())));
        assert!(names.contains(&("ceb".to_string(), "luk".to_string(), "Ang Lucas".to_string())));
    }

    #[test]
    fn a_usfm_book_that_only_has_the_english_name_takes_kitchens() {
        let usfm = vec![("ceb".to_string(), "luk".to_string(), "Luke".to_string())];
        let names = header_book_names(&[req("ceb", "ulb", ResourceKind::Usfm, "luk")], usfm, &Fake);
        assert_eq!(names, vec![("ceb".to_string(), "luk".to_string(), "Lucas".to_string())]);
    }

    /// The Song of Songs: the name a language with no name of its own gets is kitchen's (canon's) English one, `Song of Songs`; a USFM name written
    /// `Song of Solomon` (the older English name, a canon alias) is still the English one, so kitchen's name takes its place.
    #[test]
    fn the_song_of_songs_falls_back_to_canons_name_and_song_of_solomon_still_reads_as_english() {
        let none = HashSet::new();
        let (names, fell) = header_book_names_with(&[req("zzz", "tn", ResourceKind::Tn, "sng")], Vec::new(), &none, &Fake);
        assert_eq!(names, vec![("zzz".to_string(), "sng".to_string(), "Song of Songs".to_string())]);
        assert_eq!(fell, vec![("zzz".to_string(), "sng".to_string())]);
        for written in ["Song of Songs", "Song of Solomon"] {
            let usfm = vec![("ceb".to_string(), "sng".to_string(), written.to_string())];
            let (names, _) = header_book_names_with(&[req("ceb", "ulb", ResourceKind::Usfm, "sng")], usfm, &none, &Fake);
            assert_eq!(names[0].2, "Song of Songs", "{written}: Fake gives the English fallback, so the English spelling is replaced by it, not kept");
        }
        let usfm = vec![("ceb".to_string(), "sng".to_string(), "Awit ng mga Awit".to_string())];
        let (names, _) = header_book_names_with(&[req("ceb", "ulb", ResourceKind::Usfm, "sng")], usfm, &none, &Fake);
        assert_eq!(names[0].2, "Awit ng mga Awit");
        // the heading skip rule and the own-names list: a name that is either English spelling is not the language's own
        let dto = Dto { lang_code: "ceb".into(), lang_name: String::new(), resource_type: "tn".into(), resource_type_name: String::new(), book_code: "SNG".into(), lang_direction: Default::default(), dir: "ceb_tn".into() };
        for (written, kept) in [("Song of Songs", false), ("Song of Solomon", false), ("Awit ng mga Awit", true)] {
            let book_names = vec![("ceb".to_string(), "sng".to_string(), written.to_string())];
            assert_eq!(heading_names_for(std::slice::from_ref(&dto), &book_names).len(), usize::from(kept), "{written}");
            assert_eq!(own_names_for(std::slice::from_ref(&dto), &book_names, &Fake).contains_key(&("ceb".to_string(), "sng".to_string())), kept, "{written}");
        }
    }

    /// A language other than English whose book name is the English one because nothing names it raises one finding per language and book; a name from the language's scripture,
    /// from the shared names list, or an English request raises none (captain, 2026-12-08). The name chosen is the same in every case.
    #[test]
    fn the_english_name_fallback_is_reported_once_per_language_and_book() {
        let none = HashSet::new();
        // a language with no names anywhere and two resources that do not name the book: one pair, the English name
        let res = [req("zzz", "tn", ResourceKind::Tn, "luk"), req("zzz", "tq", ResourceKind::Tq, "luk"), req("zzz", "tw", ResourceKind::Tw, "luk")];
        let (names, fell) = header_book_names_with(&res, Vec::new(), &none, &Fake);
        assert_eq!(names, vec![("zzz".to_string(), "luk".to_string(), "Luke".to_string())]);
        assert_eq!(fell, vec![("zzz".to_string(), "luk".to_string())]);
        let f = name_fallback_findings(&fell);
        assert_eq!(f.len(), 1);
        assert_eq!((f[0]["code"].as_str(), f[0]["severity"].as_str(), f[0]["lang"].as_str(), f[0]["book"].as_str()), (Some("name_fell_back_to_english"), Some("warning"), Some("zzz"), Some("luk")));
        // kitchen has the name: none; English: none; a second language and a second book are their own pairs
        let (_, fell) = header_book_names_with(&[req("ceb", "tn", ResourceKind::Tn, "luk"), req("en", "tn", ResourceKind::Tn, "luk"), req("en-US", "tn", ResourceKind::Tn, "luk")], Vec::new(), &none, &Fake);
        assert!(fell.is_empty(), "{fell:?}");
        let (_, fell) = header_book_names_with(&[req("zzz", "tn", ResourceKind::Tn, "luk"), req("yyy", "tn", ResourceKind::Tn, "luk"), req("zzz", "tn", ResourceKind::Tn, "jhn")], Vec::new(), &none, &Fake);
        assert_eq!(fell.len(), 3);
    }

    #[test]
    fn the_english_name_fallback_is_not_reported_when_the_language_names_the_book() {
        let none = HashSet::new();
        // the language's USFM named it (the notes of the same language beside it do not matter)
        let usfm = vec![("zzz".to_string(), "luk".to_string(), "Lukas".to_string())];
        let (names, fell) = header_book_names_with(&[req("zzz", "ulb", ResourceKind::Usfm, "luk"), req("zzz", "tn", ResourceKind::Tn, "luk")], usfm, &none, &Fake);
        assert_eq!(names, vec![("zzz".to_string(), "luk".to_string(), "Lukas".to_string())]);
        assert!(fell.is_empty());
        // a USFM whose name is the English one because the language writes it so: its own, not a fallback
        let usfm = vec![("zzz".to_string(), "luk".to_string(), "Luke".to_string())];
        let (_, fell) = header_book_names_with(&[req("zzz", "ulb", ResourceKind::Usfm, "luk")], usfm, &none, &Fake);
        assert!(fell.is_empty());
        // a USFM whose repository gave no name (entered English): kitchen names it (none), nothing names it (reported)
        let unnamed: HashSet<(String, String)> = [("zzz".to_string(), "luk".to_string()), ("ceb".to_string(), "luk".to_string())].into_iter().collect();
        let usfm = vec![("zzz".to_string(), "luk".to_string(), "Luke".to_string()), ("ceb".to_string(), "luk".to_string(), "Luke".to_string())];
        let (names, fell) = header_book_names_with(&[req("zzz", "ulb", ResourceKind::Usfm, "luk"), req("ceb", "ulb", ResourceKind::Usfm, "luk")], usfm, &unnamed, &Fake);
        assert_eq!(fell, vec![("zzz".to_string(), "luk".to_string())]);
        assert!(names.contains(&("ceb".to_string(), "luk".to_string(), "Lucas".to_string())));
    }

    /// The title page of a request with no scripture names the book as the header does; English and an unknown language stay English.
    #[test]
    fn the_title_page_of_a_request_with_no_scripture_names_the_localized_book() {
        use crate::titles::{title_page_strings, TitleDto};
        let dto = |lang: &str, name: &str| TitleDto { lang_code: lang.into(), lang_name: name.into(), localized_lang_name: name.into(), resource_type_name: "Translation Notes".into(), book_code: "luk".into() };
        let res = [req("ceb", "tn", ResourceKind::Tn, "luk"), req("en", "tn", ResourceKind::Tn, "luk"), req("zzz", "tn", ResourceKind::Tn, "luk")];
        let names = header_book_names(&res, Vec::new(), &Fake);
        let (one, two) = title_page_strings(&[dto("ceb", "Cebuano"), dto("en", "English")], &names);
        assert_eq!(one, "Cebuano (Cebuano): Translation Notes for Lucas");
        assert_eq!(two, "English (English): Translation Notes for Luke");
        let (unknown, _) = title_page_strings(&[dto("zzz", "Zzz")], &names);
        assert_eq!(unknown, "Zzz (Zzz): Translation Notes for Luke");
    }
}
