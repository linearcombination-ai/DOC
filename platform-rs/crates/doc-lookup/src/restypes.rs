//! `resource_types(lang, book_codes)` (`resource_lookup.py:~330-415`): which resource types a
//! language offers for the requested books, sorted by display name.

use std::collections::{HashMap, HashSet};

use doc_contract::wire::ResourceTypeEntry;
use doc_contract::{Finding, FindingCode, Mode, Severity};
use doc_model::tree::{path_name, path_stem};
use crate::verse_text::has_verse_text;

use crate::booklist::{english_name, find_usfm_files, is_usfm_type};
use crate::locator::RepoRef;
use crate::pytext::is_py_space;
use crate::reader::Workspace;
use crate::tables_gen::BOOK_NAMES;
use crate::{Abort, Outcome};

/// `book_codes_str.split(",")`, with `all` as the first code meaning every book.
pub fn split_book_codes(book_codes_str: &str) -> Vec<String> {
    let codes: Vec<String> = book_codes_str.split(',').map(str::to_string).collect();
    if codes.first().is_some_and(|c| c == "all") {
        return BOOK_NAMES.iter().map(|(c, _)| (*c).to_string()).collect();
    }
    codes
}

/// `^\d{2,}-[0-9a-z]{3}$` (`re.search`; `\d` is any Unicode decimal digit).
fn is_bc_asset_dir(name: &str) -> bool {
    let name = name.strip_suffix('\n').unwrap_or(name);
    let Some((digits, tail)) = name.split_once('-') else {
        return false;
    };
    let tail_ok = tail.chars().count() == 3 && tail.chars().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase());
    digits.chars().count() >= 2 && digits.chars().all(|c| c.is_numeric() && !is_py_space(c)) && tail_ok
}

fn type_name(code: &str) -> &'static str {
    doc_l10n::resource_type_name(code).unwrap_or("")
}

/// What reading a repository's files for text found. Only `Text` and `NoText` (and `NotUsfm`) are kept in a cache: an `Unchecked` is retried next time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Probe {
    /// At least one verse with text (a USFM probe), or at least one file that is not blank (a notes, questions, commentary or Translation Words probe).
    Text,
    /// Every file read: no verse has text (bare `\v` markers, `\id` and `\c` only), or every file is blank.
    NoText,
    /// The files are not `.usfm` (the old Writer `.txt` layout, which needs stitching before it has verses): not judged, so the type stays offered, as in DOC.
    NotUsfm,
    /// A file could not be read, or the bound was reached: not judged, so the type stays offered, as in DOC. The text says why.
    Unchecked(String),
}

/// What a probe looked at, inside one cloned repository (the key of a remembered [`Probe`] next to the repository's directory name).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    /// All the USFM files of the repository (the language-wide check: the first verse with text in any book decides).
    Repo,
    /// The USFM files of one book (a lowercase book code); `?` stands for the files whose name does not say which book they hold.
    Book(String),
    /// One directory of a Translation Notes, Questions, Notes Condensed or Bible Commentary repository (the directory's name).
    Dir(String),
    /// The entries of a Translation Words repository.
    Entries,
}

/// A probe's key: the repository's directory name and what was looked at.
pub type ProbeKey = (String, Scope);

/// The deliberate difference from DOC (`restypes::get_resource_types` offers a USFM type when `find_usfm_files` finds files; see platform-rs/docs and the reports
/// `doc-rs-offer-list-no-empty` and `doc-rs-offer-list-book-aware`): with a check, a USFM type is offered only if some cloned file of it has a verse with text.
///
/// With `by_books` (the wizard asks for it) the check follows the books the person chose: a type is offered only if it has real text for at least one of the chosen
/// books (a USFM type: a verse with text in a file of a chosen book; Notes, Questions, Notes Condensed and Commentary: a chosen book's directory that holds a file that
/// is not blank; Translation Words, which has no book: an entry that is not blank). What cannot be judged (a file that cannot be read, the old `.txt` layout, a
/// repository that was not cloned, the bound) leaves the type offered: a deliberate fail-open, named in [`Checked::kept`].
#[derive(Clone, Debug)]
pub struct TextCheck {
    /// The most files read for one probe (a probe stops at its first file with text; one that finds none reads them all).
    pub max_files: usize,
    /// The most bytes read for one probe.
    pub max_bytes: usize,
    /// Judge by the chosen books (`book_codes` of the call) instead of the language as a whole; also looks into Notes, Questions, Commentary and Translation Words.
    pub by_books: bool,
    /// Probes already made, by repository directory name and scope (the caller keys them by the cloned revision).
    pub known: HashMap<ProbeKey, Probe>,
}

impl Default for TextCheck {
    fn default() -> Self {
        // a whole Bible is 66 files and a few MB; the bound is far above that and only stops a repository that is not USFM text at all
        TextCheck { max_files: 400, max_bytes: 64 * 1024 * 1024, by_books: false, known: HashMap::new() }
    }
}

