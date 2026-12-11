//! doc-scheme: versification for DOC, STET and Passages, on kitchen's `canon` (the captain's decision of 2026-12-11: one shared engine for the three apps).
//!
//! **This crate is the only place that names a kitchen versification type** (`canon::Scheme`, `Verse`, `Mapped`, `Paired`, `Inventory`, `Sniff`). What it gives the rest of the
//! platform is DOC's own plain data:
//!
//! * [`SchemeId`]: one of canon's seven schemes (`org`, `eng`, `lxx`, `vul`, `rsc`, `rso`, `ulb`), with its chapter counts and last verse of every chapter.
//! * [`VerseRef`] and [`Mapping`]: one verse and where another scheme has it (`Same`, `Moved`, `Merged`, `Split`, `Absent`). **Not applied to any cell in slice A**; exposed for the
//!   later mapping slice and for the golden tests that pin canon's answers to the kitchen tag.
//! * [`pair_units`]: the whole-book walk (`canon::pairs`) as a list of [`PairUnit`]s, for DOC's verse interleaving if it returns (a walk, not a lookup: it also finds the verses only the
//!   second Bible numbers).
//! * [`BibleFacts`] and [`sniff`]: the facts of a Bible's verses, read from the product's own parsed USFM ([`doc_usfm::usfm::UsfmModel`], stitched Writer books included), and canon's vote
//!   on which scheme they follow: [`Sniffed`] with its [`Confidence`], its dissent and its unmatched passages.
//! * [`declared`] and [`resolve`]: a small maintained table (`data/declared.tsv`) for the Bibles the sniff cannot decide (a single book, an New Testament alone), and the one rule that
//!   combines the two into a [`Standing`] for a resource (language plus Bible type, **not** language alone: the French `f10` and `ulb` Bibles number differently).
//!
//! Nothing here does I/O and nothing is applied to a document: the findings the handlers write from a [`Standing`] are in `doc-jobs`.

mod declared;
mod facts;

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

use canon::BookKey;

pub use declared::{declared, declared_entries, parse_table, resolve, Basis, Declared, DeclaredBasis, Standing};
pub use facts::{sniff, BibleFacts, Confidence, Dissent, SchemeVotes, Sniffed};

/// The kitchen tag the data of this crate was written and its goldens pinned against (the schemes' maps moved between tags: v0.1.24 had wrong ones).
pub const KITCHEN_TAG: &str = "v0.1.29";

/// One of canon's built-in numbering traditions. Compared and ordered by name.
#[derive(Clone, Copy)]
pub struct SchemeId(&'static canon::Scheme);

impl SchemeId {
    /// The scheme canon calls `name` (`org`, `eng`, `lxx`, `vul`, `rsc`, `rso`, `ulb`), exact.
    pub fn parse(name: &str) -> Option<SchemeId> {
        canon::scheme(name).map(SchemeId)
    }

    /// Every built-in scheme, in canon's order.
    pub fn all() -> Vec<SchemeId> {
        canon::schemes().iter().map(SchemeId).collect()
    }

    /// The English numbering (canon's `eng`): the one used for counts when a Bible's own scheme could not be established.
    pub fn fallback() -> SchemeId {
        // `eng` is built into canon; the expect-free form keeps the lints: a missing built-in scheme is a build of canon without its data
        SchemeId(canon::schemes().iter().find(|s| s.name() == "eng").unwrap_or(&canon::schemes()[0]))
    }

    pub fn name(self) -> &'static str {
        self.0.name()
    }

    /// The number of chapters of a book (lower case USFM code: `act`), or `None` for a book the scheme does not number.
    pub fn chapters(self, book: &str) -> Option<u16> {
        self.0.chapters(key(book)?)
    }

    /// The number of the last verse of a chapter.
    pub fn last_verse(self, book: &str, chapter: u32) -> Option<u16> {
        self.0.last_verse(key(book)?, u16::try_from(chapter).ok()?)
    }

    /// The last verse of every chapter of a book, chapter 1 first.
    pub fn verse_counts(self, book: &str) -> Option<Vec<u16>> {
        self.0.verse_counts(key(book)?).map(<[u16]>::to_vec)
    }

    /// The books the scheme numbers, lower case, in canon's order.
    pub fn books(self) -> Vec<String> {
        self.0.books().map(|b| b.to_string().to_ascii_lowercase()).collect()
    }

    fn canon(self) -> &'static canon::Scheme {
        self.0
    }
}

