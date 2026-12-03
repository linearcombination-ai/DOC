//! The font diagnostic sample (round 10): the captain's Word on Windows, with Noto Sans installed, still drew empty boxes for Gujarati and for many other scripts. The
//! writer cannot see which font file a machine has, so the document asks the machine: for each script it lists the same line several times, once per candidate face, each
//! time in three markups of the run (`FontMarkup`), labelled with the face's name. The captain reads off which rows show letters and tells which face and which markup to
//! use. A face the machine does not have is replaced by Word with another (a row that looks like the Noto Sans control row, or like another face's, is a missing face).
//!
//! Pure, like the rest of the crate: no I/O. Only a sample document; nothing in the product writes it.

use crate::model::Look;
use crate::stet::{self, Block, Cell, FontMarkup, ForcedFont, Inline, Paragraph, Row, RunProps, Section, StetDocument, Table};

/// `(script, the phrase, candidate faces)`: the phrase is "God is love" in the script (the scripts sample's), the faces are what Windows 10 and 11, Office for Mac and the
/// Noto family could have for it.
pub const CANDIDATES: &[(&str, &str, &[&str])] = &[
    ("Gujarati", "ઈશ્વર પ્રેમ છે", &["Nirmala UI", "Noto Sans Gujarati", "Shruti", "Arial Unicode MS", "Gujarati Sangam MN"]),
    ("Devanagari (Hindi)", "परमेश्वर प्रेम है।", &["Nirmala UI", "Noto Sans Devanagari", "Mangal", "Arial Unicode MS", "Devanagari Sangam MN"]),
    ("Bengali", "ঈশ্বর প্রেম", &["Nirmala UI", "Noto Sans Bengali", "Vrinda", "Arial Unicode MS", "Bangla Sangam MN"]),
    ("Gurmukhi (Punjabi)", "ਰੱਬ ਪਿਆਰ ਹੈ।", &["Nirmala UI", "Noto Sans Gurmukhi", "Raavi", "Arial Unicode MS", "Gurmukhi Sangam MN"]),
    ("Odia", "ଈଶ୍ୱର ପ୍ରେମ ଅଟନ୍ତି।", &["Nirmala UI", "Noto Sans Oriya", "Kalinga", "Arial Unicode MS", "Oriya Sangam MN"]),
    ("Tamil", "கடவுள் அன்பாகவே இருக்கிறார்.", &["Nirmala UI", "Noto Sans Tamil", "Latha", "Arial Unicode MS", "Tamil Sangam MN"]),
    ("Telugu", "దేవుడు ప్రేమాస్వరూపి.", &["Nirmala UI", "Noto Sans Telugu", "Gautami", "Arial Unicode MS", "Telugu Sangam MN"]),
    ("Kannada", "ದೇವರು ಪ್ರೀತಿಯಾಗಿದ್ದಾನೆ.", &["Nirmala UI", "Noto Sans Kannada", "Tunga", "Arial Unicode MS", "Kannada Sangam MN"]),
    ("Malayalam", "ദൈവം സ്നേഹം ആകുന്നു.", &["Nirmala UI", "Noto Sans Malayalam", "Kartika", "Arial Unicode MS", "Malayalam Sangam MN"]),
    ("Sinhala", "දෙවියන් වහන්සේ ප්‍රේමයයි.", &["Nirmala UI", "Noto Sans Sinhala", "Iskoola Pota", "Arial Unicode MS", "Sinhala Sangam MN"]),
    ("Thai", "พระเจ้าทรงเป็นความรัก", &["Leelawadee UI", "Noto Sans Thai", "Tahoma", "Angsana New", "Arial Unicode MS"]),
    ("Khmer", "ព្រះជាសេចក្ដីស្រឡាញ់", &["Leelawadee UI", "Noto Sans Khmer", "DaunPenh", "Khmer UI", "Arial Unicode MS"]),
    ("Burmese", "ဘုရားသခင်သည် ချစ်ခြင်းမေတ္တာ ဖြစ်တော်မူ၏။", &["Myanmar Text", "Noto Sans Myanmar", "Padauk", "Arial Unicode MS"]),
    ("Arabic", "الله محبة", &["Arial", "Segoe UI", "Times New Roman", "Noto Sans Arabic", "Arial Unicode MS"]),
    ("Hebrew", "אלהים אהבה", &["Arial", "David", "Segoe UI", "Noto Sans Hebrew", "Arial Unicode MS"]),
    ("Amharic (Ethiopic)", "እግዚአብሔር ፍቅር ነው።", &["Nyala", "Noto Sans Ethiopic", "Arial Unicode MS", "Kefa"]),
    ("Georgian", "ღმერთი სიყვარულია", &["Sylfaen", "Noto Sans Georgian", "Arial Unicode MS"]),
    ("Armenian", "Աստված սեր է", &["Sylfaen", "Noto Sans Armenian", "Arial Unicode MS"]),
    ("Chinese (Han)", "上帝就是爱", &["Microsoft YaHei", "SimSun", "Noto Sans CJK SC", "Arial Unicode MS"]),
    ("Japanese (Han and kana)", "神は愛です", &["Yu Gothic", "MS Gothic", "Meiryo", "Noto Sans CJK JP", "Arial Unicode MS"]),
    ("Korean (Hangul)", "하나님은 사랑이시라", &["Malgun Gothic", "Gulim", "Noto Sans CJK KR", "Arial Unicode MS"]),
];

