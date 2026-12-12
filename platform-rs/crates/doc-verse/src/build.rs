//! Filling the verse model from the USFM model (the kitchen's onion): the chapter's paragraph blocks, cut at verse numbers.

use doc_usfm::usfm::{doc_interior, ChapterModel, UsfmModel};

use crate::source::NOTE_GAP;
use crate::model::{BookVerses, ChapterVerses, Line, LineKind, VerseText};

/// `q`, `q1`, `qm2`, `qr`, ... are poetry; `li`, `li1`, `lim` are list items; every other paragraph marker is prose.
fn kind_and_level(marker: &str) -> (LineKind, u8) {
    let base = marker.trim_end_matches(|c: char| c.is_ascii_digit());
    let level = marker[base.len()..].parse::<u8>().unwrap_or(1);
    match base {
        "q" | "qm" | "qr" | "qc" | "qa" | "qd" => (LineKind::Poetry, level),
        "li" | "lim" | "lh" | "lf" => (LineKind::List, level),
        _ => (LineKind::Prose, 0),
    }
}

fn new_line(marker: &str) -> Line {
    let (kind, level) = kind_and_level(marker);
    Line { kind, marker: marker.to_string(), level, text: String::new() }
}

/// The lines of one verse, `rest` (the designator's remainder, empty for none) at the start of the first.
fn lines_of(v: &doc_usfm::usfm::VerseModel, rest: &str) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    for (i, seg) in v.segments.iter().filter(|s| s.marker != "qa").enumerate() {
        let mut line = new_line(&seg.marker);
        if i == 0 && !rest.is_empty() {
            line.text.push_str(rest);
            line.text.push(' ');
        }
        line.text.push_str(&seg.text);
        // DOC's cleaning cuts the verse where a note caller was and normalises each piece alone (`source::NOTE_GAP`)
        line.text = line.text.split(NOTE_GAP).map(|p| doc_interior(p).trim().to_string()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
        if !line.text.is_empty() {
            lines.push(line);
        }
    }
    if lines.is_empty() && !rest.is_empty() {
        let mut line = new_line("");
        line.text = rest.to_string();
        lines.push(line);
    }
    lines
}

/// One chapter's verses as lines: the pieces the USFM model cut each verse into at its paragraph markers (`VerseModel::segments`, the
/// text as the mask reads it, so the spaces between character-styled words stay), each normalised the way DOC's
/// `_normalize_verse_interior` does. `\qa` pieces (the acrostic headings of Psalm 119, `ALEPH`) are not part of the verse. The headings
/// the model attached to a verse stay apart as `headings`.
pub fn chapter_from_usfm(ch: &ChapterModel) -> ChapterVerses {
    let verses = ch
        .verses
        .iter()
        .map(|v| {
            // the designator's remainder (`14Ɖeka`) goes in front of the verse text, as DOC's path has it
            let rest = v.text_doc.strip_suffix(v.text.as_str()).unwrap_or("").trim();
            // the lines with the designator's remainder in front (DOC's path) and, for a verse that has one, without it (the label is then printed as written)
            let lines = lines_of(v, rest);
            let bare_lines = (!rest.is_empty()).then(|| lines_of(v, ""));
            VerseText { label: v.label_doc.clone(), written: v.label.clone(), first: v.first, last: v.last, glued: v.glued, lines, bare_lines, headings: v.headings_after.clone() }
        })
        .collect();
    ChapterVerses { number: ch.number, verses }
}

impl BookVerses {
    /// The verses of a whole book from its USFM model.
    pub fn from_usfm(model: &UsfmModel) -> BookVerses {
        BookVerses { book: model.book.clone(), chapters: model.chapters.iter().map(chapter_from_usfm).collect() }
    }
}
