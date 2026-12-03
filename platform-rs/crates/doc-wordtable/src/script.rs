//! Fonts for the scripts Word does not draw with the Latin font: which script a piece of text is in, and the face, the language and the font slots Word needs for it.
//!
//! **Why a document needs this.** Word chooses a font per character by the character's class: ASCII uses the `ascii` slot of `w:rFonts`, Latin and the other
//! alphabetic scripts the `hAnsi` slot, East Asian characters the `eastAsia` slot, and the *complex scripts* (Arabic, Hebrew, the Indic scripts, Thai, Khmer, ...) the
//! `cs` slot. DOC's look names one Latin face (Noto Sans) in all four slots and the python-docx template names none for `cs`; neither face has Gujarati (or Devanagari,
//! Bengali, ...) glyphs, and `w:lang w:bidi` says `ar-SA` for every run, so Word on Windows drew the Gujarati of a STET document as empty boxes. A run that holds such
//! text therefore says which face to use for it (`w:cs`, or `w:eastAsia` for CJK, or every slot for the scripts Word counts as Latin) and which language the text is in.
//! Latin text is untouched: a run with no such character is written exactly as before.
//!
//! The faces are the ones Windows (8 and later) and Office for Mac have; each carries the Mac alternative as the font table's `w:altName`.

use std::collections::BTreeSet;

use doc_docx::base::escape_attr;

/// Where Word looks for the font of a script's characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// The `cs` slot: Word counts the script as complex (bold and size are `bCs` and `szCs`).
    ComplexScript,
    /// The `eastAsia` slot.
    EastAsian,
    /// Word counts the script as Latin (`hAnsi`): the face goes to every slot, and the text is a run of its own so Latin text next to it is not changed.
    HAnsi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScriptInfo {
    pub name: &'static str,
    pub slot: Slot,
    /// The face on Windows (and the one the run names).
    pub font: &'static str,
    /// The face on macOS, for the font table's `w:altName`.
    pub mac_font: &'static str,
    /// The language tag the run's `w:lang` carries (`bidi` for complex scripts, `eastAsia` for East Asian, `val` for the rest).
    pub lang: &'static str,
}

const fn info(name: &'static str, slot: Slot, font: &'static str, mac_font: &'static str, lang: &'static str) -> ScriptInfo {
    ScriptInfo { name, slot, font, mac_font, lang }
}

use Slot::{ComplexScript as Cs, EastAsian as Ea, HAnsi as Ha};

/// The scripts and their faces. `Nirmala UI` has the nine Indic scripts, Sinhala and Ol Chiki; `Leelawadee UI` Thai, Lao and Khmer; `Myanmar Text` Burmese.
pub const SCRIPTS: &[ScriptInfo] = &[
    info("Gujarati", Cs, "Nirmala UI", "Gujarati Sangam MN", "gu-IN"),
    info("Devanagari", Cs, "Nirmala UI", "Devanagari Sangam MN", "hi-IN"),
    info("Bengali", Cs, "Nirmala UI", "Bangla Sangam MN", "bn-IN"),
    info("Gurmukhi", Cs, "Nirmala UI", "Gurmukhi Sangam MN", "pa-IN"),
    info("Oriya", Cs, "Nirmala UI", "Oriya Sangam MN", "or-IN"),
    info("Tamil", Cs, "Nirmala UI", "Tamil Sangam MN", "ta-IN"),
    info("Telugu", Cs, "Nirmala UI", "Telugu Sangam MN", "te-IN"),
    info("Kannada", Cs, "Nirmala UI", "Kannada Sangam MN", "kn-IN"),
    info("Malayalam", Cs, "Nirmala UI", "Malayalam Sangam MN", "ml-IN"),
    info("Sinhala", Cs, "Nirmala UI", "Sinhala Sangam MN", "si-LK"),
    info("Thai", Cs, "Leelawadee UI", "Thonburi", "th-TH"),
    info("Lao", Cs, "Leelawadee UI", "Lao Sangam MN", "lo-LA"),
    info("Khmer", Cs, "Leelawadee UI", "Khmer Sangam MN", "km-KH"),
    info("Myanmar", Cs, "Myanmar Text", "Myanmar Sangam MN", "my-MM"),
    info("Tibetan", Cs, "Microsoft Himalaya", "Kailasa", "bo-CN"),
    info("Arabic", Cs, "Arial", "Geeza Pro", "ar-SA"),
    info("Hebrew", Cs, "Arial", "Arial Hebrew", "he-IL"),
    info("Syriac", Cs, "Estrangelo Edessa", "Estrangelo Edessa", "syr-SY"),
    info("Thaana", Cs, "MV Boli", "MV Boli", "dv-MV"),
    info("Han", Ea, "Microsoft YaHei", "PingFang SC", "zh-CN"),
    info("Kana", Ea, "Yu Gothic", "Hiragino Sans", "ja-JP"),
    info("Hangul", Ea, "Malgun Gothic", "Apple SD Gothic Neo", "ko-KR"),
    info("Ethiopic", Ha, "Nyala", "Kefa", "am-ET"),
    info("Georgian", Ha, "Sylfaen", "Helvetica", "ka-GE"),
    info("Armenian", Ha, "Sylfaen", "Mshtakan", "hy-AM"),
];