const COLUMNS: [(&str, FontMarkup); 3] = [
    ("A: own slot only (the stage 7 document)", FontMarkup::OwnSlotOnly),
    ("B: all four slots", FontMarkup::AllSlots),
    ("C: all slots and the complex-script flag (the new default)", FontMarkup::AllSlotsAndFlag),
];

/// The control face: DOC's own, which has no glyphs for these scripts.
pub const CONTROL_FACE: &str = "Noto Sans";

const GRID: [u32; 4] = [2402, 2280, 2280, 2280];

fn para(text: &str, style: Option<&str>) -> Paragraph {
    Paragraph { style: style.map(str::to_string), inlines: vec![Inline::Text(text.to_string(), RunProps::default())], ..Paragraph::default() }
}

fn cell(width: u32, inlines: Vec<Inline>) -> Cell {
    Cell { width, centered: false, paragraphs: vec![Paragraph { inlines, ..Paragraph::default() }] }
}

fn bold(text: &str) -> Inline {
    Inline::Text(text.to_string(), RunProps { bold: Some(true), ..RunProps::default() })
}

fn sample(phrase: &str, face: &str, markup: FontMarkup) -> Inline {
    Inline::Text(phrase.to_string(), RunProps { forced_font: Some(ForcedFont { face: face.to_string(), markup }), ..RunProps::default() })
}

fn script_table(phrase: &str, faces: &[&str]) -> Table {
    let mut rows = vec![Row { cells: std::iter::once("Font (the name Word was told)").chain(COLUMNS.iter().map(|c| c.0)).zip(GRID).map(|(t, w)| cell(w, vec![bold(t)])).collect(), header: true, cant_split: false }];
    for face in std::iter::once(&CONTROL_FACE).chain(faces.iter()) {
        let mut cells = vec![cell(GRID[0], vec![bold(face)])];
        for ((_, markup), w) in COLUMNS.iter().zip(&GRID[1..]) {
            cells.push(cell(*w, vec![sample(phrase, face, *markup)]));
        }
        rows.push(Row { cells, header: false, cant_split: true });
    }
    Table { indent: -108, grid: GRID.to_vec(), rows }
}

