//! The numbering of each Bible a STET or Passages document reads, and the findings about it (slice A of the versification adoption, captain 2026-12-11: **detect and flag**).
//!
//! Which verses a Bible numbers, and where its chapters end, differs between traditions: the English ULB ends Acts 19 at 40 and 2 Corinthians at 13, every other real Bible at
//! 41 and 14; the French `f10` has 14 verses in 3 John and 17 in Revelation 12. The manifests say nothing true about it (`versification: ufw` on all of them), so kitchen's
//! `canon` **sniffs** the Bible's own verses ([`doc_scheme::sniff`]), and `doc-scheme`'s small table covers the Bibles the sniff cannot decide (a single book, a New Testament alone).
//!
//! **Nothing here changes a cell.** The three codes below are findings in the document's findings file; the only other use of a Bible's scheme is Passages' cross-chapter range,
//! which ends a chapter at the Bible's own last verse (the flag `scheme_verse_counts`).
//!
//! * `scheme_undetermined`: the Bible's numbering could not be established with certainty (the sniff only leans, or decides nothing, and the table has no entry). `warning` when no
//!   scheme is known at all, `info` when the sniff leans to one. Chapter lengths then come from that scheme, or from `eng`.
//! * `schemes_differ`: two Bibles of one document follow different schemes. `info`: the real pairs differ in 3 units of the whole Bible (Acts 19:41, 2 Corinthians 13:12-14) and a
//!   warning on every English-to-anything document would be noise; the finding lists the units.
//! * `scheme_dissent`: passages where the Bible numbers its verses like no other tradition the sniff's winner would explain (the French 3 John and Revelation 12). `info`.
//!
//! The words are English, as every finding's; the page has its own plain-language messages per code (`common_finding_scheme_*`).

use std::collections::HashMap;
use std::sync::Arc;

use doc_books::BOOKS;
use doc_lookup::booklist;
use doc_lookup::locator::RepoRef;
use doc_lookup::reader::{RepoReader, Workspace};
use doc_scheme::{differing_units, resolve, BibleFacts, Confidence, PairUnit, SchemeId, Standing, VerseRef};
use serde_json::{json, Value};

use crate::model::JobError;
use crate::pipeline::{find_usfm, UsfmFound};

/// The repositories one Bible is read from: a language's resource of one type. A whole-Bible repository is one; a Writer Bible is one per book.
pub struct BibleRepos {
    pub lang: String,
    pub resource_type: String,
    /// `(repository, its reader, the books the job asked of it)`: the books matter for a Writer repository, whose single book cannot be told from a file name.
    pub repos: Vec<(RepoRef, Arc<dyn RepoReader>, Vec<String>)>,
}

/// What a handler keeps of each language's acquisition to sniff its Bible afterwards: the `(language, book, repository)` entries and the readers by segment.
pub type Sources = HashMap<String, (Vec<(String, String, RepoRef)>, HashMap<String, Arc<dyn RepoReader>>)>;

/// The books the job asked of each repository of a language, from its `wanted` list: `(lang, book, repository)` entries and the readers by segment.
pub fn bible_repos(lang: &str, resource_type: &str, wanted: &[(String, String, RepoRef)], readers: &HashMap<String, Arc<dyn RepoReader>>) -> BibleRepos {
    let mut repos: Vec<(RepoRef, Arc<dyn RepoReader>, Vec<String>)> = Vec::new();
    for (l, book, repo) in wanted.iter().filter(|(l, ..)| l == lang) {
        let _ = l;
        let Some(reader) = readers.get(&repo.segment) else { continue };
        match repos.iter_mut().find(|(r, ..)| r.segment == repo.segment) {
            Some((_, _, books)) => {
                if !books.contains(book) {
                    books.push(book.clone());
                }
            }
            None => repos.push((repo.clone(), reader.clone(), vec![book.clone()])),
        }
    }
    BibleRepos { lang: lang.to_string(), resource_type: resource_type.to_string(), repos }
}

/// The text of a book as the jobs parse it (the Writer chunks stitched, `\cl` and characters XML cannot hold removed), or `None` when it is not there.
fn book_text(ws: &Workspace, reader: &dyn RepoReader, segment: &str, book: &str) -> Result<Option<String>, JobError> {
    let text = match find_usfm(ws, reader, segment, book)? {
        UsfmFound::None => return Ok(None),
        UsfmFound::Single(path) => match ws.read(&path) {
            Ok(Some(s)) => s,
            Ok(None) => return Ok(None),
            Err(e) => return Err(JobError::permanent("usfm_unreadable", format!("{path}: {e}"))),
        },
        UsfmFound::Writer(files) => doc_canon::stitch::stitch_writer_book(&files, book, ""),
    };
    let text = doc_lookup::pytext::remove_xml_incompatible_chars(&text);
    Ok(Some(doc_canon::chapter_labels::remove_chapter_labels(&text)))
}