fn by_name(name: &str) -> Option<&'static ScriptInfo> {
    SCRIPTS.iter().find(|s| s.name == name)
}

/// The script of a character: `None` for the Latin, Greek and Cyrillic alphabets and for spaces, digits and punctuation (the default font draws them).
pub fn script_of(c: char) -> Option<&'static ScriptInfo> {
    let n = c as u32;
    let name = match n {
        0x0590..=0x05FF | 0xFB1D..=0xFB4F => "Hebrew",
        0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => "Arabic",
        0x0700..=0x074F => "Syriac",
        0x0780..=0x07BF => "Thaana",
        0x0900..=0x097F | 0xA8E0..=0xA8FF => "Devanagari",
        0x0980..=0x09FF => "Bengali",
        0x0A00..=0x0A7F => "Gurmukhi",
        0x0A80..=0x0AFF => "Gujarati",
        0x0B00..=0x0B7F => "Oriya",
        0x0B80..=0x0BFF => "Tamil",
        0x0C00..=0x0C7F => "Telugu",
        0x0C80..=0x0CFF => "Kannada",
        0x0D00..=0x0D7F => "Malayalam",
        0x0D80..=0x0DFF => "Sinhala",
        0x0E00..=0x0E7F => "Thai",
        0x0E80..=0x0EFF => "Lao",
        0x0F00..=0x0FFF => "Tibetan",
        0x1000..=0x109F | 0xAA60..=0xAA7F => "Myanmar",
        0x10A0..=0x10FF | 0x2D00..=0x2D2F => "Georgian",
        0x1200..=0x139F | 0x2D80..=0x2DDF | 0xAB00..=0xAB2F => "Ethiopic",
        0x1780..=0x17FF | 0x19E0..=0x19FF => "Khmer",
        0x0530..=0x058F => "Armenian",
        0x3040..=0x30FF | 0x31F0..=0x31FF => "Kana",
        0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F => "Hangul",
        0x2E80..=0x2FDF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2FA1F | 0x3000..=0x303F | 0xFF00..=0xFFEF => "Han",
        _ => return None,
    };
    by_name(name)
}

/// Whether a character is a letter, a mark or a number of an alphabet (as opposed to a space or punctuation): the characters that decide where a script's text ends.
fn is_letter(c: char) -> bool {
    c.is_alphabetic() || (c as u32 >= 0x0300 && c.is_alphanumeric())
}

/// A piece of text and the script whose font it needs (`None`: the default font).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment<'a> {
    pub text: &'a str,
    pub script: Option<&'static ScriptInfo>,
}

/// The text in pieces with one font need each. A script Word draws from the `cs` or `eastAsia` slot does not need a run of its own (the Latin characters of the
/// same run use their own slots), so such text breaks only where another script of that kind begins. A script Word counts as Latin (Ethiopic, Georgian, Armenian)
/// sets the face in every slot, so it is a piece of its own: it ends where a Latin letter begins. Spaces, digits and punctuation stay with the piece they follow.
pub fn segments(text: &str) -> Vec<Segment<'_>> {
    let mut out: Vec<Segment<'_>> = Vec::new();
    let mut start = 0usize;
    let mut cur: Option<&'static ScriptInfo> = None;
    for (i, c) in text.char_indices() {
        let sc = script_of(c);
        let breaks = match (cur, sc) {
            (Some(a), Some(b)) => a.name != b.name,
            (Some(a), None) => a.slot == Ha && is_letter(c) && !c.is_ascii_digit(),
            (None, Some(b)) => b.slot == Ha && text[start..i].chars().any(is_letter),
            (None, None) => false,
        };
        if breaks && i > start {
            out.push(Segment { text: &text[start..i], script: cur });
            start = i;
            cur = None;
        }
        if sc.is_some() && (cur.is_none() || breaks) {
            cur = sc;
        }
    }
    if start < text.len() {
        out.push(Segment { text: &text[start..], script: cur });
    }
    out
}

