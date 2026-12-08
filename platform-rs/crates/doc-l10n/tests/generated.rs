#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The "Generated on ..." line of a DOC document: the catalog message in the label language, the time in UTC with Western digits, in the language's approved STET date
//! format when it has one (English month/day/year, `fr` `bg` ... day first, all 24 hour), else the ISO format Passages prints.

use doc_l10n::{shipped_store, Approval, Labeler, Moment, ISO_FORMAT};

const NOW: Moment = Moment { year: 2026, month: 12, day: 8, hour: 15, minute: 4, second: 9 };

fn drafts() -> Labeler {
    Labeler::with_store(shipped_store(Approval::Draft))
}

fn required() -> Labeler {
    Labeler::with_store(shipped_store(Approval::Required))
}

fn line(labeler: &Labeler, lang: &str) -> String {
    labeler.generated_on(&labeler.resolve(doc_l10n::Group::Doc, lang), &NOW)
}

#[test]
fn english_is_the_stet_format_with_the_message_generated_on() {
    for labeler in [Labeler::shipped(), required(), drafts()] {
        assert_eq!(line(&labeler, "en"), "Generated on 12/08/2026 15:04:09");
    }
    // 24 hour, zero padded
    let early = Moment { hour: 0, minute: 5, second: 7, ..NOW };
    let l = drafts();
    assert_eq!(l.generated_on(&l.resolve(doc_l10n::Group::Doc, "en"), &early), "Generated on 12/08/2026 00:05:07");
}

#[test]
fn a_language_with_an_approved_stet_format_writes_the_time_as_stet_does() {
    let l = drafts();
    // the words are the draft's (DOC's own), the time is STET's approved format for the language
    assert_eq!(line(&l, "fr"), "Généré le 08/12/2026 15:04:09");
    assert_eq!(line(&l, "ru"), "Создано 08.12.2026 15:04:09");
    assert_eq!(l.date_format(&l.resolve(doc_l10n::Group::Doc, "pt-br")), "%d/%m/%Y %H:%M:%S");
}

#[test]
fn every_other_language_has_the_iso_format_and_western_digits() {
    let l = drafts();
    assert_eq!(line(&l, "zh"), "生成时间：2026-12-08 15:04:09");
    assert_eq!(line(&l, "hi"), "2026-12-08 15:04:09 को तैयार किया गया");
    // Arabic: right-to-left words, Western digits (decision G2: no Arabic-Indic digits)
    let ar = line(&l, "arb");
    assert_eq!(ar, "تاريخ الإنشاء: 2026-12-08 15:04:09");
    assert!(!ar.chars().any(|c| ('\u{0660}'..='\u{0669}').contains(&c) || ('\u{06F0}'..='\u{06F9}').contains(&c)));
    for lang in ["fa", "ur", "th", "my", "ne", "bn", "ta", "am", "km", "lo"] {
        let text = line(&l, lang);
        let stamp = text.chars().filter(char::is_ascii_digit).count();
        assert_eq!(stamp, 14, "{lang}: Western digits only, the 14 of the time: {text}");
        assert!(text.contains("2026-12-08 15:04:09"), "{lang}: {text}");
    }
    assert_eq!(l.date_format(&l.resolve(doc_l10n::Group::Doc, "zh")), ISO_FORMAT);
}

#[test]
fn without_the_draft_setting_the_words_and_the_format_are_english() {
    let r = required();
    for lang in ["zh", "arb", "fr", "ru", "hi"] {
        assert_eq!(line(&r, lang), "Generated on 12/08/2026 15:04:09", "{lang}");
    }
}

#[test]
fn every_draft_carries_the_message_with_its_one_placeholder_and_a_short_sentence() {
    // 37 languages drafted: DOC's own words, read only under the draft setting; the sentence is short enough for the footer's right-hand box (23 characters at most today)
    let l = drafts();
    let mut found = 0;
    for lang in ["am", "arb", "as", "bn", "ceb", "es-419", "fa", "fr", "gu", "ha", "hi", "id", "ilo", "km", "kn", "lo", "ml", "mr", "my", "ne", "nl", "or", "pa", "plt", "pmy", "pt-br", "ru", "sw", "ta", "te", "th", "tl", "tpi", "ur-deva", "ur", "vi", "zh"] {
        let set = l.resolve(doc_l10n::Group::Doc, lang);
        assert!(!set.is_english(), "{lang} has a draft set");
        let words = set.fmt("doc_generated_on", &[("timestamp", "".into())]);
        assert_ne!(words, "Generated on ", "{lang}: the draft is not the English sentence");
        assert!(words.chars().count() <= 24, "{lang}: {words:?} is too long for the footer");
        found += 1;
    }
    assert_eq!(found, 37);
}

#[test]
fn strftime_directives() {
    assert_eq!(doc_l10n::strftime("%d.%m.%Y 100%% %H:%M:%S %q", &NOW), "08.12.2026 100% 15:04:09 %q");
}