/// The facts of every book the repositories hold. A repository of `.usfm` files is read whole (the Bible's other books are what let the sniff vote: the books a job asks for are
/// often a handful); a Writer repository holds the one book the job asked of it.
pub fn bible_facts(bible: &BibleRepos) -> Result<BibleFacts, JobError> {
    let mut facts = BibleFacts::new();
    for (repo, reader, asked) in &bible.repos {
        let ws = Workspace::new(vec![(repo.segment.clone(), reader.clone())]);
        let files = booklist::find_usfm_files(&ws, &repo.segment);
        if files.first().is_some_and(|f| f.ends_with(".usfm")) {
            for path in &files {
                let text = match ws.read(path) {
                    Ok(Some(s)) => s,
                    Ok(None) => continue,
                    Err(e) => return Err(JobError::permanent("usfm_unreadable", format!("{path}: {e}"))),
                };
                let text = doc_canon::chapter_labels::remove_chapter_labels(&doc_lookup::pytext::remove_xml_incompatible_chars(&text));
                let model = doc_usfm::usfm::parse_book(&text);
                if model.book.trim().len() == 3 {
                    facts.add_book(&model);
                }
            }
        } else {
            for book in asked {
                if let Some(text) = book_text(&ws, reader.as_ref(), &repo.segment, book)? {
                    facts.add_book(&doc_usfm::usfm::parse_book(&text));
                }
            }
        }
    }
    Ok(facts)
}

/// [`standing`] on a blocking thread: a whole Bible is parsed, which takes seconds in a debug build and a good part of one in a release build, and must not hold an async worker.
pub async fn standing_blocking(bible: BibleRepos) -> Result<(Standing, BibleFacts), JobError> {
    tokio::task::spawn_blocking(move || standing(&bible)).await.map_err(|e| JobError::transient("scheme_sniff_failed", e.to_string()))?
}

/// What is known of one Bible's numbering: its facts, sniffed, and the table's word.
pub fn standing(bible: &BibleRepos) -> Result<(Standing, BibleFacts), JobError> {
    let facts = bible_facts(bible)?;
    Ok((resolve(&bible.lang, &bible.resource_type, &facts), facts))
}

fn english_name(code: &str) -> String {
    BOOKS.iter().find(|(c, ..)| *c == code).map_or_else(|| code.to_ascii_uppercase(), |(_, n, _)| (*n).to_string())
}

/// `Acts 19:40, 41` / `2 Corinthians 13:12, 13`: verses of one chapter share the chapter; a unit with no verse on a side reads `no verse`.
fn verses_text(vs: &[VerseRef]) -> String {
    if vs.is_empty() {
        return "no verse".to_string();
    }
    let mut out = String::new();
    let mut last: Option<(&str, u16)> = None;
    for v in vs {
        if last == Some((v.book.as_str(), v.chapter)) {
            out.push_str(&format!(", {}", v.verse));
        } else {
            if !out.is_empty() {
                out.push_str("; ");
            }
            out.push_str(&format!("{} {}:{}", english_name(&v.book), v.chapter, v.verse));
        }
        last = Some((v.book.as_str(), v.chapter));
    }
    out
}

fn unit_text(u: &PairUnit) -> String {
    format!("{} = {}", verses_text(&u.here), verses_text(&u.there))
}

/// The units of the books both Bibles have that their two schemes number differently (a verse that moves, merges, splits or has no counterpart).
pub fn differing_units_of(a: (&Standing, &BibleFacts), b: (&Standing, &BibleFacts)) -> Vec<PairUnit> {
    let (Some(sa), Some(sb)) = (a.0.scheme, b.0.scheme) else { return Vec::new() };
    if sa == sb {
        return Vec::new();
    }
    let in_b = b.1.books();
    a.1.books().into_iter().filter(|book| in_b.contains(book)).flat_map(|book| differing_units(sa, sb, &book)).collect()
}

fn votes_of(s: &Standing, scheme: SchemeId) -> (u32, u32) {
    s.sniff.votes_of(scheme).map_or((0, 0), |v| (v.agree, v.disagree))
}

