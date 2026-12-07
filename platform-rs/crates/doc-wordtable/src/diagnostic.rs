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
    Table { indent: -108, grid: GRID.to_vec(), rows, bidi_visual: false }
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
        label: None,
        header: vec![para("Font diagnostic", Some("Header"))],
        footer: vec![Paragraph { style: Some("Footer".into()), inlines: vec![Inline::Tab, Inline::Field { instr: "PAGE".into(), cached: "1".into(), props: RunProps::default() }], ..Paragraph::default() }],
        body,
        page,
    }
}

/// Round 14: the captain's Windows Word showed empty boxes in every face row for every probe of round 12 except the word without the wa, so the cause is not one letter in one face.
/// This sample asks per code point: one row for every assigned code point of the Odia block (U+0B01 to U+0B77), one column per candidate face (all in the markup of the real
/// documents: four slots, hint, `w:cs`, bidi or-IN), the Noto Sans control, one column with no face named at all (Word's own choice), and one in the document's own markup
/// (`script.rs`, what a real document writes today). A dependent sign (a vowel sign, the virama, the candrabindu) cannot stand alone, so its cell is KA ( କ) followed by the sign.
pub const ODIA_BLOCK: &[(u32, &str, bool)] = &[
    (0x0B01, "SIGN CANDRABINDU", true),
    (0x0B02, "SIGN ANUSVARA", true),
    (0x0B03, "SIGN VISARGA", true),
    (0x0B05, "LETTER A", false),
    (0x0B06, "LETTER AA", false),
    (0x0B07, "LETTER I", false),
    (0x0B08, "LETTER II", false),
    (0x0B09, "LETTER U", false),
    (0x0B0A, "LETTER UU", false),
    (0x0B0B, "LETTER VOCALIC R", false),
    (0x0B0C, "LETTER VOCALIC L", false),
    (0x0B0F, "LETTER E", false),
    (0x0B10, "LETTER AI", false),
    (0x0B13, "LETTER O", false),
    (0x0B14, "LETTER AU", false),
    (0x0B15, "LETTER KA", false),
    (0x0B16, "LETTER KHA", false),
    (0x0B17, "LETTER GA", false),
    (0x0B18, "LETTER GHA", false),
    (0x0B19, "LETTER NGA", false),
    (0x0B1A, "LETTER CA", false),
    (0x0B1B, "LETTER CHA", false),
    (0x0B1C, "LETTER JA", false),
    (0x0B1D, "LETTER JHA", false),
    (0x0B1E, "LETTER NYA", false),
    (0x0B1F, "LETTER TTA", false),
    (0x0B20, "LETTER TTHA", false),
    (0x0B21, "LETTER DDA", false),
    (0x0B22, "LETTER DDHA", false),
    (0x0B23, "LETTER NNA", false),
    (0x0B24, "LETTER TA", false),
    (0x0B25, "LETTER THA", false),
    (0x0B26, "LETTER DA", false),
    (0x0B27, "LETTER DHA", false),
    (0x0B28, "LETTER NA", false),
    (0x0B2A, "LETTER PA", false),
    (0x0B2B, "LETTER PHA", false),
    (0x0B2C, "LETTER BA", false),
    (0x0B2D, "LETTER BHA", false),
    (0x0B2E, "LETTER MA", false),
    (0x0B2F, "LETTER YA", false),
    (0x0B30, "LETTER RA", false),
    (0x0B32, "LETTER LA", false),
    (0x0B33, "LETTER LLA", false),
    (0x0B35, "LETTER VA", false),
    (0x0B36, "LETTER SHA", false),
    (0x0B37, "LETTER SSA", false),
    (0x0B38, "LETTER SA", false),
    (0x0B39, "LETTER HA", false),
    (0x0B3C, "SIGN NUKTA", true),
    (0x0B3D, "SIGN AVAGRAHA", false),
    (0x0B3E, "VOWEL SIGN AA", true),
    (0x0B3F, "VOWEL SIGN I", true),
    (0x0B40, "VOWEL SIGN II", true),
    (0x0B41, "VOWEL SIGN U", true),
    (0x0B42, "VOWEL SIGN UU", true),
    (0x0B43, "VOWEL SIGN VOCALIC R", true),
    (0x0B44, "VOWEL SIGN VOCALIC RR", true),
    (0x0B47, "VOWEL SIGN E", true),
    (0x0B48, "VOWEL SIGN AI", true),
    (0x0B4B, "VOWEL SIGN O", true),
    (0x0B4C, "VOWEL SIGN AU", true),
    (0x0B4D, "SIGN VIRAMA", true),
    (0x0B55, "SIGN OVERLINE", true),
    (0x0B56, "AI LENGTH MARK", true),
    (0x0B57, "AU LENGTH MARK", true),
    (0x0B5C, "LETTER RRA", false),
    (0x0B5D, "LETTER RHA", false),
    (0x0B5F, "LETTER YYA", false),
    (0x0B60, "LETTER VOCALIC RR", false),
    (0x0B61, "LETTER VOCALIC LL", false),
    (0x0B62, "VOWEL SIGN VOCALIC L", true),
    (0x0B63, "VOWEL SIGN VOCALIC LL", true),
    (0x0B66, "DIGIT ZERO", false),
    (0x0B67, "DIGIT ONE", false),
    (0x0B68, "DIGIT TWO", false),
    (0x0B69, "DIGIT THREE", false),
    (0x0B6A, "DIGIT FOUR", false),
    (0x0B6B, "DIGIT FIVE", false),
    (0x0B6C, "DIGIT SIX", false),
    (0x0B6D, "DIGIT SEVEN", false),
    (0x0B6E, "DIGIT EIGHT", false),
    (0x0B6F, "DIGIT NINE", false),
    (0x0B70, "ISSHAR", false),
    (0x0B71, "LETTER WA", false),
    (0x0B72, "FRACTION ONE QUARTER", false),
    (0x0B73, "FRACTION ONE HALF", false),
    (0x0B74, "FRACTION THREE QUARTERS", false),
    (0x0B75, "FRACTION ONE SIXTEENTH", false),
    (0x0B76, "FRACTION ONE EIGHTH", false),
    (0x0B77, "FRACTION THREE SIXTEENTHS", false),
];

