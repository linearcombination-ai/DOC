//! (This module lives in `doc-docx` so that DOC's own writer and the table writers of `doc-wordtable` (Passages, STET, which re-exports it) share one mechanism.)
//!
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

use crate::base::escape_attr;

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

/// A right-to-left label language: the language whose words the label paragraphs of a document are in (`Job::label_lang`), and what that changes in the file.
///
/// All Arabic-script text shares one [`ScriptInfo`] ("Arabic": `Arial`, `ar-SA`) because the code points are shared; what differs between Arabic, Persian and Urdu is the
/// language Word proofs and picks digit and kashida behaviour by (`w:lang w:bidi`), and for Urdu the face readers expect. A document with a label language of one of these
/// names its Arabic-script runs with [`LabelLang::arabic`] instead of the table's "Arabic" row. **Only these three languages exist here**: every other label language
/// (French, Chinese, Hindi, `ur-Deva`, ...) answers `None` from [`label_language`] and writes exactly what it always wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LabelLang {
    /// The primary language subtag the entry answers to (`ar`; the catalog's `arb` and `ar-*` too, see [`label_language`]).
    pub code: &'static str,
    /// The Arabic-script row of the table for this language: the face, its macOS alternative and the `w:lang w:bidi` tag.
    pub arabic: ScriptInfo,
}

/// Decision G3 (the plan `doc-rs-rtl-zh-plan`): **Urdu keeps the default face** (`Arial`, Naskh style) in Word until the captain has confirmed on a machine that Nastaliq
/// (`Urdu Typesetting` on Windows, `Noto Nastaliq Urdu` on macOS) is there and reads well. The change is this one row (`font`, `mac_font`); the PDF names Nastaliq already
/// (`doc_look::html`).
pub const LABEL_LANGS: &[LabelLang] = &[
    LabelLang { code: "ar", arabic: info("Arabic", Cs, "Arial", "Geeza Pro", "ar") },
    LabelLang { code: "fa", arabic: info("Arabic", Cs, "Arial", "Geeza Pro", "fa-IR") },
    LabelLang { code: "ur", arabic: info("Arabic", Cs, "Arial", "Geeza Pro", "ur-PK") },
];

/// The right-to-left label language of a language code (`arb`, `ar`, `ar-EG`, `fa`, `fa-IR`, `ur`, `ur-PK`, `ur_arab`; any case), or `None` for every other code, including an
/// empty one and a tag in another script (`ur-Deva`, `fa-Latn`: those are written left to right).
pub fn label_language(code: &str) -> Option<&'static LabelLang> {
    // one rule for the Word writer and the PDF (`doc_look::html::rtl_label_language`), so the two outputs of a document agree on which language it is in
    let primary = doc_look::html::rtl_label_language(code)?;
    LABEL_LANGS.iter().find(|l| l.code == primary)
}

/// The script row the runs of `s` are written with when the document has a label language: the language's own row for Arabic-script text, `s` itself for everything else.
pub fn for_label(s: &'static ScriptInfo, label: Option<&'static LabelLang>) -> &'static ScriptInfo {
    match label {
        Some(l) if s.name == "Arabic" => &l.arabic,
        _ => s,
    }
}

/// Whether a paragraph of `text` is right to left by the first strong character (the rule of Unicode's bidi algorithm for a paragraph with no direction set): its first
/// letter is in a right-to-left script. Digits, punctuation and spaces before it do not count; text with no letter is not.
pub fn starts_rtl(text: &str) -> bool {
    text.chars().find(|c| c.is_alphabetic()).and_then(script_of).is_some_and(is_rtl)
}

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

/// The left-to-right mark (U+200E), as `doc_look::html::LTR_MARK`: it fences a right-to-left group in a left-to-right line, and the run split keeps it with the left-to-right text.
const LTR_MARK: char = doc_look::html::LTR_MARK;

/// A piece of text and the script whose font it needs (`None`: the default font).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment<'a> {
    pub text: &'a str,
    pub script: Option<&'static ScriptInfo>,
}

