//! The facts of a Bible's verses and canon's vote on which scheme they follow.
//!
//! canon never reads USFM: its `Inventory` is plain facts (for each chapter which verses, parts and bridges exist and how many characters of reader text each has). kitchen's `galley`
//! builds one from onion's table of contents; here the same facts are read from the product's own model ([`doc_usfm::usfm::UsfmModel`], the one every app already parses, a
//! stitched Writer book included), so the sniff sees what DOC sees. The character count is the model's verse text (notes, headings and markers removed, whitespace collapsed),
//! which is galley's reader text up to whitespace; only a few length rules use it.

use std::collections::{BTreeMap, BTreeSet};

use canon::BookKey;
use doc_usfm::usfm::{UsfmModel, VerseModel};

use crate::SchemeId;

/// What a Bible has, accumulated book by book. Give it the whole Bible: one book, or the New Testament alone, has few rules to vote with.
#[derive(Clone, Debug, Default)]
pub struct BibleFacts {
    inventory: canon::Inventory,
    books: BTreeSet<String>,
    verses: usize,
    /// For each (book, chapter) the verse ranges the text has (a bridge is one range): what [`BibleFacts::has_verse`] answers from.
    present: BTreeMap<(String, u16), Vec<(u16, u16)>>,
}

impl BibleFacts {
    pub fn new() -> BibleFacts {
        BibleFacts::default()
    }

    /// Add one parsed book. A book whose `\id` is not a book code of canon's table is counted but gives canon nothing to vote on.
    pub fn add_book(&mut self, model: &UsfmModel) {
        let code = model.book.trim().to_ascii_lowercase();
        self.books.insert(code.clone());
        for chapter in &model.chapters {
            let Ok(number) = u16::try_from(chapter.number) else { continue };
            for verse in &chapter.verses {
                self.add_designator(&code, number, verse);
            }
        }
    }

    fn add_designator(&mut self, book: &str, chapter: u16, verse: &VerseModel) {
        self.verses += 1;
        let chars = u32::try_from(verse.text.chars().count()).unwrap_or(u32::MAX);
        let members = members_of(&verse.label, verse.first, verse.last);
        for (n, (first, last, part)) in members.into_iter().enumerate() {
            // a list (`\v 1,3,5`) gives its text to its first member: the others are present with no length of their own (galley does the same)
            self.add_verse(book, chapter, first, last, part, if n == 0 { chars } else { 0 });
        }
    }

    /// One `\v`, in source order: verses `first..=last` (a bridge when they differ) or part `part` of `first`, with `chars` characters of reader text. `first == 0` is a malformed
    /// designator and is skipped.
    pub fn add_verse(&mut self, book: &str, chapter: u16, first: u16, last: u16, part: Option<char>, chars: u32) {
        if first > 0 && chapter > 0 {
            self.present.entry((book.trim().to_ascii_lowercase(), chapter)).or_default().push((first, last.max(first)));
            self.books.insert(book.trim().to_ascii_lowercase());
        }
        let upper = book.trim().to_ascii_uppercase();
        let Ok(bytes) = <[u8; 3]>::try_from(upper.as_bytes()) else { return };
        self.inventory.add(BookKey::new(bytes), chapter, first, last, part, chars);
    }

    /// Whether the text has a verse labelled `verse` in the chapter (a verse inside a bridge counts: `3` is there when the text has `3-4`). The label a text carries, not what a
    /// scheme says it should have.
    pub fn has_verse(&self, book: &str, chapter: u16, verse: u16) -> bool {
        self.present.get(&(book.trim().to_ascii_lowercase(), chapter)).is_some_and(|rs| rs.iter().any(|(a, b)| *a <= verse && verse <= *b))
    }

    /// The books added, lower case.
    pub fn books(&self) -> Vec<String> {
        self.books.iter().cloned().collect()
    }

    pub fn book_count(&self) -> usize {
        self.books.len()
    }

    /// The chapters with at least one verse.
    pub fn chapter_count(&self) -> usize {
        self.inventory.chapters()
    }

    pub fn verse_count(&self) -> usize {
        self.verses
    }

    pub fn is_empty(&self) -> bool {
        self.verses == 0
    }
}

/// The members of a designator as the inventory takes them: `(first, last, part)`. `5` is `(5, 5, None)`, `3-4` a bridge `(3, 4, None)`, `5a` part `a`, a list `1,3` two members. A
/// label that is not a number, a range, a part or a list of those (a verse number glued to a word: `14Ɖeka`) is read from its leading number: the hull `first`/`last` onion read.
fn members_of(label: &str, first: u16, last: u16) -> Vec<(u16, u16, Option<char>)> {
    let mut out = Vec::new();
    for piece in label.split(',') {
        match member(piece.trim()) {
            Some(m) => out.push(m),
            None => return vec![(first, last, None)],
        }
    }
    if out.is_empty() {
        vec![(first, last, None)]
    } else {
        out
    }
}