/// The diagnostic document.
pub fn font_diagnostic() -> StetDocument {
    let page = Look::Doc.page();
    let mut body = vec![
        Block::Paragraph(para("Font diagnostic for non-Latin scripts", Some("Heading2"))),
        Block::Paragraph(para("For each script the same phrase (\"God is love\") is shown in several faces, each in three markups of the run. A row is labelled with the face's name. Please tell which rows show letters and which show empty boxes, per script, and note which markup column (A, B or C) works.", None)),
        Block::Paragraph(para("The first row of each table is the control: Noto Sans, DOC's own face, which has none of these scripts. A row that looks exactly like the control row, or like another row, means that face is not installed here (Word replaced it). Boxes in all three columns of a row mean the face has no glyphs for the script.", None)),
    ];
    for (script, phrase, faces) in CANDIDATES {
        body.push(Block::Paragraph(Paragraph { spacing: stet::Spacing { before: Some(360), ..stet::Spacing::default() }, ..para(script, Some("Heading2")) }));
        body.push(Block::Table(script_table(phrase, faces)));
    }
    body.push(Block::Paragraph(Paragraph { section: Some(Section { page, header_footer: true }), ..Paragraph::default() }));
    StetDocument {
        title: "Font diagnostic".into(),
        header: vec![para("Font diagnostic", Some("Header"))],
        footer: vec![Paragraph { style: Some("Footer".into()), inlines: vec![Inline::Tab, Inline::Field { instr: "PAGE".into(), cached: "1".into(), props: RunProps::default() }], ..Paragraph::default() }],
        body,
        page,
    }
}

/// Round 12: in the font diagnostic's column C every Odia cell showed an empty box for one character of "ଈଶ୍ୱର" (the 3rd glyph: ଈ, ଶ୍, then ୱ). The suspect is U+0B71 ORIYA LETTER
/// WA, a late, rarely drawn letter that "ଈଶ୍ୱର" (God) needs after the virama; a face without it gives the box. Nothing here can prove it without Word, so this small sample
/// lists the candidates and probes the character on its own, in the cluster, in the word, and the word spelt with U+0B35 (ଵ) instead.
pub const ODIA_FACES: &[&str] = &["Nirmala UI", "Kalinga", "Noto Sans Oriya", "Noto Serif Oriya", "Oriya Sangam MN", "Arial Unicode MS"];

/// `(column title, text)`: what each column shows.
pub const ODIA_PROBES: &[(&str, &str)] = &[
    ("the word: ଈଶ୍ୱର", "ଈଶ୍ୱର"),
    ("the cluster ଶ୍ୱ (U+0B36 U+0B4D U+0B71)", "ଶ୍ୱ"),
    ("ୱ alone (U+0B71)", "ୱ"),
    ("the word with ଵ (U+0B35): ଈଶ୍ଵର", "ଈଶ୍ଵର"),
    ("without the wa: ଈଶ୍ର", "ଈଶ୍ର"),
];