/// One Bible's findings: `scheme_undetermined` when its numbering is not settled, `scheme_dissent` when the winner disagrees with passages of it.
pub fn bible_findings(s: &Standing) -> Vec<Value> {
    let mut out = Vec::new();
    if !s.is_settled() {
        let books = s.books.to_string();
        let voted = s.sniff.voted.to_string();
        let (severity, message) = match s.scheme {
            // the sniff leans to a scheme: a note
            Some(scheme) => {
                let (agree, disagree) = votes_of(s, scheme);
                let (agree, disagree) = (agree.to_string(), disagree.to_string());
                ("info", doc_l10n::fmt("finding_scheme_leaning", &[("lang", s.lang.as_str().into()), ("resource", s.resource_type.as_str().into()), ("scheme", scheme.name().into()), ("books", books.as_str().into()), ("voted", voted.as_str().into()), ("agree", agree.as_str().into()), ("disagree", disagree.as_str().into())]))
            }
            // no scheme at all: the chapter lengths come from `eng` as a stand-in, and the reader is told
            None => ("warning", doc_l10n::fmt("finding_scheme_undetermined", &[("lang", s.lang.as_str().into()), ("resource", s.resource_type.as_str().into()), ("scheme", SchemeId::fallback().name().into()), ("books", books.as_str().into()), ("voted", voted.as_str().into())])),
        };
        let mut f = json!({"code": "scheme_undetermined", "severity": severity, "message": message, "lang": s.lang, "resource": s.resource_type});
        if let Value::Object(m) = &mut f {
            m.insert("confidence".into(), json!(s.sniff.confidence.name()));
            m.insert("scheme".into(), json!(s.scheme.map(SchemeId::name)));
            m.insert("books".into(), json!(s.books));
            m.insert("voted".into(), json!(s.sniff.voted));
        }
        out.push(f);
    }
    // the passages the sniff's winner disagrees with (only when the winner is the scheme the Bible is read as: a declared scheme that differs from the sniff says nothing of them)
    if !s.sniff.dissent.is_empty() && s.sniff.best.is_some() && s.sniff.best == s.scheme {
        let passages: Vec<String> = s.sniff.dissent.iter().map(|d| d.rule.clone()).collect();
        let scheme = s.scheme.map_or("", SchemeId::name);
        let message = doc_l10n::fmt("finding_scheme_dissent", &[("lang", s.lang.as_str().into()), ("resource", s.resource_type.as_str().into()), ("scheme", scheme.into()), ("passages", passages.join(", ").as_str().into())]);
        let mut f = json!({"code": "scheme_dissent", "severity": "info", "message": message, "lang": s.lang, "resource": s.resource_type});
        if let Value::Object(m) = &mut f {
            m.insert("scheme".into(), json!(scheme));
            m.insert("passages".into(), json!(passages));
            m.insert("count".into(), json!(passages.len()));
            m.insert("examples".into(), json!(passages));
        }
        out.push(f);
    }
    out
}

/// `schemes_differ` for two Bibles of one document: none when either scheme is unknown or they are the same.
pub fn pair_findings(a: (&Standing, &BibleFacts), b: (&Standing, &BibleFacts)) -> Vec<Value> {
    let units = differing_units_of(a, b);
    let (Some(sa), Some(sb)) = (a.0.scheme, b.0.scheme) else { return Vec::new() };
    // two different schemes that number the books both Bibles have alike say nothing to the reader
    if sa == sb || units.is_empty() {
        return Vec::new();
    }
    let examples: Vec<String> = units.iter().take(10).map(unit_text).collect();
    let message = doc_l10n::fmt(
        "finding_schemes_differ",
        &[
            ("lang", a.0.lang.as_str().into()),
            ("resource", a.0.resource_type.as_str().into()),
            ("scheme", sa.name().into()),
            ("other_lang", b.0.lang.as_str().into()),
            ("other_resource", b.0.resource_type.as_str().into()),
            ("other_scheme", sb.name().into()),
            ("units", units.len().to_string().as_str().into()),
            ("examples", examples.join("; ").as_str().into()),
        ],
    );
    let mut f = json!({"code": "schemes_differ", "severity": "info", "message": message, "lang": a.0.lang, "resource": a.0.resource_type});
    if let Value::Object(m) = &mut f {
        m.insert("scheme".into(), json!(sa.name()));
        m.insert("other_lang".into(), json!(b.0.lang));
        m.insert("other_resource".into(), json!(b.0.resource_type));
        m.insert("other_scheme".into(), json!(sb.name()));
        m.insert("count".into(), json!(units.len()));
        m.insert("examples".into(), json!(examples));
    }
    vec![f]
}

