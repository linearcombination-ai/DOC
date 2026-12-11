//! The declared schemes (`data/declared.tsv`) and the one rule that combines them with the sniff.
//!
//! **Where a Bible's scheme comes from** (captain, 2026-12-11): kitchen's sniff on the whole Bible, plus a small table we maintain for the repositories that cannot be sniffed (a
//! single book, a New Testament alone: Abu's Writer repositories). The manifests are no source: all seven real repositories say `versification: ufw`, six of which number like
//! `eng`. The table is keyed by the **resource** (language plus Bible type), not by language: the French `f10` and `ulb` Bibles of one language number differently.
//!
//! The file is tab separated, one entry per line, `#` starts a comment line:
//!
//! ```text
//! lang <TAB> resource_type <TAB> scheme <TAB> basis <TAB> evidence
//! ```
//!
//! * `lang`, `resource_type`: lower case, as the catalog writes them (`es-419`, `ulb`, `f10`, `reg`); one entry per pair.
//! * `scheme`: one of canon's built-in names (`org eng lxx vul rsc rso ulb`).
//! * `basis`: `sniffed-evidence` (the sniff of the whole real repository decided it, and the evidence line names the repository, its commit and the votes) or `declared` (a person who
//!   knows the Bible says so; the evidence line says who and how). **No entry is a guess**: an entry that has neither is not added.
//! * `evidence`: free text without a tab or a newline.

use std::sync::LazyLock;

use crate::facts::{sniff, BibleFacts, Confidence, Sniffed};
use crate::SchemeId;

const TABLE: &str = include_str!("../data/declared.tsv");

/// Why an entry of the table is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclaredBasis {
    /// The sniff of the whole real repository decided it.
    SniffedEvidence,
    /// Someone who knows the Bible declared it.
    Declared,
}

impl DeclaredBasis {
    pub fn name(self) -> &'static str {
        match self {
            DeclaredBasis::SniffedEvidence => "sniffed-evidence",
            DeclaredBasis::Declared => "declared",
        }
    }
}

/// One entry of the table.
#[derive(Clone, Debug)]
pub struct Declared {
    pub lang: String,
    pub resource_type: String,
    pub scheme: SchemeId,
    pub basis: DeclaredBasis,
    pub evidence: String,
}

/// Parse the table; the error names the line. Public so a test (and a reviewer's tool) can check a candidate file.
pub fn parse_table(text: &str) -> Result<Vec<Declared>, String> {
    let mut out: Vec<Declared> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line_no = n + 1;
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let [lang, resource_type, scheme, basis, evidence] = cols.as_slice() else {
            return Err(format!("line {line_no}: {} columns, expected 5 (lang, resource_type, scheme, basis, evidence)", cols.len()));
        };
        for (label, value) in [("lang", lang), ("resource_type", resource_type)] {
            if value.is_empty() || *value != value.to_ascii_lowercase() || value.contains(char::is_whitespace) {
                return Err(format!("line {line_no}: {label} `{value}` must be lower case, not empty, without spaces"));
            }
        }
        let scheme = SchemeId::parse(scheme).ok_or_else(|| format!("line {line_no}: `{scheme}` is not a scheme of canon"))?;
        let basis = match *basis {
            "sniffed-evidence" => DeclaredBasis::SniffedEvidence,
            "declared" => DeclaredBasis::Declared,
            other => return Err(format!("line {line_no}: basis `{other}` is neither `sniffed-evidence` nor `declared`")),
        };
        if evidence.trim().is_empty() {
            return Err(format!("line {line_no}: an entry needs its evidence"));
        }
        if out.iter().any(|d| d.lang == *lang && d.resource_type == *resource_type) {
            return Err(format!("line {line_no}: `{lang}` `{resource_type}` is declared twice"));
        }
        out.push(Declared { lang: (*lang).to_string(), resource_type: (*resource_type).to_string(), scheme, basis, evidence: (*evidence).to_string() });
    }
    Ok(out)
}

static ENTRIES: LazyLock<Vec<Declared>> = LazyLock::new(|| parse_table(TABLE).unwrap_or_default());

/// Every entry of the shipped table.
pub fn declared_entries() -> &'static [Declared] {
    &ENTRIES
}

/// The table's entry for a resource (language and Bible type, any case).
pub fn declared(lang: &str, resource_type: &str) -> Option<&'static Declared> {
    let (lang, resource_type) = (lang.trim().to_ascii_lowercase(), resource_type.trim().to_ascii_lowercase());
    ENTRIES.iter().find(|d| d.lang == lang && d.resource_type == resource_type)
}

/// Where the scheme of a resource came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basis {
    /// The sniff decided it (`Decided`) or leans to it (`Leaning`, not settled).
    Sniffed(Confidence),
    /// The table says so.
    Declared(DeclaredBasis),
    /// Neither: the sniff was undetermined and the table has no entry.
    None,
}