/// The result of [`get_resource_types_checked`].
#[derive(Debug, Default)]
pub struct Checked {
    pub outcome: Outcome<Vec<ResourceTypeEntry>>,
    /// Repositories (directory names) whose type was left out because no file has text (for the chosen books, when the check is by books).
    pub hidden: Vec<String>,
    /// Repositories (directory name, why) whose type stays offered although it could not be judged.
    pub kept: Vec<(String, String)>,
    /// Probes made in this call (not the `known` ones), for the caller's cache.
    pub probed: Vec<(ProbeKey, Probe)>,
    pub files_read: usize,
    pub bytes_read: usize,
}

/// What a probe looks for in a file.
#[derive(Clone, Copy)]
enum Look {
    /// A verse with text.
    Verses,
    /// Anything but white space.
    NotBlank,
}

/// Makes and remembers the probes of one call.
struct Prober<'a> {
    ws: &'a Workspace,
    check: &'a TextCheck,
    probed: Vec<(ProbeKey, Probe)>,
    files_read: usize,
    bytes_read: usize,
}

impl Prober<'_> {
    /// The probe of `(segment, scope)`: a known one, one made earlier in this call, or one made now by reading `files` in order, stopping at the first with text.
    fn probe(&mut self, segment: &str, scope: Scope, files: &[String], look: Look) -> Probe {
        let key = (segment.to_string(), scope);
        if let Some(p) = self.check.known.get(&key).or_else(|| self.probed.iter().find(|(k, _)| *k == key).map(|(_, p)| p)) {
            return p.clone();
        }
        let p = self.read(files, look);
        self.probed.push((key, p.clone()));
        p
    }

    fn read(&mut self, files: &[String], look: Look) -> Probe {
        let (mut n, mut bytes) = (0usize, 0usize);
        for f in files {
            if n >= self.check.max_files || bytes >= self.check.max_bytes {
                return Probe::Unchecked(format!("bound reached after {n} files and {bytes} bytes without finding text"));
            }
            let text = match self.ws.read(f) {
                Ok(Some(t)) => t,
                Ok(None) => return Probe::Unchecked(format!("{f}: file vanished")),
                Err(e) => return Probe::Unchecked(format!("{f}: {e}")),
            };
            n += 1;
            bytes += text.len();
            self.files_read += 1;
            self.bytes_read += text.len();
            let found = match look {
                Look::Verses => has_verse_text(&crate::pytext::remove_xml_incompatible_chars(&text)),
                Look::NotBlank => !crate::pytext::py_strip(&text).is_empty(),
            };
            if found {
                return Probe::Text;
            }
        }
        Probe::NoText
    }
}

const OLD_LAYOUT: &str = "the files are not .usfm (old layout): not judged";

/// What the probes of one repository say about its type.
enum Verdict {
    Offer,
    Hide,
    /// Not judged: offered, and the text says why; the flag is set when a read failed or the bound was reached (a finding), not when the layout or the clone made it unjudgeable.
    Keep(String, bool),
}

/// Folds the probes of one repository: any text offers the type; else anything not judged keeps it; else it is hidden.
fn verdict_of(probes: &[Probe]) -> Verdict {
    if probes.contains(&Probe::Text) {
        return Verdict::Offer;
    }
    for p in probes {
        match p {
            Probe::NotUsfm => return Verdict::Keep(OLD_LAYOUT.to_string(), false),
            Probe::Unchecked(why) => return Verdict::Keep(why.clone(), true),
            Probe::Text | Probe::NoText => {}
        }
    }
    Verdict::Hide
}

/// The book a file of a whole-Bible USFM repository holds, from its name (`41-MAT.usfm` is `mat`), as the book list reads it.
fn book_of_file(file: &str) -> Option<String> {
    path_stem(file).to_lowercase().split('-').nth(1).map(str::to_string)
}

/// The book a per-book repository (`gu_luk_text_reg`) holds, from its name, as the book list reads it (`components[1]`).
fn book_of_repo(repo: &RepoRef) -> Option<String> {
    let comps = &repo.components;
    if comps.len() > 2 && english_name(&comps[1]).is_some() {
        Some(comps[1].clone())
    } else {
        None
    }
}

/// A USFM repository judged by the chosen books: one probe per chosen book that has files here (a probe reads that book's files and stops at the first verse with text),
/// plus one for the files whose name does not say their book (they count for every chosen book); the repository stops at the first probe with text.
fn judge_usfm_by_books(prober: &mut Prober, repo: &RepoRef, files: &[String], chosen: &[String]) -> Verdict {
    let per_book = book_of_repo(repo);
    // a per-book repository is for one book, whatever its layout: when that book is not chosen it has nothing for the person (no file is read)
    if per_book.as_ref().is_some_and(|book| !chosen.contains(book)) {
        return Verdict::Hide;
    }
    if files.iter().any(|f| !f.ends_with(".usfm")) {
        return Verdict::Keep(OLD_LAYOUT.to_string(), false);
    }
    let mut probes: Vec<Probe> = Vec::new();
    let mut units: Vec<(Scope, Vec<String>)> = Vec::new();
    match per_book {
        Some(book) => units.push((Scope::Book(book), files.to_vec())),
        None => {
            let mut seen: HashSet<&String> = HashSet::new();
            for book in chosen.iter().filter(|b| seen.insert(b)) {
                let of_book: Vec<String> = files.iter().filter(|f| book_of_file(f).as_deref() == Some(book.as_str())).cloned().collect();
                if !of_book.is_empty() {
                    units.push((Scope::Book(book.clone()), of_book));
                }
            }
            let unnamed: Vec<String> = files.iter().filter(|f| book_of_file(f).is_none()).cloned().collect();
            if !unnamed.is_empty() {
                units.push((Scope::Book("?".to_string()), unnamed));
            }
        }
    }
    for (scope, fs) in units {
        let p = prober.probe(&repo.segment, scope, &fs, Look::Verses);
        if p == Probe::Text {
            return Verdict::Offer;
        }
        probes.push(p);
    }
    verdict_of(&probes)
}