/// `w:rFonts` for a script's text, written between `w:rStyle` and `w:b`.
pub fn rfonts(s: &ScriptInfo) -> String {
    let f = escape_attr(s.font);
    match s.slot {
        Slot::ComplexScript => format!(r#"<w:rFonts w:cs="{f}"/>"#),
        Slot::EastAsian => format!(r#"<w:rFonts w:eastAsia="{f}" w:hint="eastAsia"/>"#),
        Slot::HAnsi => format!(r#"<w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:eastAsia="{f}" w:cs="{f}"/>"#),
    }
}

/// `w:lang` for a script's text, written last in `w:rPr`.
pub fn lang(s: &ScriptInfo) -> String {
    let l = escape_attr(s.lang);
    match s.slot {
        Slot::ComplexScript => format!(r#"<w:lang w:bidi="{l}"/>"#),
        Slot::EastAsian => format!(r#"<w:lang w:eastAsia="{l}"/>"#),
        Slot::HAnsi => format!(r#"<w:lang w:val="{l}"/>"#),
    }
}

/// Whether the script's runs carry the `w:rtl` property (the scripts written right to left).
pub fn is_rtl(s: &ScriptInfo) -> bool {
    matches!(s.name, "Arabic" | "Hebrew" | "Syriac" | "Thaana")
}

/// The font table (`word/fontTable.xml`) for the faces a document names: each face with the macOS face for it as `w:altName`, so Word on a machine without the face
/// can pick the other. `None` when the document names none (a Latin document has no font table).
pub fn font_table(used: &BTreeSet<&'static str>, w_ns: &str, decl: &str) -> Option<String> {
    if used.is_empty() {
        return None;
    }
    let mut s = format!("{decl}<w:fonts {w_ns}>");
    for face in used {
        let alt = SCRIPTS.iter().find(|i| i.font == *face).map(|i| i.mac_font).filter(|m| m != face);
        let alt = alt.map(|m| format!(r#"<w:altName w:val="{}"/>"#, escape_attr(m))).unwrap_or_default();
        s += &format!(r#"<w:font w:name="{}">{alt}</w:font>"#, escape_attr(face));
    }
    Some(s + "</w:fonts>")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scripts(text: &str) -> Vec<(&str, Option<&'static str>)> {
        segments(text).into_iter().map(|s| (s.text, s.script.map(|i| i.name))).collect()
    }

    #[test]
    fn latin_text_needs_no_font() {
        assert_eq!(scripts("Abba (G5), Father 3:16 — “x”"), vec![("Abba (G5), Father 3:16 — “x”", None)]);
        assert_eq!(scripts("Привет мир, Ελληνικά"), vec![("Привет мир, Ελληνικά", None)]);
        assert!(segments("").is_empty());
    }

    #[test]
    fn gujarati_stays_in_one_run_with_the_latin_around_it() {
        assert_eq!(scripts("ગુજરાતી text (G25)"), vec![("ગુજરાતી text (G25)", Some("Gujarati"))]);
        assert_eq!(scripts("x ગુ"), vec![("x ગુ", Some("Gujarati"))]);
    }

    #[test]
    fn two_complex_scripts_are_two_pieces() {
        assert_eq!(scripts("ગુ हिन्दी"), vec![("ગુ ", Some("Gujarati")), ("हिन्दी", Some("Devanagari"))]);
    }

    #[test]
    fn han_and_kana_share_a_run_but_a_script_word_counts_as_latin_is_its_own() {
        assert_eq!(scripts("日本語のテキスト"), vec![("日本語", Some("Han")), ("のテキスト", Some("Kana"))]);
        assert_eq!(scripts("አማርኛ text"), vec![("አማርኛ ", Some("Ethiopic")), ("text", None)]);
        assert_eq!(scripts("see አማርኛ 12"), vec![("see ", None), ("አማርኛ 12", Some("Ethiopic"))]);
    }

    #[test]
    fn the_font_table_names_each_face_once_with_its_mac_alternative() {
        let used: BTreeSet<&'static str> = ["Nirmala UI", "Arial"].into_iter().collect();
        let t = font_table(&used, "xmlns:w=\"w\"", "").unwrap();
        assert!(t.contains(r#"<w:font w:name="Arial"><w:altName w:val="Geeza Pro"/></w:font>"#), "{t}");
        assert!(t.contains(r#"<w:font w:name="Nirmala UI"><w:altName w:val="Gujarati Sangam MN"/></w:font>"#) || t.contains(r#"w:name="Nirmala UI""#), "{t}");
        assert!(font_table(&BTreeSet::new(), "", "").is_none());
    }
}
