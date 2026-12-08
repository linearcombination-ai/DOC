#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The sentences of the in-document note about a chapter whose source text has a problem a reader can see (task `doc-rs-findings-notes-doc`): the captain's English wording,
//! read outside every label group, a machine draft only under the approval switch `draft`, never a tool's name, and a version that follows the words (the cache key).

use std::fs;
use std::path::Path;

use doc_l10n::{shipped_store, Approval, Group, Labeler, SourceNoteWords, SOURCE_NOTE_IDS};

fn on() -> Labeler {
    Labeler::with_store(shipped_store(Approval::Draft))
}

fn off() -> Labeler {
    Labeler::with_store(shipped_store(Approval::Required))
}

const GENERAL: &str = "This comes from the source resource, not from DOC. DOC printed the text as the resource has it.";
const RUN_TOGETHER: &str = "Some verse numbers in this book are not written in the form the text format requires, so some verses are printed run together.";
const NO_NUMBERS: &str = "The verse numbers of this chapter are not marked in the source text, so it is printed without them.";
const IRREGULAR: &str = "Some verses of this chapter are missing, repeated or out of order in the source text.";
const UNCLOSED: &str = "A note in this chapter is not closed in the source text, so the text after it is printed in the note, not in the verse.";

fn draft_languages() -> Vec<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("catalog/draft");
    let mut v: Vec<String> = fs::read_dir(dir).unwrap().flatten().filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".states.json").map(str::to_string)).collect();
    v.sort();
    v
}

#[test]
fn the_english_words_are_the_captains_wording_and_name_no_tool() {
    let en = off().source_note_words("en");
    assert_eq!((en.general.as_str(), en.run_together.as_str(), en.no_verse_numbers.as_str(), en.irregular.as_str(), en.unclosed_note.as_str()), (GENERAL, RUN_TOGETHER, NO_NUMBERS, IRREGULAR, UNCLOSED));
    assert!(!en.draft && en.language == "en");
    // an English tag, an empty one and a language the catalog does not know all answer in English
    for tag in ["", "en-GB", "xx"] {
        assert_eq!(off().source_note_words(tag).general, GENERAL, "{tag}");
        assert_eq!(on().source_note_words(tag).run_together, RUN_TOGETHER, "{tag}");
        assert_eq!(on().source_note_words(tag).language, "en", "{tag}");
    }
    // neutral: no tool, no "error", "bug" or "fix"
    for text in [GENERAL, RUN_TOGETHER, NO_NUMBERS, IRREGULAR, UNCLOSED] {
        let lower = text.to_lowercase();
        for word in ["sefer", "kitchen", "error", "bug", "fix", "wrong", "mistake", "repair", "never", "lost"] {
            assert!(!lower.contains(word), "{word} in {text}");
        }
    }
    // the ids are the catalog's; nothing but DOC's own words
    for id in SOURCE_NOTE_IDS {
        assert!(doc_l10n::store().english().get(id).is_some_and(|e| e.message.plain().is_some()), "{id}");
    }
}

#[test]
fn the_note_is_the_general_sentence_and_one_sentence_per_effect_in_the_order_of_the_captain() {
    let w = off().source_note_words("en");
    assert_eq!(w.note(false, false, false, false), None);
    assert_eq!(w.note(true, false, false, false).unwrap(), format!("{GENERAL} {RUN_TOGETHER}"));
    assert_eq!(w.note(false, true, false, false).unwrap(), format!("{GENERAL} {NO_NUMBERS}"));
    assert_eq!(w.note(false, false, true, false).unwrap(), format!("{GENERAL} {IRREGULAR}"));
    assert_eq!(w.note(false, false, false, true).unwrap(), format!("{GENERAL} {UNCLOSED}"));
    // two effects: a second sentence, run together first, no numbers second, irregular third, the unclosed note last
    assert_eq!(w.note(true, true, false, false).unwrap(), format!("{GENERAL} {RUN_TOGETHER} {NO_NUMBERS}"));
    assert_eq!(w.note(true, false, true, false).unwrap(), format!("{GENERAL} {RUN_TOGETHER} {IRREGULAR}"));
    assert_eq!(w.note(false, true, true, false).unwrap(), format!("{GENERAL} {NO_NUMBERS} {IRREGULAR}"));
    assert_eq!(w.note(true, false, false, true).unwrap(), format!("{GENERAL} {RUN_TOGETHER} {UNCLOSED}"));
    assert_eq!(w.note(false, false, true, true).unwrap(), format!("{GENERAL} {IRREGULAR} {UNCLOSED}"));
    assert_eq!(w.note(true, true, true, false).unwrap(), format!("{GENERAL} {RUN_TOGETHER} {NO_NUMBERS} {IRREGULAR}"));
    // all four: one note, the general sentence once, the four effects in order
    assert_eq!(w.note(true, true, true, true).unwrap(), format!("{GENERAL} {RUN_TOGETHER} {NO_NUMBERS} {IRREGULAR} {UNCLOSED}"));
    assert_eq!(w.note(true, true, true, true).unwrap().matches(GENERAL).count(), 1);
}