/// The faces of the columns, left to right (after the control).
pub const ODIA_FACES: &[&str] = &["Nirmala UI", "Kalinga", "Noto Sans Oriya", "Noto Serif Oriya", "Oriya Sangam MN", "Arial Unicode MS"];

/// What a cell shows for one code point: the character, after KA when it is a dependent sign.
pub fn odia_cell_text(cp: u32, dependent: bool) -> String {
    let c = char::from_u32(cp).unwrap_or('\u{FFFD}');
    if dependent {
        format!("\u{0B15}{c}")
    } else {
        c.to_string()
    }
}

fn small(text: &str, bold: bool) -> Inline {
    Inline::Text(text.to_string(), RunProps { bold: Some(bold), size_half_points: Some(16), ..RunProps::default() })
}

/// The Odia diagnostic: one table, a row per assigned code point of the block, a column per face.
pub fn odia_diagnostic() -> StetDocument {
    let page = Look::Doc.page();
    // code point and name, the control, the faces, no face named, the document's own markup
    let grid: Vec<u32> = std::iter::once(1500).chain(std::iter::repeat_n(858, 2 + ODIA_FACES.len() + 1)).collect();
    let mut head = vec![cell(grid[0], vec![small("Code point and name", true)])];
    for (name, w) in std::iter::once(&CONTROL_FACE).chain(ODIA_FACES.iter()).chain(["no face named", "document's own"].iter()).zip(&grid[1..]) {
        head.push(cell(*w, vec![small(name, true)]));
    }
    let mut rows = vec![Row { cells: head, header: true, cant_split: false }];
    for (cp, name, dependent) in ODIA_BLOCK {
        let text = odia_cell_text(*cp, *dependent);
        let mut cells = vec![cell(grid[0], vec![small(&format!("U+{cp:04X} {name}{}", if *dependent { " (on KA)" } else { "" }), false)])];
        let mut at = 1;
        for face in std::iter::once(&CONTROL_FACE).chain(ODIA_FACES.iter()) {
            cells.push(cell(grid[at], vec![sample(&text, face, FontMarkup::AllSlotsAndFlag)]));
            at += 1;
        }
        let nameless = Inline::Text(text.clone(), RunProps { forced_font: Some(ForcedFont { face: String::new(), markup: FontMarkup::NoFace }), ..RunProps::default() });
        cells.push(cell(grid[at], vec![nameless]));
        cells.push(cell(grid[at + 1], vec![Inline::Text(text, RunProps::default())]));
        rows.push(Row { cells, header: false, cant_split: true });
    }
    let body = vec![
        Block::Paragraph(para("Odia diagnostic: one code point per row", Some("Heading2"))),
        Block::Paragraph(para("Each row is one character of the Odia block (U+0B01 to U+0B77). A sign that cannot stand alone is shown after KA (the first letter of the alphabet). Each column is one font, named to Word in the same way our documents name it; the first column is the control (Noto Sans, which has no Odia), then the candidates, then a column where no font is named, then a column written exactly as a real document is written today.", None)),
        Block::Paragraph(para("Please report back, row by row: which characters show an empty box, and in which columns. The quickest way is the code points that are boxes in each column (for example: Nirmala UI: U+0B35, U+0B71). If every column looks alike, that font is not installed on this machine (Word replaced it); say so, and say which Word and Windows this is.", None)),
        Block::Table(Table { indent: -108, grid, rows, bidi_visual: false }),
        Block::Paragraph(Paragraph { section: Some(Section { page, header_footer: true }), ..Paragraph::default() }),
    ];
    StetDocument {
        title: "Odia diagnostic".into(),
        label: None,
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
    fn the_odia_sample_has_a_row_per_assigned_code_point_and_a_column_per_face() {
        let doc = odia_diagnostic();
        let t = doc.body.iter().find_map(|b| if let Block::Table(t) = b { Some(t) } else { None }).unwrap();
        assert_eq!(t.rows.len(), 1 + ODIA_BLOCK.len());
        assert!(t.rows.iter().all(|r| r.cells.len() == 1 + 1 + ODIA_FACES.len() + 2));
        assert_eq!(t.grid.iter().sum::<u32>(), 9222);
        assert!(ODIA_BLOCK.iter().all(|(cp, _, _)| (0x0B01..=0x0B77).contains(cp)));
        for cp in [0x0B35, 0x0B71, 0x0B4D, 0x0B08] {
            assert!(ODIA_BLOCK.iter().any(|b| b.0 == cp), "U+{cp:04X}");
        }
        assert_eq!(odia_cell_text(0x0B4D, true), "\u{0B15}\u{0B4D}");
        assert_eq!(odia_cell_text(0x0B71, false), "\u{0B71}");
    }

    #[test]
    fn the_odia_columns_differ_only_in_the_font_slots() {
        let xml = String::from_utf8(doc_docx::package::read_parts(&stet::write(&odia_diagnostic()).unwrap()).unwrap().into_iter().find(|(n, _)| n == "word/document.xml").unwrap().1).unwrap();
        let real = r#"<w:rFonts w:ascii="Nirmala UI" w:hAnsi="Nirmala UI" w:eastAsia="Nirmala UI" w:cs="Nirmala UI" w:hint="cs"/><w:cs/><w:lang w:bidi="or-IN"/>"#;
        assert!(xml.contains(real));
        // no face named: the flag and the language, no w:rFonts
        assert!(xml.contains(r#"<w:rPr><w:cs/><w:lang w:bidi="or-IN"/></w:rPr><w:t xml:space="preserve">"#));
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