/// All the findings of a document's Bibles, in order: each Bible's own, then the pair's. `bibles` is the document's languages in column order (STET: source, target;
/// Passages: first, second); a language with no Bible is simply not in the list.
pub fn findings(bibles: &[(Standing, BibleFacts)]) -> Vec<Value> {
    let mut out: Vec<Value> = bibles.iter().flat_map(|(s, _)| bible_findings(s)).collect();
    for (i, a) in bibles.iter().enumerate() {
        for b in &bibles[i + 1..] {
            out.extend(pair_findings((&a.0, &a.1), (&b.0, &b.1)));
        }
    }
    out
}

/// Whether the sniff of a Bible was decided: for a test and the log line.
pub fn is_decided(s: &Standing) -> bool {
    s.sniff.confidence == Confidence::Decided
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Bible that numbers every chapter of every book as `scheme` does (50 characters a verse).
    fn bible_numbered_as(scheme: &str, only: Option<&str>) -> BibleFacts {
        let scheme = SchemeId::parse(scheme).unwrap();
        let mut facts = BibleFacts::new();
        for (code, ..) in BOOKS.iter() {
            if only.is_some_and(|o| o != *code) {
                continue;
            }
            let code = code.to_string();
            for chapter in 1..=u32::from(scheme.chapters(&code).unwrap_or(0)) {
                for v in 1..=scheme.last_verse(&code, chapter).unwrap_or(0) {
                    facts.add_verse(&code, chapter as u16, v, v, None, 50);
                }
            }
        }
        facts
    }

    fn standing_of(lang: &str, rt: &str, facts: &BibleFacts) -> (Standing, BibleFacts) {
        (resolve(lang, rt, facts), facts.clone())
    }

    #[test]
    fn two_whole_bibles_of_the_two_english_schemes_differ_in_three_units_and_the_finding_says_where() {
        let a = standing_of("zz", "one", &bible_numbered_as("ulb", None));
        let b = standing_of("yy", "two", &bible_numbered_as("eng", None));
        assert_eq!(a.0.scheme.map(SchemeId::name), Some("ulb"), "{:?}", a.0.sniff.confidence);
        assert_eq!(b.0.scheme.map(SchemeId::name), Some("eng"));
        let fs = findings(&[a, b]);
        assert_eq!(fs.len(), 1, "{fs:?}");
        let f = &fs[0];
        assert_eq!((f["code"].as_str(), f["severity"].as_str(), f["count"].as_u64()), (Some("schemes_differ"), Some("info"), Some(3)));
        let msg = f["message"].as_str().unwrap();
        assert!(msg.contains("Acts 19") && msg.contains("2 Corinthians 13"), "{msg}");
        assert!(msg.contains("No verse is moved or changed"), "{msg}");
        // no Bible version name in a message (a rule of the findings' wording)
        for name in ["ayt", "tbi", "nav", "blv", "bpb", "f10", "cuv"] {
            assert!(!msg.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w.eq_ignore_ascii_case(name)), "{name} in {msg}");
        }
    }

    #[test]
    fn the_same_scheme_or_no_difference_in_the_books_they_share_is_no_finding() {
        let a = standing_of("zz", "one", &bible_numbered_as("eng", None));
        let b = standing_of("yy", "two", &bible_numbered_as("eng", None));
        assert!(pair_findings((&a.0, &a.1), (&b.0, &b.1)).is_empty());
        // Genesis alone cannot tell the schemes apart, and a pair of different schemes that number Genesis alike has nothing to say
        let g1 = standing_of("zz", "one", &bible_numbered_as("ulb", Some("gen")));
        let g2 = standing_of("yy", "two", &bible_numbered_as("eng", Some("gen")));
        let fs = pair_findings((&g1.0, &g1.1), (&g2.0, &g2.1));
        assert!(fs.is_empty(), "{fs:?}");
    }

    #[test]
    fn a_bible_with_no_known_scheme_is_a_warning_and_names_the_stand_in() {
        let nothing = standing_of("zz", "none", &BibleFacts::new());
        let fs = bible_findings(&nothing.0);
        assert_eq!(fs.len(), 1);
        assert_eq!((fs[0]["code"].as_str(), fs[0]["severity"].as_str()), (Some("scheme_undetermined"), Some("warning")));
        assert!(fs[0]["scheme"].is_null());
        let msg = fs[0]["message"].as_str().unwrap();
        assert!(msg.contains("could not be determined") && msg.contains("eng"), "{msg}");
    }

    #[test]
    fn a_decided_bible_has_no_finding_of_its_own() {
        let whole = standing_of("zz", "one", &bible_numbered_as("eng", None));
        assert!(whole.0.is_settled() && is_decided(&whole.0));
        assert!(bible_findings(&whole.0).is_empty());
    }
}