impl PartialEq for SchemeId {
    fn eq(&self, other: &SchemeId) -> bool {
        self.name() == other.name()
    }
}
impl Eq for SchemeId {}
impl Hash for SchemeId {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name().hash(state);
    }
}
impl PartialOrd for SchemeId {
    fn partial_cmp(&self, other: &SchemeId) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for SchemeId {
    fn cmp(&self, other: &SchemeId) -> Ordering {
        self.name().cmp(other.name())
    }
}
impl fmt::Debug for SchemeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SchemeId({})", self.name())
    }
}
impl fmt::Display for SchemeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

fn key(book: &str) -> Option<BookKey> {
    let upper = book.to_ascii_uppercase();
    let bytes: [u8; 3] = upper.as_bytes().try_into().ok()?;
    Some(BookKey::new(bytes))
}

/// One verse (or one part of one) in some scheme's numbering. `verse` 0 is the title slot of a Psalm. The book is DOC's lower case code (`act`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VerseRef {
    pub book: String,
    pub chapter: u16,
    pub verse: u16,
    /// The letter of a part a scheme file names (`ESG 4:17c`); `None` for the whole verse.
    pub part: Option<char>,
}

impl VerseRef {
    pub fn new(book: &str, chapter: u16, verse: u16) -> VerseRef {
        VerseRef { book: book.to_ascii_lowercase(), chapter, verse, part: None }
    }

    fn from_canon(v: canon::Verse) -> VerseRef {
        VerseRef { book: v.book.to_string().to_ascii_lowercase(), chapter: v.chapter, verse: v.verse, part: v.part }
    }

    fn to_canon(&self) -> Option<canon::Verse> {
        Some(canon::Verse { book: key(&self.book)?, chapter: self.chapter, verse: self.verse, part: self.part })
    }
}

/// The form canon writes: `ACT 19:41`, `PSA 3:0`, `ESG 4:17c`.
impl fmt::Display for VerseRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}:{}", self.book.to_ascii_uppercase(), self.chapter, self.verse)?;
        match self.part {
            Some(p) => write!(f, "{p}"),
            None => Ok(()),
        }
    }
}

/// Where a verse is under another scheme (canon's `Mapped`, as DOC's own type).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mapping {
    /// Numbered the same, one to one.
    Same,
    /// Exactly one verse there, and no other verse here maps to it (`eng` MAL 4:1 is `org` MAL 3:19).
    Moved(VerseRef),
    /// One verse there that other verses here map to as well: this verse is one piece of it (`eng` ACT 19:40 and 19:41 are `org` ACT 19:40).
    Merged(VerseRef),
    /// Several verses there, in canonical order: this one verse spans them.
    Split(Vec<VerseRef>),
    /// The other scheme has no such verse, **or** this scheme has no such verse to begin with (canon does not tell the two apart).
    Absent,
}

/// Where `verse`, numbered by `from`, is under `to`. A verse of a book code canon does not know is [`Mapping::Absent`].
pub fn map(from: SchemeId, to: SchemeId, verse: &VerseRef) -> Mapping {
    let Some(v) = verse.to_canon() else { return Mapping::Absent };
    match canon::map(from.canon(), to.canon(), v) {
        canon::Mapped::Same => Mapping::Same,
        canon::Mapped::Moved(v) => Mapping::Moved(VerseRef::from_canon(v)),
        canon::Mapped::Merged(v) => Mapping::Merged(VerseRef::from_canon(v)),
        canon::Mapped::Split(vs) => Mapping::Split(vs.into_iter().map(VerseRef::from_canon).collect()),
        canon::Mapped::Absent => Mapping::Absent,
    }
}

/// One unit of a book walked across two schemes: the verses on each side that are the same text. Most units are one verse each; a merge or a split puts several on one
/// side; a verse with no counterpart has the other side empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairUnit {
    /// In `from`'s numbering, canonical order.
    pub here: Vec<VerseRef>,
    /// In `to`'s numbering, canonical order.
    pub there: Vec<VerseRef>,
}

impl PairUnit {
    /// The same verses on both sides (the common case: nothing moves).
    pub fn is_same(&self) -> bool {
        self.here == self.there
    }
}

