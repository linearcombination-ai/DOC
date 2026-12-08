//! `resource_types(lang, book_codes)` (`resource_lookup.py:~330-415`): which resource types a
//! language offers for the requested books, sorted by display name.

use std::collections::{HashMap, HashSet};

use doc_contract::wire::ResourceTypeEntry;
use doc_contract::{Finding, FindingCode, Mode, Severity};
use crate::verse_text::has_verse_text;

use crate::booklist::{find_usfm_files, is_usfm_type};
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

/// What reading a USFM repository's files for verse text found. Only `Text` and `NoText` (and `NotUsfm`) are kept in a cache: an `Unchecked` is retried next time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Probe {
    /// At least one verse with text.
    Text,
    /// Every file read: no verse has text (bare `\v` markers, `\id` and `\c` only).
    NoText,
    /// The files are not `.usfm` (the old Writer `.txt` layout, which needs stitching before it has verses): not judged, so the type stays offered, as in DOC.
    NotUsfm,
    /// A file could not be read, or the bound was reached: not judged, so the type stays offered, as in DOC. The text says why.
    Unchecked(String),
}

/// The deliberate difference from DOC (`restypes::get_resource_types` offers a USFM type when `find_usfm_files` finds files; see platform-rs/docs and the report
/// `doc-rs-offer-list-no-empty`): with a check, a USFM type is offered only if some cloned file of it has a verse with text.
#[derive(Clone, Debug)]
pub struct TextCheck {
    /// The most files read for one repository (a repository that has text stops at its first file with text; one that has none is read whole).
    pub max_files: usize,
    /// The most bytes read for one repository.
    pub max_bytes: usize,
    /// Probes already made, by repository directory name (the caller keys them by the cloned revision).
    pub known: HashMap<String, Probe>,
}

impl Default for TextCheck {
    fn default() -> Self {
        // a whole Bible is 66 files and a few MB; the bound is far above that and only stops a repository that is not USFM text at all
        TextCheck { max_files: 400, max_bytes: 64 * 1024 * 1024, known: HashMap::new() }
    }
}

/// The result of [`get_resource_types_checked`].
#[derive(Debug, Default)]
pub struct Checked {
    pub outcome: Outcome<Vec<ResourceTypeEntry>>,
    /// Repositories (directory names) whose USFM type was left out because no file has verse text.
    pub hidden: Vec<String>,
    /// Probes made in this call (not the `known` ones), for the caller's cache.
    pub probed: Vec<(String, Probe)>,
    pub files_read: usize,
    pub bytes_read: usize,
}

/// Reads the `.usfm` files of `dir` in order and stops at the first verse with text.
fn probe_repo(ws: &Workspace, files: &[String], check: &TextCheck, files_read: &mut usize, bytes_read: &mut usize) -> Probe {
    if files.iter().any(|f| !f.ends_with(".usfm")) {
        return Probe::NotUsfm;
    }
    let (mut n, mut bytes) = (0usize, 0usize);
    for f in files {
        if n >= check.max_files || bytes >= check.max_bytes {
            return Probe::Unchecked(format!("bound reached after {n} files and {bytes} bytes without finding verse text"));
        }
        let text = match ws.read(f) {
            Ok(Some(t)) => t,
            Ok(None) => return Probe::Unchecked(format!("{f}: file vanished")),
            Err(e) => return Probe::Unchecked(format!("{f}: {e}")),
        };
        n += 1;
        bytes += text.len();
        *files_read += 1;
        *bytes_read += text.len();
        let text = crate::pytext::remove_xml_incompatible_chars(&text);
        if has_verse_text(&text) {
            return Probe::Text;
        }
    }
    Probe::NoText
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
    let mut probed: Vec<(String, Probe)> = Vec::new();
    let (mut files_read, mut bytes_read) = (0usize, 0usize);
    for repo in repos {
        let rt = repo.resource_type.as_str();
        if rt.is_empty() {
            continue;
        }
        let mut have_assets = false;
        if matches!(rt, "tq" | "tn" | "tn-condensed") || rt == "bc" {
            match ws.scandir(&repo.segment) {
                Some(entries) => {
                    have_assets = entries.iter().any(|(name, is_dir)| {
                        if !*is_dir || name.starts_with('.') {
                            return false;
                        }
                        if rt == "bc" {
                            is_bc_asset_dir(name) && name.split('-').nth(1).is_some_and(|b| book_codes.iter().any(|c| *c == b.to_lowercase()))
                        } else {
                            book_codes.iter().any(|c| *c == name.to_lowercase())
                        }
                    });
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
            if have_assets {
                if let Some(check) = check {
                    let probe = match check.known.get(&repo.segment).or_else(|| probed.iter().find(|(s, _)| *s == repo.segment).map(|(_, p)| p)) {
                        Some(p) => p.clone(),
                        None => {
                            let p = probe_repo(ws, &files, check, &mut files_read, &mut bytes_read);
                            probed.push((repo.segment.clone(), p.clone()));
                            p
                        }
                    };
                    match probe {
                        Probe::NoText => {
                            have_assets = false;
                            hidden.push(repo.segment.clone());
                        }
                        Probe::Unchecked(why) => findings.push(
                            Finding::new(FindingCode::RepoUnreadable, Severity::Warning, format!("{rt} stays offered: its files could not be checked for verse text ({why})"))
                                .lang(&repo.language.ietf_code)
                                .repo(&repo.url),
                        ),
                        Probe::Text | Probe::NotUsfm => {}
                    }
                }
            }
        }
        if have_assets || rt == "tw" {
            out.push(ResourceTypeEntry(rt.to_string(), type_name(rt).to_string()));
        }
    }
    // unique_tuples (first kept) then a stable sort by display name
    let mut seen: HashSet<(String, String)> = HashSet::new();
    out.retain(|e| seen.insert((e.0.clone(), e.1.clone())));
    out.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(Checked { outcome: Outcome { value: out, findings }, hidden, probed, files_read, bytes_read })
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
}
