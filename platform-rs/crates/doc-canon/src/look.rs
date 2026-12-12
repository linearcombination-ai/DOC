//! The proposed look, ULB side (P3b): the model's chapter blocks rendered as semantic HTML classes that the
//! shared style table styles, instead of the sidecar's shape (`div.poetry-1`, one `<p>` per chapter, ...).
//!
//! Classes (chosen from the sample, `proposed-doc-format.docx`, chapters 1 and 2; see the report):
//! * `p.ulb-chapter-num`: the chapter number, a 2-line drop cap in the sample (`w:framePr dropCap`);
//! * `p.ulb-text`: running prose; verse numbers are `sup.vn`;
//! * `p.ulb-poetry-1`, `p.ulb-poetry-2`: poetry lines (`\q`/`\q1` and `\q2`), first line indent 0.5 in for level 2.
//! The sample collapses all `\p` of a run of prose into one paragraph and breaks paragraphs only at poetry;
//! that is what `UlbOptions::collapse_paragraphs` (default on) reproduces. Turning it off honours each `\p`/`\m`.

use crate::notes::{self, NoteEntry, NoteIds, Shape};
use crate::usfm::{Block, ChapterModel, Run};

#[derive(Clone, Copy, Debug)]
pub struct UlbOptions {
    /// One `p.ulb-text` per run of prose between poetry blocks (the sample), not one per `\p`.
    pub collapse_paragraphs: bool,
    /// Emit the chapter number as its own `p.ulb-chapter-num` (a drop cap in the sample).
    pub chapter_number: bool,
}

impl Default for UlbOptions {
    fn default() -> Self {
        UlbOptions { collapse_paragraphs: true, chapter_number: true }
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn poetry_level(marker: &str) -> Option<u32> {
    let base = marker.trim_end_matches(|c: char| c.is_ascii_digit());
    if matches!(base, "q" | "qm" | "qr" | "qc" | "qa" | "qd") {
        let n: u32 = marker[base.len()..].parse().unwrap_or(1);
        Some(n.clamp(1, 2))
    } else {
        None
    }
}

/// A block's runs as HTML. `callers` are the markup of the block's notes in order (each stands where its note was).
fn runs_html(runs: &[Run], tab_after_first_verse: bool, callers: &[String]) -> String {
    let mut out = String::new();
    let mut first = true;
    let mut note_at = 0;
    // the previous run was a note: a space that opens the text after it is a space of the verse and is kept (the text pieces on both sides of a note were joined without one)
    let mut after_note = false;
    for r in runs {
        match r {
            Run::Verse(l) => {
                out.push_str(&format!("<sup class=\"vn\">{}</sup>", esc(&doc_look::verse_number::text(l, None))));
                if first && tab_after_first_verse {
                    out.push('\t');
                }
                after_note = false;
            }
            Run::Text(t) => {
                let collapsed: String = t.split_whitespace().collect::<Vec<_>>().join(" ");
                if !collapsed.is_empty() {
                    if after_note && t.starts_with(char::is_whitespace) && !out.ends_with(' ') && !out.is_empty() {
                        out.push(' ');
                    }
                    out.push_str(&esc(&collapsed));
                }
                // keep the single space USFM puts between a text run and the next verse number
                if matches!(r, Run::Text(raw) if raw.ends_with(char::is_whitespace)) {
                    out.push(' ');
                }
                after_note = false;
            }
            Run::Note(_) => {
                out.push_str(callers.get(note_at).map_or("", String::as_str));
                note_at += 1;
                after_note = true;
            }
        }
        first = false;
    }
    out
}

/// The chapter as semantic HTML. Section headings are objects of their own in the model and are not part of
/// the ULB text block (the sample shows none inside the ULB section). The notes print as [`ulb_chapter_html_with`] has them, under ids that are not unique to a
/// document (for a caller that has no document: a test, a comparison of the text).
pub fn ulb_chapter_html(c: &ChapterModel, o: &UlbOptions) -> String {
    ulb_chapter_html_with(c, o, &NoteIds::default())
}

/// [`ulb_chapter_html`] for a document: the callers stand where the notes were (`sup.doc-note-caller`, a link to the note) and the notes follow the chapter's text, one
/// `p.doc-note` each, footnotes first and then cross references ([`notes`]). `ids` make the links unique in the whole document.
pub fn ulb_chapter_html_with(c: &ChapterModel, o: &UlbOptions, ids: &NoteIds) -> String {
    let entries: Vec<NoteEntry<'_>> = notes::entries(c);
    let mut callers: Vec<Vec<String>> = vec![Vec::new(); c.blocks.len()];
    for e in &entries {
        callers[e.block].push(notes::caller_html(e, c.number, ids, Shape::Look));
    }
    let mut out = String::new();
    if o.chapter_number {
        out.push_str(&format!("<p class=\"ulb-chapter-num\">{}</p>\n", c.number));
    }
    let mut prose: Vec<String> = Vec::new();
    let flush = |prose: &mut Vec<String>, out: &mut String| {
        if !prose.is_empty() {
            out.push_str(&format!("<p class=\"ulb-text\">{}</p>\n", prose.concat().trim()));
            prose.clear();
        }
    };
    for (bi, b) in c.blocks.iter().enumerate() {
        let Block::Para { marker, runs } = b else { continue };
        if marker == "b" {
            continue;
        }
        if let Some(level) = poetry_level(marker) {
            flush(&mut prose, &mut out);
            out.push_str(&format!("<p class=\"ulb-poetry-{level}\">{}</p>\n", runs_html(runs, true, &callers[bi]).trim_end()));
            continue;
        }
        let html = runs_html(runs, false, &callers[bi]);
        if html.trim().is_empty() {
            continue;
        }
        // The sample (and DOC's sidecar) break a paragraph only where a `\p` starts text that continues the
        // previous verse (`\p` + text, no verse number): `\p` followed by a verse number merges into the
        // running paragraph (measured: chapter 1, verse 6, and chapter 2's seven `\p`)
        let starts_with_verse = runs.iter().find(|r| !matches!(r, Run::Text(t) if t.trim().is_empty())).is_some_and(|r| matches!(r, Run::Verse(_)));
        if marker.is_empty() || (o.collapse_paragraphs && (starts_with_verse || prose.is_empty())) {
            prose.push(html);
        } else {
            flush(&mut prose, &mut out);
            prose.push(html);
            if !o.collapse_paragraphs {
                flush(&mut prose, &mut out);
            }
        }
    }
    flush(&mut prose, &mut out);
    out.push_str(&notes::chapter_notes_html(c, ids, Shape::Look));
    out
}