#[test]
fn the_sentences_are_read_outside_every_label_group() {
    // a language with approved labels must not lose them because these four have no approved translation: they are in no group
    for group in [Group::Doc, Group::Passages, Group::Stet] {
        for id in SOURCE_NOTE_IDS {
            assert!(!group.prefixes().iter().any(|p| id.starts_with(p)), "{group:?} {id}");
        }
    }
}

#[test]
fn a_draft_is_read_only_under_the_switch_and_moves_the_version() {
    let required = off();
    let draft = on();
    let en = required.source_note_words("en");
    for lang in draft_languages() {
        let lang = lang.as_str();
        let hidden = required.source_note_words(lang);
        assert_eq!(hidden.general, GENERAL, "{lang}: with the switch off the words are English");
        assert!(!hidden.draft && hidden.language == "en", "{lang}");
        assert_eq!(hidden.version(), en.version(), "{lang}: the same words, the same version");
        let shown = draft.source_note_words(lang);
        assert!(shown.draft, "{lang}: the machine draft is marked");
        assert_ne!(shown.general, GENERAL, "{lang}");
        for text in [&shown.general, &shown.run_together, &shown.no_verse_numbers, &shown.irregular, &shown.unclosed_note] {
            assert!(!text.trim().is_empty(), "{lang}");
            assert!(!text.contains('{') && !text.contains('}'), "{lang}: no placeholder in {text}");
        }
        assert_ne!(shown.version(), en.version(), "{lang}: the draft's key is its own");
    }
    let fr = draft.source_note_words("fr");
    assert_eq!(fr.language, "fr");
    assert!(fr.general.starts_with("Cela vient de la ressource source"), "{}", fr.general);
    assert_eq!(fr.note(false, true, false, false).unwrap(), format!("{} {}", fr.general, fr.no_verse_numbers));
    // two languages never share a version, and a changed sentence is another version
    assert_ne!(draft.source_note_words("fr").version(), draft.source_note_words("es-419").version());
    let mut changed: SourceNoteWords = en.clone();
    changed.irregular.push('!');
    assert_ne!(changed.version(), en.version());
    assert_eq!(en.version().len(), 8);
}

#[test]
fn chinese_joins_its_sentences_without_a_space_and_the_others_with_one() {
    let zh = on().source_note_words("zh");
    assert_eq!(zh.language, "zh");
    assert_eq!(zh.joiner(), "");
    assert_eq!(zh.note(true, false, false, false).unwrap(), format!("{}{}", zh.general, zh.run_together));
    assert!(zh.general.ends_with('。') && zh.run_together.ends_with('。'));
    for lang in ["fr", "th", "arb", "ur", "my"] {
        assert_eq!(on().source_note_words(lang).joiner(), " ", "{lang}");
    }
}

#[test]
fn the_right_to_left_drafts_are_arabic_script_without_invisible_characters() {
    for lang in ["arb", "fa", "ur"] {
        let w = on().source_note_words(lang);
        for text in [&w.general, &w.run_together, &w.no_verse_numbers, &w.irregular, &w.unclosed_note] {
            assert!(text.chars().any(|c| ('\u{600}'..='\u{6ff}').contains(&c)), "{lang}: {text}");
            for c in text.chars() {
                let invisible = matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206f}' | '\u{feff}');
                assert!(!invisible || (lang == "fa" && c == '\u{200c}') || c == '\u{2068}' || c == '\u{2069}', "{lang}: U+{:04X} in {text}", c as u32);
            }
        }
    }
}

#[test]
fn no_draft_names_a_tool_or_says_error() {
    // DOC's own words only: the same neutral rule in every language, by the Latin-script names a draft could carry over from a tool
    for lang in draft_languages() {
        let w = on().source_note_words(&lang);
        for text in [&w.general, &w.run_together, &w.no_verse_numbers, &w.irregular, &w.unclosed_note] {
            let lower = text.to_lowercase();
            assert!(!lower.contains("sefer") && !lower.contains("kitchen"), "{lang}: {text}");
            assert!(text.contains("DOC") == (text == &w.general), "{lang}: DOC is named in the general sentence only: {text}");
        }
    }
}