/// Whether a file is one a person writes text in (so a look for blank files can read it). Images and other binary files in a commentary directory are not.
fn is_text_file(name: &str) -> bool {
    let lower = name.to_lowercase();
    [".md", ".txt", ".tsv", ".json", ".yaml", ".yml", ".html", ".usfm"].iter().any(|ext| lower.ends_with(ext))
}

/// Notes, Questions, Notes Condensed or Commentary: each directory of a chosen book must hold a file that is not blank.
fn judge_dirs(prober: &mut Prober, segment: &str, dirs: &[String]) -> Verdict {
    let all = prober.ws.repo_files(segment).unwrap_or_default();
    let mut probes: Vec<Probe> = Vec::new();
    for dir in dirs {
        let prefix = format!("{dir}/");
        let in_dir: Vec<&String> = all.iter().filter(|f| f.starts_with(&prefix) && !f.split('/').any(|c| c.starts_with('.'))).collect();
        let files: Vec<String> = in_dir.iter().filter(|f| is_text_file(path_name(f))).map(|f| format!("{segment}/{f}")).collect();
        let p = if files.is_empty() {
            // an empty directory holds nothing; a directory of files this check does not read (no text extension) is not judged
            if in_dir.is_empty() { Probe::NoText } else { Probe::Unchecked(format!("{dir}: no file with a text extension to read")) }
        } else {
            prober.probe(segment, Scope::Dir(dir.clone()), &files, Look::NotBlank)
        };
        if p == Probe::Text {
            return Verdict::Offer;
        }
        probes.push(p);
    }
    verdict_of(&probes)
}

/// Translation Words: language-wide by nature. Offered when the repository has an entry that is not blank: a `bible/kt/*.md`, `bible/names/*.md` or `bible/other/*.md`
/// file, the entries the Translation Words reader prints (`doc-md`, `readers.rs`). A repository that was not cloned cannot be judged and stays offered.
fn judge_words(prober: &mut Prober, segment: &str) -> Verdict {
    let Some(all) = prober.ws.repo_files(segment) else {
        return Verdict::Keep("the repository was not cloned: not judged".to_string(), false);
    };
    let is_entry = |f: &str| {
        let parts: Vec<&str> = f.split('/').collect();
        parts.len() == 3 && parts[0] == "bible" && matches!(parts[1], "kt" | "names" | "other") && parts[2].ends_with(".md")
    };
    let files: Vec<String> = all.iter().filter(|f| is_entry(f)).map(|f| format!("{segment}/{f}")).collect();
    match prober.probe(segment, Scope::Entries, &files, Look::NotBlank) {
        Probe::Text => Verdict::Offer,
        Probe::NoText => Verdict::Hide,
        Probe::NotUsfm => Verdict::Keep("not judged".to_string(), false),
        Probe::Unchecked(why) => Verdict::Keep(why, true),
    }
}

/// `get_resource_types(repo_clone_list, book_codes)`, exactly as DOC has it (no look at the verses).
pub fn get_resource_types(repos: &[RepoRef], book_codes: &[String], ws: &Workspace, mode: Mode) -> Result<Outcome<Vec<ResourceTypeEntry>>, Abort> {
    get_resource_types_checked(repos, book_codes, ws, mode, None).map(|c| c.outcome)
}

