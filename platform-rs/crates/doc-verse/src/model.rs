//! The verse as lines.

use crate::compat::Compat;

/// What kind of paragraph a line came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    /// `\p`, `\m`, `\pi`, a continuation: running prose.
    Prose,
    /// `\q`, `\q1`, `\q2`, ...: a poetry line (the sidecar's `div.poetry-N`).
    Poetry,
    /// `\li`, `\li1`, ...: a list item.
    List,
}

/// One line of a verse: the part of one source paragraph that belongs to the verse. `text` is normalised the way DOC's
/// `_normalize_verse_interior` leaves a text (single spaces, no space before `,;.`, one after `,;`, hyphens tight), without
/// the spaces at its edges.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub kind: LineKind,
    /// The paragraph marker as written (`q1`, `p`, ...); empty for text that continues a paragraph after a heading.
    pub marker: String,
    /// The indent level of poetry and list lines (`q2` is 2); 0 for prose.
    pub level: u8,
    pub text: String,
}

/// How lines become paragraphs (what `html4docx` makes of the sidecar's HTML).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    /// Every non-empty line is a paragraph.
    EveryLine,
    /// Consecutive prose lines run together into one paragraph, a space between them; poetry and list lines stand alone.
    MergeProse,
}

/// The paragraph policy as built: measured against DOC's Python on the corpus (see `docs/STET-PASSAGES-SEAMS.md` and the
/// stage 0 report).
pub const AS_BUILT_JOIN: Join = Join::EveryLine;

/// A verse: its label, its lines, and the section headings that follow it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerseText {
    /// The label as DOC's sidecar path prints it: the leading number or `N-M` range (`3-4`); a segment letter or the first
    /// word of a verse written without a space is moved into the text (`label_doc` of the USFM model).
    pub label: String,
    pub first: u16,
    pub last: u16,
    /// The label **as the source wrote it** (`4a`, `8,9`, `7The`, `05`, `5-6`): what a verse number prints under [`Compat::label_as_written`] (captain D1, D7). Equal to `label` for an
    /// ordinary verse. `label` stays the key a reference finds the verse by (the leading number or range); nothing about the printed number depends on what was asked (D9).
    pub written: String,
    /// The verse number was glued to text in the source (`\v 14Ɖeka`): a finding is due.
    pub glued: bool,
    /// Body lines in source order, empty lines dropped. For a verse whose designator carried more than a number (`glued`) the remainder (`a`, `The`, `,9`) is the start of the first line, as
    /// DOC's path has it.
    pub lines: Vec<Line>,
    /// The same lines **without** the designator's remainder, for a `glued` verse (and `None` for every other): under [`Compat::label_as_written`] the remainder is part of the printed
    /// label, not of the text.
    pub bare_lines: Option<Vec<Line>>,
    /// Section headings that follow the verse in the source (`\s`, `\s1`..), before the next verse: not part of the verse.
    pub headings: Vec<String>,
}

impl VerseText {
    /// The paragraphs a consumer sees. `compat.headings_apart` off (as built): the headings come last, each a paragraph of
    /// its own (D34: DOC's sidecar nests them in the verse).
    pub fn paragraphs_with(&self, compat: &Compat, join: Join) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut prev_prose = false;
        for l in self.lines_for(compat).iter().filter(|l| !l.text.is_empty()) {
            let prose = l.kind == LineKind::Prose;
            match (join, prose && prev_prose, out.last_mut()) {
                (Join::MergeProse, true, Some(last)) => {
                    last.push(' ');
                    last.push_str(&l.text);
                }
                _ => out.push(l.text.clone()),
            }
            prev_prose = prose;
        }
        if !compat.headings_apart {
            out.extend(self.headings.iter().filter(|h| !h.is_empty()).cloned());
        }
        out
    }

    /// The lines of the verse's text under `compat`: without the designator's remainder when the label is printed as written.
    pub fn lines_for(&self, compat: &Compat) -> &[Line] {
        match (&self.bare_lines, compat.label_as_written) {
            (Some(bare), true) => bare,
            _ => &self.lines,
        }
    }

    /// The text of the verse's number: the label as written under [`Compat::label_as_written`], else DOC's label (the number or range).
    pub fn shown_label(&self, compat: &Compat) -> &str {
        if compat.label_as_written {
            &self.written
        } else {
            &self.label
        }
    }

    pub fn paragraphs(&self, compat: &Compat) -> Vec<String> {
        self.paragraphs_with(compat, AS_BUILT_JOIN)
    }

    /// STET's flat text: the paragraph texts run together (as built, nothing between them) or separated by a space (fixed).
    pub fn flat(&self, compat: &Compat) -> String {
        self.paragraphs(compat).join(if compat.spaced_flat_text { " " } else { "" })
    }
}

/// The verses of one chapter, in source order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChapterVerses {
    pub number: u32,
    pub verses: Vec<VerseText>,
}

impl ChapterVerses {
    /// DOC's `lookup_verse_text` over one chapter: the verse whose label is exactly `verse_ref` (a later verse with the same
    /// label wins, as it does in Python's dict). In `fixed` (`bridge_aware_lookup`) a number inside a bridge finds the bridge.
    pub fn lookup(&self, verse_ref: &str, compat: &Compat) -> Option<&VerseText> {
        if let Some(v) = self.verses.iter().rev().find(|v| v.label == verse_ref) {
            return Some(v);
        }
        if compat.bridge_aware_lookup {
            let n: u16 = verse_ref.trim().parse().ok()?;
            return self.verses.iter().rev().find(|v| v.first <= n && n <= v.last && (v.first != v.last));
        }
        None
    }

    /// Every verse a reference to `verse_ref` finds, in source order. As [`ChapterVerses::lookup`] unless [`Compat::segments_together`] is on and the chapter has several verses whose
    /// label (the key) is `verse_ref` and which the source writes differently (`4a`, `4b` for `4`): then each of them, in the order of the source, one per written label (a later verse with
    /// the same written label wins, as it always did). The number asked decides only which verses are found (captain D6, D9).
    pub fn lookup_all(&self, verse_ref: &str, compat: &Compat) -> Vec<&VerseText> {
        if compat.segments_together {
            let mut kept: Vec<&VerseText> = Vec::new();
            for v in self.verses.iter().filter(|v| v.label == verse_ref) {
                match kept.iter().position(|k| k.written == v.written) {
                    Some(at) => kept[at] = v,
                    None => kept.push(v),
                }
            }
            if !kept.is_empty() {
                return kept;
            }
        }
        self.lookup(verse_ref, compat).into_iter().collect()
    }
}

/// One book's verses.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BookVerses {
    pub book: String,
    pub chapters: Vec<ChapterVerses>,
}

impl BookVerses {
    /// Whether any verse of the book has text (a book that is only `\\id`, `\\c` and empty `\\v` markers has none). The rule behind the choice between a language's USFM
    /// resource types: a type whose requested books have no text at all is passed over for the next one.
    pub fn has_text(&self) -> bool {
        self.chapters.iter().any(|c| c.verses.iter().any(|v| v.lines.iter().any(|l| !l.text.trim().is_empty())))
    }

    pub fn chapter(&self, number: u32) -> Option<&ChapterVerses> {
        self.chapters.iter().rev().find(|c| c.number == number)
    }

    /// `lookup_verse_text(book, chapter, verse_ref)`: `None` where Python returns the empty string.
    pub fn lookup(&self, chapter: u32, verse_ref: &str, compat: &Compat) -> Option<&VerseText> {
        self.chapter(chapter)?.lookup(verse_ref, compat)
    }
}