/// What is known of the numbering of one Bible (a resource: language plus type), and how.
#[derive(Clone, Debug)]
pub struct Standing {
    pub lang: String,
    pub resource_type: String,
    /// The scheme the Bible follows, if one is known: the sniff's when it is `Decided`, else the table's, else the sniff's when it `Leaning`; `None` when nothing says.
    pub scheme: Option<SchemeId>,
    pub basis: Basis,
    /// The sniff of the Bible's facts, always kept (its dissent and unmatched passages are findings whatever decided the scheme).
    pub sniff: Sniffed,
    /// The table's entry for the resource, if any.
    pub declared: Option<&'static Declared>,
    /// The table has an entry and the sniff is `Decided` on another scheme: the sniff wins; this says the table needs a look.
    pub declared_disagrees: bool,
    pub books: usize,
    pub verses: usize,
}

impl Standing {
    /// A scheme is settled when the sniff decided it or the table declares it: only then may a later slice apply a mapping.
    pub fn is_settled(&self) -> bool {
        matches!(self.basis, Basis::Sniffed(Confidence::Decided) | Basis::Declared(_))
    }

    /// The scheme the verse counts of this Bible are read from: its own when known, else `eng` (the numbering most of the real Bibles follow; the finding says it is a stand-in).
    pub fn scheme_for_counts(&self) -> SchemeId {
        self.scheme.unwrap_or_else(SchemeId::fallback)
    }
}

/// The scheme of a resource from its facts and the table, by one rule: a `Decided` sniff wins (and says when the table disagrees); else the table; else a `Leaning` sniff (not
/// settled); else nothing.
pub fn resolve(lang: &str, resource_type: &str, facts: &BibleFacts) -> Standing {
    let sniffed = sniff(facts);
    let entry = declared(lang, resource_type);
    let (scheme, basis) = match (sniffed.confidence, sniffed.best, entry) {
        (Confidence::Decided, Some(best), _) => (Some(best), Basis::Sniffed(Confidence::Decided)),
        (_, _, Some(d)) => (Some(d.scheme), Basis::Declared(d.basis)),
        (Confidence::Leaning, Some(best), None) => (Some(best), Basis::Sniffed(Confidence::Leaning)),
        _ => (None, Basis::None),
    };
    let declared_disagrees = matches!((sniffed.confidence, sniffed.best, entry), (Confidence::Decided, Some(best), Some(d)) if d.scheme != best);
    Standing {
        lang: lang.trim().to_ascii_lowercase(),
        resource_type: resource_type.trim().to_ascii_lowercase(),
        scheme,
        basis,
        sniff: sniffed,
        declared: entry,
        declared_disagrees,
        books: facts.book_count(),
        verses: facts.verse_count(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_table_parses_and_every_entry_is_evidenced() {
        let entries = parse_table(TABLE).unwrap_or_else(|e| panic!("{e}"));
        assert!(!entries.is_empty());
        assert_eq!(entries.len(), declared_entries().len(), "the lazily read table is the parsed one");
        for e in &entries {
            assert!(e.evidence.len() > 20, "{} {}: the evidence is a sentence naming the repository and the votes", e.lang, e.resource_type);
        }
    }

    #[test]
    fn a_bad_table_is_refused_with_its_line() {
        assert!(parse_table("en\tulb\tulb\tsniffed-evidence\tevidence here\n").is_ok());
        assert!(parse_table("# a comment\n\nen\tulb\tulb\tsniffed-evidence\tevidence here\n").is_ok());
        for (bad, why) in [
            ("en\tulb\tulb\tsniffed-evidence\n", "columns"),
            ("en\tulb\tufw\tdeclared\tfrom the manifest\n", "not a scheme"),
            ("en\tulb\tulb\tguess\tevidence\n", "basis"),
            ("En\tulb\tulb\tdeclared\tevidence\n", "lower case"),
            ("en\tulb\tulb\tdeclared\t \n", "evidence"),
            ("en\tulb\tulb\tdeclared\ta\nen\tulb\teng\tdeclared\tb\n", "twice"),
        ] {
            let err = parse_table(bad).err().unwrap_or_default();
            assert!(err.contains(why), "{bad:?}: {err}");
            assert!(err.starts_with("line "), "{err}");
        }
    }

    #[test]
    fn the_table_is_keyed_by_resource_not_by_language() {
        // the French Bibles of one language: `f10` is declared, `ulb` is another resource of the language
        assert!(declared("fr", "f10").is_some());
        assert!(declared("FR", " F10 ").is_some());
        assert!(declared("fr", "ulb").is_none());
        assert!(declared("fr", "").is_none());
    }

    #[test]
    fn a_decided_sniff_wins_over_the_table_and_a_missing_one_falls_back_to_it() {
        let nothing = BibleFacts::new();
        let s = resolve("en", "ulb", &nothing);
        assert_eq!(s.basis, Basis::Declared(DeclaredBasis::SniffedEvidence));
        assert_eq!(s.scheme.map(SchemeId::name), Some("ulb"));
        assert!(s.is_settled());
        let s = resolve("zzz", "unknown", &nothing);
        assert_eq!(s.basis, Basis::None);
        assert!(s.scheme.is_none());
        assert!(!s.is_settled());
        assert_eq!(s.scheme_for_counts().name(), "eng");
    }
}