/// The Odia diagnostic: one table, a row per face, every cell in the default markup (all four slots and the complex-script flag).
pub fn odia_diagnostic() -> StetDocument {
    let page = Look::Doc.page();
    let grid: [u32; 6] = [1742, 1500, 1500, 1500, 1500, 1500];
    let mut rows = vec![Row { cells: std::iter::once("Font (the name Word was told)").chain(ODIA_PROBES.iter().map(|c| c.0)).zip(grid).map(|(t, w)| cell(w, vec![bold(t)])).collect(), header: true, cant_split: false }];
    for face in std::iter::once(&CONTROL_FACE).chain(ODIA_FACES.iter()) {
        let mut cells = vec![cell(grid[0], vec![bold(face)])];
        for ((_, text), w) in ODIA_PROBES.iter().zip(&grid[1..]) {
            cells.push(cell(*w, vec![sample(text, face, FontMarkup::AllSlotsAndFlag)]));
        }
        rows.push(Row { cells, header: false, cant_split: true });
    }
    let body = vec![
        Block::Paragraph(para("Odia diagnostic: the box in \"ଈଶ୍ୱର\"", Some("Heading2"))),
        Block::Paragraph(para("In the last diagnostic every Odia cell showed one empty box (the third glyph). The suspect is the letter ୱ (U+0B71), which the word needs after the virama. Each row is a face, in the current default markup. Please tell, per row, which columns show a box, and which row shows all columns without one.", None)),
        Block::Paragraph(para("The first row is the control (Noto Sans, no Odia). A row that looks like the control or like another row is a face this machine does not have. If the ୱ column is a box in a row and the ଵ column is not, that face lacks U+0B71.", None)),
        Block::Table(Table { indent: -108, grid: grid.to_vec(), rows }),
        Block::Paragraph(Paragraph { section: Some(Section { page, header_footer: true }), ..Paragraph::default() }),
    ];
    StetDocument {
        title: "Odia diagnostic".into(),
        header: vec![para("Odia diagnostic", Some("Header"))],
        footer: vec![Paragraph { style: Some("Footer".into()), inlines: vec![Inline::Tab, Inline::Field { instr: "PAGE".into(), cached: "1".into(), props: RunProps::default() }], ..Paragraph::default() }],
        body,
        page,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_odia_sample_has_a_row_per_face_and_the_probe_u0b71_alone() {
        let doc = odia_diagnostic();
        let t = doc.body.iter().find_map(|b| if let Block::Table(t) = b { Some(t) } else { None }).unwrap();
        assert_eq!(t.rows.len(), 2 + ODIA_FACES.len());
        assert!(t.rows.iter().all(|r| r.cells.len() == 1 + ODIA_PROBES.len()));
        assert_eq!(t.grid.iter().sum::<u32>(), 9242);
        assert!(ODIA_PROBES.iter().any(|p| p.1 == "\u{0B71}"));
    }

    #[test]
    fn every_script_lists_the_control_and_each_candidate_in_three_markups() {
        let doc = font_diagnostic();
        let tables: Vec<&Table> = doc.body.iter().filter_map(|b| if let Block::Table(t) = b { Some(t) } else { None }).collect();
        assert_eq!(tables.len(), CANDIDATES.len());
        for (t, (script, _, faces)) in tables.iter().zip(CANDIDATES) {
            assert_eq!(t.rows.len(), 1 + 1 + faces.len(), "{script}: header, control and the candidates");
            assert!(t.rows.iter().all(|r| r.cells.len() == 4));
            assert_eq!(t.grid.iter().sum::<u32>(), 9242);
        }
    }

    #[test]
    fn the_three_markups_differ_exactly_as_described() {
        let docx = stet::write(&font_diagnostic()).unwrap();
        let parts = doc_docx::package::read_parts(&docx).unwrap();
        let xml = String::from_utf8(parts.into_iter().find(|(n, _)| n == "word/document.xml").unwrap().1).unwrap();
        assert!(xml.contains(r#"<w:rPr><w:rFonts w:cs="Shruti"/><w:lang w:bidi="gu-IN"/></w:rPr>"#), "A: the own slot only (stage 7)");
        assert!(xml.contains(r#"<w:rPr><w:rFonts w:ascii="Shruti" w:hAnsi="Shruti" w:eastAsia="Shruti" w:cs="Shruti" w:hint="cs"/><w:lang w:bidi="gu-IN"/></w:rPr>"#), "B: all slots");
        assert!(xml.contains(r#"<w:rPr><w:rFonts w:ascii="Shruti" w:hAnsi="Shruti" w:eastAsia="Shruti" w:cs="Shruti" w:hint="cs"/><w:cs/><w:lang w:bidi="gu-IN"/></w:rPr>"#), "C: all slots and the flag");
        assert!(xml.contains(r#"<w:rFonts w:ascii="Noto Sans" w:hAnsi="Noto Sans" w:eastAsia="Noto Sans" w:cs="Noto Sans" w:hint="cs"/><w:cs/>"#), "the control row");
    }
}