fn member(piece: &str) -> Option<(u16, u16, Option<char>)> {
    let digits = |s: &str| -> usize { s.chars().take_while(char::is_ascii_digit).count() };
    let n1 = digits(piece);
    let first: u16 = piece.get(..n1)?.parse().ok()?;
    let rest = piece.get(n1..)?;
    if rest.is_empty() {
        return Some((first, first, None));
    }
    let mut letters = rest.chars();
    match (letters.next(), letters.next()) {
        (Some(c), None) if c.is_ascii_lowercase() => Some((first, first, Some(c))),
        (Some('-' | '\u{2013}'), _) => {
            let tail = rest.get(1..)?;
            let n2 = digits(tail);
            let last: u16 = tail.get(..n2)?.parse().ok()?;
            let after = tail.get(n2..)?;
            if after.is_empty() || after.chars().count() == 1 && after.chars().all(|c| c.is_ascii_lowercase()) {
                Some((first, last.max(first), None))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// How sure a sniff is (canon's `Confidence`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confidence {
    /// At least 20 rules voted, the winner is wrong on at most one in ten, and nothing ties it.
    Decided,
    /// A clear winner on fewer votes, or with more dissent.
    Leaning,
    /// No votes, or a tie at the top (most single books, a New Testament alone).
    Undetermined,
}

impl Confidence {
    pub fn name(self) -> &'static str {
        match self {
            Confidence::Decided => "decided",
            Confidence::Leaning => "leaning",
            Confidence::Undetermined => "undetermined",
        }
    }
}

/// One scheme's tally: rules where the text passes a column the scheme fits, and rules where it passes only columns the scheme does not fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SchemeVotes {
    pub scheme: SchemeId,
    pub agree: u32,
    pub disagree: u32,
}

/// A rule that voted against the winner: a passage where the text numbers like something else. `rule` is TVTMS's name for the passage (`3Jn.14:15`), `text_follows` the traditions
/// the text follows there (`English`, `Greek2`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dissent {
    pub rule: String,
    pub text_follows: Vec<String>,
}

/// canon's answer to "which scheme does this text follow", as plain data.
#[derive(Clone, Debug)]
pub struct Sniffed {
    /// The winner, unless the sniff is [`Confidence::Undetermined`].
    pub best: Option<SchemeId>,
    pub confidence: Confidence,
    /// How many rules told the schemes apart.
    pub voted: u32,
    /// Every built-in scheme, best first.
    pub standings: Vec<SchemeVotes>,
    /// The passages the winner disagrees with.
    pub dissent: Vec<Dissent>,
    /// The passages where the text passed no column at all (it numbers them like no tradition canon knows; usually a defect in the text, or a verse a scheme file cannot place).
    pub unmatched: Vec<String>,
}

impl Sniffed {
    /// The votes of one scheme.
    pub fn votes_of(&self, scheme: SchemeId) -> Option<SchemeVotes> {
        self.standings.iter().copied().find(|s| s.scheme == scheme)
    }
}

/// Which built-in scheme the facts follow (canon's `sniff`: 403 rules from TVTMS, each voting once; it never invents a scheme, a text that follows none comes back with its dissent).
pub fn sniff(facts: &BibleFacts) -> Sniffed {
    let s = canon::sniff(&facts.inventory);
    Sniffed {
        best: s.best().map(SchemeId),
        confidence: match s.confidence {
            canon::Confidence::Decided => Confidence::Decided,
            canon::Confidence::Leaning => Confidence::Leaning,
            canon::Confidence::Undetermined => Confidence::Undetermined,
        },
        voted: s.voted,
        standings: s.ranked.iter().map(|r| SchemeVotes { scheme: SchemeId(r.scheme), agree: r.agree, disagree: r.disagree }).collect(),
        dissent: s.dissent.iter().map(|d| Dissent { rule: d.rule.to_string(), text_follows: d.text_follows.iter().map(|t| (*t).to_string()).collect() }).collect(),
        unmatched: s.unmatched.iter().map(|u| (*u).to_string()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn designators_become_inventory_members() {
        assert_eq!(members_of("5", 5, 5), vec![(5, 5, None)]);
        assert_eq!(members_of("3-4", 3, 4), vec![(3, 4, None)]);
        assert_eq!(members_of("5a", 5, 5), vec![(5, 5, Some('a'))]);
        assert_eq!(members_of("1,3", 1, 3), vec![(1, 1, None), (3, 3, None)]);
        assert_eq!(members_of("1,3-4,7b", 1, 7), vec![(1, 1, None), (3, 4, None), (7, 7, Some('b'))]);
        // a number glued to a word keeps the hull onion read, never a part
        assert_eq!(members_of("14Ɖeka", 14, 14), vec![(14, 14, None)]);
        assert_eq!(members_of("7The", 7, 7), vec![(7, 7, None)]);
        assert_eq!(members_of("", 0, 0), vec![(0, 0, None)]);
    }

    #[test]
    fn nothing_voted_is_undetermined() {
        let s = sniff(&BibleFacts::new());
        assert_eq!(s.confidence, Confidence::Undetermined);
        assert!(s.best.is_none());
        assert_eq!(s.voted, 0);
    }
}