/// `get_resource_types` with the verse-text check of [`TextCheck`] (`None`: DOC's rule, nothing read).
pub fn get_resource_types_checked(repos: &[RepoRef], book_codes: &[String], ws: &Workspace, mode: Mode, check: Option<&TextCheck>) -> Result<Checked, Abort> {
    let mut out: Vec<ResourceTypeEntry> = Vec::new();
    let mut findings: Vec<Finding> = Vec::new();
    let mut hidden: Vec<String> = Vec::new();
    let mut kept: Vec<(String, String)> = Vec::new();
    let default_check = TextCheck::default();
    let mut prober = Prober { ws, check: check.unwrap_or(&default_check), probed: Vec::new(), files_read: 0, bytes_read: 0 };
    let by_books = check.is_some_and(|c| c.by_books);
    let chosen: Vec<String> = book_codes.iter().map(|c| c.to_lowercase()).collect();
    for repo in repos {
        let rt = repo.resource_type.as_str();
        if rt.is_empty() {
            continue;
        }
        let mut have_assets = false;
        // `None`: the check made no judgement (no check, or nothing to read)
        let mut verdict: Option<Verdict> = None;
        if matches!(rt, "tq" | "tn" | "tn-condensed") || rt == "bc" {
            match ws.scandir(&repo.segment) {
                Some(entries) => {
                    let matching: Vec<String> = entries
                        .iter()
                        .filter(|(name, is_dir)| {
                            if !*is_dir || name.starts_with('.') {
                                return false;
                            }
                            if rt == "bc" {
                                is_bc_asset_dir(name) && name.split('-').nth(1).is_some_and(|b| book_codes.iter().any(|c| *c == b.to_lowercase()))
                            } else {
                                book_codes.iter().any(|c| *c == name.to_lowercase())
                            }
                        })
                        .map(|(name, _)| name.clone())
                        .collect();
                    have_assets = !matching.is_empty();
                    if have_assets && by_books {
                        verdict = Some(judge_dirs(&mut prober, &repo.segment, &matching));
                    }
                }
                None => match mode {
                    #[cfg(feature = "python-parity")]
                    Mode::AsBuilt => return Err(Abort(format!("scandir {}: FileNotFoundError", repo.segment))),
                    Mode::Fixed => continue, // not fetched: reported by the acquirer
                },
            }
        } else if is_usfm_type(rt) {
            let files = find_usfm_files(ws, &repo.segment);
            have_assets = !files.is_empty();
            if have_assets && check.is_some() {
                verdict = Some(if by_books {
                    judge_usfm_by_books(&mut prober, repo, &files, &chosen)
                } else if files.iter().any(|f| !f.ends_with(".usfm")) {
                    Verdict::Keep(OLD_LAYOUT.to_string(), false)
                } else {
                    match prober.probe(&repo.segment, Scope::Repo, &files, Look::Verses) {
                        Probe::Text => Verdict::Offer,
                        Probe::NoText => Verdict::Hide,
                        Probe::NotUsfm => Verdict::Keep(OLD_LAYOUT.to_string(), false),
                        Probe::Unchecked(why) => Verdict::Keep(why, true),
                    }
                });
            }
        } else if rt == "tw" && by_books {
            have_assets = true;
            verdict = Some(judge_words(&mut prober, &repo.segment));
        }
        match verdict {
            Some(Verdict::Hide) => {
                have_assets = false;
                hidden.push(repo.segment.clone());
            }
            Some(Verdict::Keep(why, unreadable)) => {
                kept.push((repo.segment.clone(), why.clone()));
                // a read that failed or a bound that was reached is a finding (a repository that is only in the old layout, or not cloned, is not)
                if unreadable {
                    findings.push(
                        Finding::new(FindingCode::RepoUnreadable, Severity::Warning, format!("{rt} stays offered: its files could not be checked for text ({why})"))
                            .lang(&repo.language.ietf_code)
                            .repo(&repo.url),
                    );
                }
            }
            Some(Verdict::Offer) | None => {}
        }
        if have_assets || (rt == "tw" && !by_books) {
            out.push(ResourceTypeEntry(rt.to_string(), type_name(rt).to_string()));
        }
    }
    // unique_tuples (first kept) then a stable sort by display name
    let mut seen: HashSet<(String, String)> = HashSet::new();
    out.retain(|e| seen.insert((e.0.clone(), e.1.clone())));
    out.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(Checked { outcome: Outcome { value: out, findings }, hidden, kept, probed: prober.probed, files_read: prober.files_read, bytes_read: prober.bytes_read })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::{MemRepo, RepoReader};
    use std::sync::Arc;

    fn repo(segment: &str, rt: &str) -> RepoRef {
        RepoRef {
            url: format!("https://h/o/{segment}"),
            segment: segment.into(),
            resource_type: rt.into(),
            components: segment.split('_').map(str::to_string).collect(),
            language: crate::catalog::Language { english_name: "e".into(), ietf_code: "xx".into(), national_name: "n".into(), direction: "ltr".into() },
        }
    }

    #[test]
    fn types_sorted_by_name() {
        let tn: Arc<dyn RepoReader> = Arc::new(MemRepo::new().with("mat/01.md", "x"));
        let ulb: Arc<dyn RepoReader> = Arc::new(MemRepo::new().with("41-MAT.usfm", "x"));
        let tw: Arc<dyn RepoReader> = Arc::new(MemRepo::new());
        let ws = Workspace::new(vec![("xx_tn".into(), tn), ("xx_ulb".into(), ulb), ("xx_tw".into(), tw)]);
        let repos = vec![repo("xx_tn", "tn"), repo("xx_ulb", "ulb"), repo("xx_tw", "tw")];
        let out = get_resource_types(&repos, &["mat".to_string()], &ws, Mode::AsBuilt).unwrap();
        let names: Vec<&str> = out.value.iter().map(|e| e.1.as_str()).collect();
        assert_eq!(names, vec!["Translation Notes", "Translation Words", "Unlocked Literal Bible"]);
        assert!(is_bc_asset_dir("01-mat") && !is_bc_asset_dir("1-mat") && !is_bc_asset_dir("01-MAT"));
    }

    const BARE: &str = "\\id GEN\n\\h Gen\n\\c 1\n\\s1 Heading\n\\p\n\\v 1\n\\v 2\n\\c 2\n\\p\n\\v 1\n";
    const WITH_TEXT: &str = "\\id GEN\n\\c 1\n\\p\n\\v 1 In the beginning\n\\v 2 and the earth\n";

    fn names(c: &Checked) -> Vec<String> {
        c.outcome.value.iter().map(|e| e.0.clone()).collect()
    }

    /// The deliberate difference from DOC: a language (gu) with a ULB whose files hold bare markers and a per-book Regular with text offers Regular only. DOC's own
    /// function (`get_resource_types`, no check) offers both.
    #[test]
    fn a_ulb_without_verse_text_is_not_offered_and_a_regular_with_text_is() {
        let ulb: Arc<dyn RepoReader> = Arc::new(MemRepo::new().with("01-GEN.usfm", BARE).with("02-EXO.usfm", BARE));
        let reg: Arc<dyn RepoReader> = Arc::new(MemRepo::new().with("01-GEN.usfm", WITH_TEXT));
        let ws = Workspace::new(vec![("gu_ulb".into(), ulb), ("gu_gen_reg".into(), reg)]);
        let repos = vec![repo("gu_ulb", "ulb"), repo("gu_gen_reg", "reg")];
        let codes = vec!["gen".to_string()];
        let plain = get_resource_types(&repos, &codes, &ws, Mode::Fixed).unwrap();
        assert_eq!(plain.value.iter().map(|e| e.0.as_str()).collect::<Vec<_>>(), vec!["reg", "ulb"]);
        assert_eq!(plain.value.len(), 2, "DOC offers both");
        let checked = get_resource_types_checked(&repos, &codes, &ws, Mode::Fixed, Some(&TextCheck::default())).unwrap();
        assert_eq!(names(&checked), vec!["reg"]);
        assert_eq!(checked.hidden, vec!["gu_ulb"]);
        assert!(checked.outcome.findings.is_empty());
        // both ULB files were read (none has text), the Regular's single file stopped at its first verse with text
        assert_eq!(checked.files_read, 3);
    }

    #[test]
    fn a_ulb_with_text_is_unchanged_and_reading_stops_at_the_first_file_with_text() {
        let ulb: Arc<dyn RepoReader> = Arc::new(MemRepo::new().with("01-GEN.usfm", WITH_TEXT).with("02-EXO.usfm", BARE).with("03-LEV.usfm", BARE));
        let ws = Workspace::new(vec![("hi_ulb".into(), ulb)]);
        let repos = vec![repo("hi_ulb", "ulb")];
        let checked = get_resource_types_checked(&repos, &["gen".to_string()], &ws, Mode::AsBuilt, Some(&TextCheck::default())).unwrap();
        assert_eq!(names(&checked), vec!["ulb"]);
        assert!(checked.hidden.is_empty());
        assert_eq!(checked.files_read, 1);
        assert_eq!(checked.bytes_read, WITH_TEXT.len());
    }

    /// Per-book repositories: the type is offered when any of its repositories has text; non-USFM types are not looked into; a probe already known is not read again.
    #[test]
    fn a_type_is_offered_when_any_of_its_repositories_has_text_and_known_probes_are_not_read_again() {
        let empty: Arc<dyn RepoReader> = Arc::new(MemRepo::new().with("01-GEN.usfm", BARE));
        let full: Arc<dyn RepoReader> = Arc::new(MemRepo::new().with("02-EXO.usfm", WITH_TEXT));
        let tn: Arc<dyn RepoReader> = Arc::new(MemRepo::new().with("gen/01.md", "x"));
        let ws = Workspace::new(vec![("xx_gen_reg".into(), empty), ("xx_exo_reg".into(), full), ("xx_tn".into(), tn)]);
        let repos = vec![repo("xx_gen_reg", "reg"), repo("xx_exo_reg", "reg"), repo("xx_tn", "tn")];
        let codes = vec!["gen".to_string(), "exo".to_string()];
        let first = get_resource_types_checked(&repos, &codes, &ws, Mode::Fixed, Some(&TextCheck::default())).unwrap();
        assert_eq!(names(&first), vec!["reg", "tn"]);
        assert_eq!(first.hidden, vec!["xx_gen_reg"]);
        let mut check = TextCheck::default();
        check.known.extend(first.probed.iter().cloned());
        let again = get_resource_types_checked(&repos, &codes, &ws, Mode::Fixed, Some(&check)).unwrap();
        assert_eq!(names(&again), names(&first));
        assert_eq!((again.files_read, again.bytes_read), (0, 0));
    }

    /// Fail safe: a file that cannot be read, a bound that is reached and a `.txt` layout leave the type offered, as DOC has it; the first two say why in a finding.
    #[test]
    fn what_cannot_be_judged_stays_offered() {
        let bad: Arc<dyn RepoReader> = Arc::new(MemRepo::new().with_bytes("01-GEN.usfm", &[0xff, 0xfe, 0x41]));
        let big: Arc<dyn RepoReader> = Arc::new(MemRepo::new().with("01-GEN.usfm", BARE).with("02-EXO.usfm", BARE));
        let writer: Arc<dyn RepoReader> = Arc::new(MemRepo::new().with("01/01.txt", "words"));
        let ws = Workspace::new(vec![("a_ulb".into(), bad), ("b_ulb".into(), big), ("c_ulb".into(), writer)]);
        let codes = vec!["gen".to_string()];
        for (seg, findings) in [("a_ulb", 1), ("b_ulb", 1), ("c_ulb", 0)] {
            let mut check = TextCheck::default();
            if seg == "b_ulb" {
                check.max_files = 1;
            }
            let c = get_resource_types_checked(&[repo(seg, "ulb")], &codes, &ws, Mode::Fixed, Some(&check)).unwrap();
            assert_eq!(names(&c), vec!["ulb"], "{seg}");
            assert!(c.hidden.is_empty());
            assert_eq!(c.outcome.findings.len(), findings, "{seg}: {:?}", c.outcome.findings);
        }
    }

    // ---- the check by the chosen books (`TextCheck::by_books`): one test per case of the scout's table (report doc-rs-stet-passages-findings-scout, E.2) ----

    fn by_books() -> TextCheck {
        TextCheck { by_books: true, ..TextCheck::default() }
    }

    fn codes(list: &[&str]) -> Vec<String> {
        list.iter().map(|c| (*c).to_string()).collect()
    }

    fn mem(files: &[(&str, &str)]) -> Arc<dyn RepoReader> {
        Arc::new(files.iter().fold(MemRepo::new(), |m, (p, t)| m.with(p, t)))
    }

    /// Scout fixture 2: a ULB with text in Genesis only and bare Luke. The language-wide check (the old callers) offers it for Luke; by the chosen books it is not offered
    /// for Luke and is for Genesis or both.
    #[test]
    fn a_type_with_text_for_another_book_only_is_not_offered_for_the_chosen_book() {
        let ulb = mem(&[("01-GEN.usfm", WITH_TEXT), ("42-LUK.usfm", BARE)]);
        let ws = Workspace::new(vec![("xx_ulb".into(), ulb)]);
        let repos = vec![repo("xx_ulb", "ulb")];
        let wide = get_resource_types_checked(&repos, &codes(&["luk"]), &ws, Mode::Fixed, Some(&TextCheck::default())).unwrap();
        assert_eq!(names(&wide), vec!["ulb"], "no books asked: the language-wide offer is unchanged");
        let luk = get_resource_types_checked(&repos, &codes(&["luk"]), &ws, Mode::Fixed, Some(&by_books())).unwrap();
        assert!(names(&luk).is_empty());
        assert_eq!(luk.hidden, vec!["xx_ulb"]);
        assert!(luk.kept.is_empty() && luk.outcome.findings.is_empty());
        assert_eq!(luk.files_read, 1, "only the Luke file was read");
        for chosen in [vec!["gen"], vec!["luk", "gen"]] {
            let c = get_resource_types_checked(&repos, &codes(&chosen), &ws, Mode::Fixed, Some(&by_books())).unwrap();
            assert_eq!(names(&c), vec!["ulb"], "{chosen:?}");
            assert!(c.hidden.is_empty());
        }
        // a book the repository does not have at all
        let mat = get_resource_types_checked(&repos, &codes(&["mat"]), &ws, Mode::Fixed, Some(&by_books())).unwrap();
        assert!(names(&mat).is_empty());
        assert_eq!(mat.files_read, 0, "no file of the chosen book: nothing to read");
    }

    /// Scout fixture 3: per-book Regular repositories (`gu_luk_text_reg`): Genesis has text, Luke is bare. Luke chosen: not offered; Matthew (no repository): not offered; both: offered.
    #[test]
    fn per_book_repositories_are_judged_by_their_own_book() {
        let gen_ = mem(&[("01-GEN.usfm", WITH_TEXT)]);
        let luk = mem(&[("42-LUK.usfm", BARE)]);
        let ws = Workspace::new(vec![("gu_gen_text_reg".into(), gen_), ("gu_luk_text_reg".into(), luk)]);
        let repos = vec![repo("gu_gen_text_reg", "reg"), repo("gu_luk_text_reg", "reg")];
        let only_luk = get_resource_types_checked(&repos, &codes(&["luk"]), &ws, Mode::Fixed, Some(&by_books())).unwrap();
        assert!(names(&only_luk).is_empty());
        assert_eq!(only_luk.hidden, vec!["gu_gen_text_reg", "gu_luk_text_reg"]);
        let mat = get_resource_types_checked(&repos, &codes(&["mat"]), &ws, Mode::Fixed, Some(&by_books())).unwrap();
        assert!(names(&mat).is_empty());
        let both = get_resource_types_checked(&repos, &codes(&["luk", "gen"]), &ws, Mode::Fixed, Some(&by_books())).unwrap();
        assert_eq!(names(&both), vec!["reg"]);
        assert_eq!(both.hidden, vec!["gu_luk_text_reg"], "the Luke repository is bare, the Genesis one carries the type");
        // the language-wide check is what it was: Genesis has text, so Regular is offered for Luke too
        let wide = get_resource_types_checked(&repos, &codes(&["luk"]), &ws, Mode::Fixed, Some(&TextCheck::default())).unwrap();
        assert_eq!(names(&wide), vec!["reg"]);
    }

    /// The live gu shape: per-book Regular repositories in the old Writer layout (`NN/NN.txt`, no `.usfm`). The text cannot be judged, so the type stays offered for the book the repository
    /// is for (a deliberate fail-open, named in `kept`); for a book that has no repository of its own nothing is offered, because a per-book repository is for one book whatever its layout.
    #[test]
    fn per_book_writer_repositories_are_offered_only_for_their_own_book() {
        let luk = mem(&[("01/01.txt", "text"), ("front/title.txt", "Luke")]);
        let ws = Workspace::new(vec![("gu_luk_text_reg".into(), luk)]);
        let repos = vec![repo("gu_luk_text_reg", "reg")];
        let go = |chosen: &[&str]| get_resource_types_checked(&repos, &codes(chosen), &ws, Mode::Fixed, Some(&by_books())).unwrap();
        let luk = go(&["luk"]);
        assert_eq!(names(&luk), vec!["reg"]);
        assert_eq!(luk.kept.len(), 1);
        assert!(luk.outcome.findings.is_empty());
        let gen_ = go(&["gen"]);
        assert!(names(&gen_).is_empty());
        assert_eq!(gen_.hidden, vec!["gu_luk_text_reg"]);
        assert!(gen_.kept.is_empty());
        assert_eq!(gen_.files_read, 0);
        assert_eq!(names(&go(&["gen", "luk"])), vec!["reg"]);
    }

    /// A file whose name does not say its book counts for every chosen book (the check leans to offering), and a bare one still hides the type.
    #[test]
    fn a_file_without_a_book_in_its_name_counts_for_the_chosen_books() {
        let named = Workspace::new(vec![("xx_ulb".into(), mem(&[("whole.usfm", WITH_TEXT)]))]);
        let bare = Workspace::new(vec![("xx_ulb".into(), mem(&[("whole.usfm", BARE)]))]);
        let repos = vec![repo("xx_ulb", "ulb")];
        let c = get_resource_types_checked(&repos, &codes(&["luk"]), &named, Mode::Fixed, Some(&by_books())).unwrap();
        assert_eq!(names(&c), vec!["ulb"]);
        let c = get_resource_types_checked(&repos, &codes(&["luk"]), &bare, Mode::Fixed, Some(&by_books())).unwrap();
        assert!(names(&c).is_empty());
    }

    /// Scout fixture 4: Translation Words is language-wide. A cloned repository with no entry is not offered (whatever the books); one with an entry is, with any book; two rows (an empty
    /// one and one with entries) offer it once; the old callers (no books) still offer it always.
    #[test]
    fn translation_words_is_offered_only_when_the_language_has_entries() {
        let empty = mem(&[("README.md", "words"), ("LICENSE.md", "license"), ("manifest.yaml", "dublin_core: {}")]);
        let blank = mem(&[("bible/kt/god.md", "  \n\n")]);
        let full = mem(&[("bible/kt/god.md", "# God\n\nthe creator")]);
        let ws = Workspace::new(vec![("a_tw".into(), empty.clone()), ("b_tw".into(), blank), ("c_tw".into(), full)]);
        for (seg, offered) in [("a_tw", false), ("b_tw", false), ("c_tw", true)] {
            for chosen in [vec!["luk"], vec!["gen", "mat"]] {
                let c = get_resource_types_checked(&[repo(seg, "tw")], &codes(&chosen), &ws, Mode::Fixed, Some(&by_books())).unwrap();
                assert_eq!(names(&c), if offered { vec!["tw"] } else { vec![] }, "{seg} {chosen:?}");
                assert_eq!(c.hidden.is_empty(), offered, "{seg}");
            }
            let wide = get_resource_types_checked(&[repo(seg, "tw")], &codes(&["luk"]), &ws, Mode::Fixed, Some(&TextCheck::default())).unwrap();
            assert_eq!(names(&wide), vec!["tw"], "{seg}: without books tw is always offered, as before");
        }
        let two = get_resource_types_checked(&[repo("a_tw", "tw"), repo("c_tw", "tw")], &codes(&["luk"]), &ws, Mode::Fixed, Some(&by_books())).unwrap();
        assert_eq!(names(&two), vec!["tw"]);
        assert_eq!(two.hidden, vec!["a_tw"]);
    }

    /// Scout fixture 6: a Translation Notes directory whose only file is empty (or white space) is empty. The directory counts when one file of a chosen book has text; the notes
    /// of another book do not count; the old callers (no books) still offer a directory.
    #[test]
    fn a_notes_directory_with_empty_files_counts_as_empty() {
        let tn = mem(&[("luk/01/01.md", ""), ("luk/01/02.md", " \n"), ("mat/01/01.md", "a note"), ("gen/01/01.md", "")]);
        let ws = Workspace::new(vec![("xx_tn".into(), tn.clone()), ("xx_tq".into(), tn)]);
        for rt in ["tn", "tq"] {
            let seg = format!("xx_{rt}");
            let go = |chosen: &[&str], check: &TextCheck| get_resource_types_checked(&[repo(&seg, rt)], &codes(chosen), &ws, Mode::Fixed, Some(check)).unwrap();
            let luk = go(&["luk"], &by_books());
            assert!(names(&luk).is_empty(), "{rt}: Luke's notes are all empty");
            assert_eq!(luk.hidden, vec![seg.clone()]);
            assert_eq!(luk.files_read, 2);
            assert_eq!(names(&go(&["mat"], &by_books())), vec![rt]);
            assert_eq!(names(&go(&["luk", "mat"], &by_books())), vec![rt], "Matthew has a note");
            assert!(names(&go(&["gen"], &by_books())).is_empty());
            assert!(names(&go(&["exo"], &by_books())).is_empty(), "no directory for the book");
            assert_eq!(names(&go(&["luk"], &TextCheck::default())), vec![rt], "no books asked: a directory is enough, as before");
        }
    }

    /// Commentary (`bc`) directories are `NN-bk`: judged the same way, and images in them are not read.
    #[test]
    fn a_commentary_directory_is_judged_by_its_text_files() {
        let bc = mem(&[("42-luk/intro.md", ""), ("42-luk/pic.png", "binary"), ("41-mat/intro.md", "commentary")]);
        let ws = Workspace::new(vec![("xx_bc".into(), bc)]);
        let go = |chosen: &[&str]| get_resource_types_checked(&[repo("xx_bc", "bc")], &codes(chosen), &ws, Mode::Fixed, Some(&by_books())).unwrap();
        assert!(names(&go(&["luk"])).is_empty());
        assert_eq!(names(&go(&["mat"])), vec!["bc"]);
    }

    /// Scout fixture 7/8 and the clone cases: what cannot be judged is offered (a deliberate fail-open), and `kept` says why: an undecodable file, the bound, the old layout, notes in
    /// a file this check does not read, a Translation Words repository that was not cloned. A read that failed is also a finding; the layout and the clone are not.
    #[test]
    fn what_cannot_be_judged_by_the_chosen_books_stays_offered_and_says_why() {
        let bad_ulb: Arc<dyn RepoReader> = Arc::new(MemRepo::new().with_bytes("42-LUK.usfm", &[0xff, 0xfe, 0x41]));
        let old = mem(&[("01/01.txt", "words")]);
        let bad_tn: Arc<dyn RepoReader> = Arc::new(MemRepo::new().with_bytes("luk/01/01.md", &[0xff, 0xfe, 0x41]));
        let odd_tn = mem(&[("luk/notes.dat", "x")]);
        let ws = Workspace::new(vec![("a_ulb".into(), bad_ulb), ("b_ulb".into(), old), ("c_tn".into(), bad_tn), ("d_tn".into(), odd_tn)]);
        let chosen = codes(&["luk"]);
        let cases: [(&str, &str, bool); 5] = [("a_ulb", "ulb", true), ("b_ulb", "ulb", false), ("c_tn", "tn", true), ("d_tn", "tn", true), ("e_tw", "tw", false)];
        for (seg, rt, finding) in cases {
            let c = get_resource_types_checked(&[repo(seg, rt)], &chosen, &ws, Mode::Fixed, Some(&by_books())).unwrap();
            assert_eq!(names(&c), vec![rt], "{seg}");
            assert!(c.hidden.is_empty(), "{seg}");
            assert_eq!(c.kept.len(), 1, "{seg}: {:?}", c.kept);
            assert_eq!(c.kept[0].0, seg);
            assert!(!c.kept[0].1.is_empty());
            assert_eq!(c.outcome.findings.len(), usize::from(finding), "{seg}: {:?}", c.outcome.findings);
        }
        // the bound: two bare files, one allowed
        let big = Workspace::new(vec![("b_ulb".into(), mem(&[("42-LUK.usfm", BARE), ("42-LUK-2.usfm", BARE)]))]);
        let mut check = by_books();
        check.max_files = 1;
        let c = get_resource_types_checked(&[repo("b_ulb", "ulb")], &chosen, &big, Mode::Fixed, Some(&check)).unwrap();
        assert_eq!(names(&c), vec!["ulb"]);
        assert!(c.kept[0].1.starts_with("bound reached"));
        assert_eq!(c.outcome.findings.len(), 1);
    }

    /// The probes of the chosen books are remembered per (repository, book): a second call with them known reads nothing, and a different book is read once.
    #[test]
    fn known_probes_by_book_are_not_read_again() {
        let ulb = mem(&[("01-GEN.usfm", WITH_TEXT), ("42-LUK.usfm", BARE)]);
        let tn = mem(&[("gen/01/01.md", "note")]);
        let tw = mem(&[("bible/kt/god.md", "God")]);
        let ws = Workspace::new(vec![("xx_ulb".into(), ulb), ("xx_tn".into(), tn), ("xx_tw".into(), tw)]);
        let repos = vec![repo("xx_ulb", "ulb"), repo("xx_tn", "tn"), repo("xx_tw", "tw")];
        let first = get_resource_types_checked(&repos, &codes(&["gen", "luk"]), &ws, Mode::Fixed, Some(&by_books())).unwrap();
        assert_eq!(names(&first), vec!["tn", "tw", "ulb"]);
        assert_eq!(first.files_read, 3);
        let mut check = by_books();
        check.known.extend(first.probed.iter().cloned());
        let again = get_resource_types_checked(&repos, &codes(&["gen", "luk"]), &ws, Mode::Fixed, Some(&check)).unwrap();
        assert_eq!(names(&again), names(&first));
        assert_eq!((again.files_read, again.probed.len()), (0, 0));
        let other = get_resource_types_checked(&repos, &codes(&["luk"]), &ws, Mode::Fixed, Some(&check)).unwrap();
        assert_eq!(names(&other), vec!["tw"], "Luke is bare and has no notes; Translation Words is language-wide");
        assert_eq!(other.files_read, 1, "only Luke's file is read; the Words probe is known");
    }
}