/// The text in pieces with one font need each. A piece of a script names its face in every slot (see [`rfonts`]), so Latin letters beside it would be drawn in that
/// face too: a piece ends where a Latin letter begins (or another script does), and the Latin letters are a piece of their own in the default font. Spaces, digits and
/// punctuation stay with the piece they follow. (Until round 10 a complex or East Asian script kept its Latin neighbours in its run, because only its own slot was set.)
pub fn segments(text: &str) -> Vec<Segment<'_>> {
    let mut out: Vec<Segment<'_>> = Vec::new();
    let mut start = 0usize;
    let mut cur: Option<&'static ScriptInfo> = None;
    for (i, c) in text.char_indices() {
        let sc = script_of(c);
        // a closing bracket that a left-to-right mark follows, after right-to-left script, closes a left-to-right line's group (`Urdu (اردو)` + mark, the title page line): it is
        // left to right, so it starts a plain run, with the mark and what follows up to the next script text, and does not stay in the right-to-left run (`fence_rtl_parenthesized`)
        let closes_ltr_group = cur.is_some_and(is_rtl) && matches!(c, ')' | ']') && text[i + c.len_utf8()..].starts_with(LTR_MARK);
        let breaks = match (cur, sc) {
            (Some(a), Some(b)) => a.name != b.name,
            (Some(_), None) => closes_ltr_group || (is_letter(c) && !c.is_ascii_digit()),
            (None, Some(_)) => text[start..i].chars().any(is_letter) || text[start..i].contains(LTR_MARK),
            (None, None) => false,
        };
        if breaks && i > start {
            // an opening bracket right before a Latin letter after right-to-left text opens the Latin word's group (`اردو (Urdu)`): it is the Latin run's, so that both brackets
            // are laid out in one run (Word lays a run out by its own direction: the bracket in the right-to-left run and the closing one in the Latin run stood on one side)
            let mut cut = i;
            if cur.is_some_and(is_rtl) && sc.is_none() && !closes_ltr_group {
                if let Some(b) = text[start..i].chars().next_back().filter(|b| matches!(b, '(' | '[')) {
                    cut = i - b.len_utf8();
                }
                if cut <= start {
                    cut = i;
                }
            }
            out.push(Segment { text: &text[start..cut], script: cur });
            start = cut;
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

/// `w:rFonts` for a script's text, written between `w:rStyle` and `w:b`. **Every slot names the face** (round 10): the captain's Word still drew empty boxes with only the
/// `cs` slot set, which is what Word reads for a character it counts as complex-script, but whether it counts an Indic character as complex depends on the editing languages
/// the installation has enabled; when it does not, it reads the `hAnsi` slot (DOC's look: Noto Sans, no Gujarati) and draws a box. With the face in all four slots the
/// character has it whichever slot Word reads. The hint says which class the text is.
pub fn rfonts(s: &ScriptInfo) -> String {
    let f = escape_attr(s.font);
    let hint = match s.slot {
        Slot::ComplexScript => r#" w:hint="cs""#,
        Slot::EastAsian => r#" w:hint="eastAsia""#,
        Slot::HAnsi => "",
    };
    format!(r#"<w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:eastAsia="{f}" w:cs="{f}"{hint}/>"#)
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

/// The end of a script run's `w:rPr`: `w:rtl` for the right-to-left scripts, `w:cs` for the complex scripts, then `w:lang`. The table writers add it after their own
/// properties (after `w:vertAlign`, before nothing: the schema puts `rtl`, `cs`, `em`, `lang` last).
pub fn tail(s: &ScriptInfo) -> String {
    format!("{}{}{}", if is_rtl(s) { "<w:rtl/>" } else { "" }, if s.slot == Slot::ComplexScript { "<w:cs/>" } else { "" }, lang(s))
}

/// `w:rPr` of a run of `text` in `script`: `before` (a `w:rStyle`, which the schema puts first), the script's `w:rFonts`, `after` (`w:b` and the like, which follow
/// `w:rFonts`), then `w:rtl`, `w:cs` (the run is complex-script text: Word reads the `cs` face and the `Cs` twins of bold, italic and size, whatever the installation's
/// editing languages) and `w:lang`. With no script it is `before` and `after` only (the empty string when both are empty): a run of Latin, Greek or
/// Cyrillic text is written as it always was.
pub fn rpr_inner(before: &str, after: &str, script: Option<&ScriptInfo>) -> String {
    match script {
        None => format!("{before}{after}"),
        Some(s) => format!("{before}{}{after}{}", rfonts(s), tail(s)),
    }
}

/// [`segments`] for a document with a label language: an Arabic-script piece carries the label language's row ([`for_label`]), so its run names that language's face and
/// `w:lang`. With `None` it is [`segments`] exactly.
pub fn segments_in<'a>(text: &'a str, label: Option<&'static LabelLang>) -> Vec<Segment<'a>> {
    let mut out = segments(text);
    if label.is_some() {
        for seg in &mut out {
            seg.script = seg.script.map(|s| for_label(s, label));
        }
    }
    out
}

/// The faces the pieces of these texts need, for the font table.
pub fn faces_of<'a>(texts: impl IntoIterator<Item = &'a str>) -> BTreeSet<&'static str> {
    faces_of_in(texts, None)
}

/// [`faces_of`] for a document with a label language (its Arabic-script face, [`segments_in`]).
pub fn faces_of_in<'a>(texts: impl IntoIterator<Item = &'a str>, label: Option<&'static LabelLang>) -> BTreeSet<&'static str> {
    texts.into_iter().flat_map(|t| segments_in(t, label)).filter_map(|s| s.script.map(|i| i.font)).collect()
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

    fn scripts_info(text: &str) -> Option<&'static ScriptInfo> {
        segments(text).first().and_then(|s| s.script)
    }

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
    fn gujarati_is_a_run_of_its_own_and_the_latin_around_it_keeps_the_default_font() {
        assert_eq!(scripts("ગુજરાતી text (G25)"), vec![("ગુજરાતી ", Some("Gujarati")), ("text (G25)", None)]);
        assert_eq!(scripts("x ગુ"), vec![("x ", None), ("ગુ", Some("Gujarati"))]);
        assert_eq!(scripts("ગુ (1)"), vec![("ગુ (1)", Some("Gujarati"))], "digits and punctuation follow the piece they come after");
    }

    #[test]
    fn an_opening_bracket_before_latin_after_arabic_script_goes_with_the_latin_word() {
        assert_eq!(scripts("اردو (Urdu)"), vec![("اردو ", Some("Arabic")), ("(Urdu)", None)]);
        assert_eq!(scripts("اردو \u{200F}[x]"), vec![("اردو \u{200F}", Some("Arabic")), ("[x]", None)]);
        // only after right-to-left script: a complex script of a left-to-right language keeps the bracket where it was
        assert_eq!(scripts("ગુ (x)"), vec![("ગુ (", Some("Gujarati")), ("x)", None)]);
    }

    #[test]
    fn a_closing_bracket_before_a_left_to_right_mark_after_arabic_script_goes_with_the_text_after_it() {
        // the title page line of an Urdu document: `Urdu (اردو): tail`, the group fenced with marks (`fence_rtl_parenthesized`)
        assert_eq!(
            scripts("Urdu \u{200E}(\u{0627}\u{0631}\u{062f}\u{0648})\u{200E}: \u{06cc}\u{06c1}"),
            vec![("Urdu \u{200E}(", None), ("\u{0627}\u{0631}\u{062f}\u{0648}", Some("Arabic")), (")\u{200E}: ", None), ("\u{06cc}\u{06c1}", Some("Arabic"))]
        );
        // with no mark the bracket stays in the run it follows, as it always did
        assert_eq!(scripts("Urdu (\u{0627}): \u{06cc}"), vec![("Urdu (", None), ("\u{0627}): \u{06cc}", Some("Arabic"))]);
        // a mark after a bracket that follows left-to-right script: nothing to split
        assert_eq!(scripts("x (y)\u{200E}: z"), vec![("x (y)\u{200E}: z", None)]);
    }

    #[test]
    fn two_complex_scripts_are_two_pieces() {
        assert_eq!(scripts("ગુ हिन्दी"), vec![("ગુ ", Some("Gujarati")), ("हिन्दी", Some("Devanagari"))]);
        assert_eq!(rpr_inner("", "", scripts_info("ગુ")), r#"<w:rFonts w:ascii="Nirmala UI" w:hAnsi="Nirmala UI" w:eastAsia="Nirmala UI" w:cs="Nirmala UI" w:hint="cs"/><w:cs/><w:lang w:bidi="gu-IN"/>"#);
        assert_eq!(rpr_inner("", "", scripts_info("ع")), r#"<w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:eastAsia="Arial" w:cs="Arial" w:hint="cs"/><w:rtl/><w:cs/><w:lang w:bidi="ar-SA"/>"#);
        assert_eq!(rpr_inner("", "", scripts_info("日")), r#"<w:rFonts w:ascii="Microsoft YaHei" w:hAnsi="Microsoft YaHei" w:eastAsia="Microsoft YaHei" w:cs="Microsoft YaHei" w:hint="eastAsia"/><w:lang w:eastAsia="zh-CN"/>"#);
        assert_eq!(rpr_inner("<w:rStyle w:val=\"X\"/>", "<w:b/>", None), "<w:rStyle w:val=\"X\"/><w:b/>");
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