/// A whole book walked in step across two schemes (`canon::pairs`), units in `from`'s order. A verse only `to` numbers comes after the unit holding the `to` verse before it.
/// `book` is DOC's lower case code. A book `from` does not number gives no units.
pub fn pair_units(from: SchemeId, to: SchemeId, book: &str) -> Vec<PairUnit> {
    let Some(k) = key(book) else { return Vec::new() };
    canon::pairs(from.canon(), to.canon(), k)
        .into_iter()
        .map(|p| PairUnit { here: p.here.into_iter().map(VerseRef::from_canon).collect(), there: p.there.into_iter().map(VerseRef::from_canon).collect() })
        .collect()
}

/// The units of a book where the two schemes do not number the verses alike (a verse that moves, merges, splits or has no counterpart).
pub fn differing_units(from: SchemeId, to: SchemeId, book: &str) -> Vec<PairUnit> {
    if from == to {
        return Vec::new();
    }
    pair_units(from, to, book).into_iter().filter(|u| !u.is_same()).collect()
}

/// A unit of a walk that cannot be paired in the text of two Bibles: a verse of the unit that one side's text does not have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unpaired {
    pub unit: PairUnit,
    /// The verses of `unit.here` the first Bible's text does not have.
    pub missing_here: Vec<VerseRef>,
    /// The verses of `unit.there` the second Bible's text does not have.
    pub missing_there: Vec<VerseRef>,
}

/// The units of `units` that cannot be paired in the text: a verse on one side that `here`'s or `there`'s text does not have. This is the walk DOC's verse interleaving would
/// do with a plan from [`pair_units`]; slice A only exposes it (DOC's output is not changed). A unit with an empty side (a verse only the other scheme numbers) is not unpaired
/// by itself, only when a verse it names is missing from its own Bible.
pub fn unpaired(units: &[PairUnit], here: &BibleFacts, there: &BibleFacts) -> Vec<Unpaired> {
    let missing = |vs: &[VerseRef], facts: &BibleFacts| -> Vec<VerseRef> { vs.iter().filter(|v| !facts.has_verse(&v.book, v.chapter, v.verse)).cloned().collect() };
    units
        .iter()
        .filter_map(|u| {
            let (missing_here, missing_there) = (missing(&u.here, here), missing(&u.there, there));
            (!missing_here.is_empty() || !missing_there.is_empty()).then(|| Unpaired { unit: u.clone(), missing_here, missing_there })
        })
        .collect()
}

/// The books both schemes number, lower case, in canon's order.
pub fn common_books(a: SchemeId, b: SchemeId) -> Vec<String> {
    let in_b: std::collections::BTreeSet<String> = b.books().into_iter().collect();
    a.books().into_iter().filter(|x| in_b.contains(x)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(name: &str) -> SchemeId {
        SchemeId::parse(name).unwrap_or_else(|| panic!("scheme {name}"))
    }

    #[test]
    fn the_seven_built_in_schemes_are_there_and_unknown_names_are_not() {
        let names: Vec<&str> = SchemeId::all().into_iter().map(SchemeId::name).collect();
        for want in ["org", "eng", "lxx", "vul", "rsc", "rso", "ulb"] {
            assert!(names.contains(&want), "{want} in {names:?}");
        }
        assert!(SchemeId::parse("ufw").is_none(), "the manifests' `ufw` is not a scheme of canon");
        assert!(SchemeId::parse("ENG").is_none(), "names are exact");
        assert_eq!(SchemeId::fallback().name(), "eng");
    }

    #[test]
    fn chapter_counts_are_the_schemes() {
        assert_eq!(id("ulb").last_verse("act", 19), Some(40));
        assert_eq!(id("eng").last_verse("act", 19), Some(41));
        assert_eq!(id("ulb").last_verse("2co", 13), Some(13));
        assert_eq!(id("eng").last_verse("2co", 13), Some(14));
        assert_eq!(id("eng").last_verse("rev", 12), Some(18));
        assert_eq!(id("ulb").last_verse("rev", 12), Some(18));
        assert_eq!(id("eng").chapters("mal"), Some(4));
        assert_eq!(id("org").chapters("mal"), Some(3));
        assert_eq!(id("eng").chapters("jol"), Some(3));
        assert_eq!(id("org").chapters("jol"), Some(4));
        assert_eq!(id("eng").last_verse("gen", 1), Some(31));
        assert_eq!(id("eng").last_verse("gen", 0), None);
        assert_eq!(id("eng").last_verse("gen", 51), None);
        assert_eq!(id("eng").last_verse("xyz", 1), None);
        assert_eq!(id("eng").verse_counts("jud"), Some(vec![25]));
    }
}
