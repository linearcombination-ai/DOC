#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The "Generated on ..." line of a DOC document: the catalog message in the label language, the time in UTC with Western digits, ISO (`YYYY-MM-DD HH:MM:SS`, 24 hour)
//! in every language (captain, 2026-12-08), the one function DOC, STET and Passages share.

use doc_l10n::{shipped_store, Approval, Labeler, Moment};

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
fn english_is_iso_with_the_message_generated_on() {
    for labeler in [Labeler::shipped(), required(), drafts()] {
        assert_eq!(line(&labeler, "en"), "Generated on 2026-12-08 15:04:09");
    }
    // 24 hour, zero padded
    let early = Moment { hour: 0, minute: 5, second: 7, ..NOW };
    let l = drafts();
    assert_eq!(l.generated_on(&l.resolve(doc_l10n::Group::Doc, "en"), &early), "Generated on 2026-12-08 00:05:07");
}

#[test]
fn the_iso_function_pads_every_part_and_is_the_one_all_three_apps_share() {
    assert_eq!(doc_l10n::iso_timestamp(2026, 1, 2, 3, 4, 5), "2026-01-02 03:04:05");
    assert_eq!(doc_l10n::iso_timestamp(2026, 12, 31, 23, 59, 59), "2026-12-31 23:59:59");
    assert_eq!(doc_l10n::iso_timestamp(999, 1, 1, 0, 0, 0), "0999-01-01 00:00:00");
    assert_eq!(NOW.iso(), "2026-12-08 15:04:09");
}

#[test]
fn a_language_with_an_approved_stet_format_no_longer_writes_the_time_as_stet_did() {
    let l = drafts();
    // the words are the draft's (DOC's own), the time is ISO like every other language's, not the day-first format STET used to have
    assert_eq!(line(&l, "fr"), "Généré le 2026-12-08 15:04:09");
    assert_eq!(line(&l, "ru"), "Создано 2026-12-08 15:04:09");
    assert_eq!(line(&l, "pt-br"), "Gerado em 2026-12-08 15:04:09");
}

#[test]
fn every_language_has_the_same_shape_and_western_digits() {
    let l = drafts();
    assert_eq!(line(&l, "zh"), "生成时间：2026-12-08 15:04:09");
    assert_eq!(line(&l, "hi"), "2026-12-08 15:04:09 को तैयार किया गया");
    // Arabic: right-to-left words, Western digits (decision G2: no Arabic-Indic digits)
    let ar = line(&l, "arb");
    assert_eq!(ar, "تاريخ الإنشاء: 2026-12-08 15:04:09");
    assert!(!ar.chars().any(|c| ('\u{0660}'..='\u{0669}').contains(&c) || ('\u{06F0}'..='\u{06F9}').contains(&c)));
    for lang in ["fa", "ur", "th", "my", "ne", "bn", "ta", "am", "km", "lo", "fr", "ru", "arb", "zh"] {
        let text = line(&l, lang);
        let stamp = text.chars().filter(char::is_ascii_digit).count();
        assert_eq!(stamp, 14, "{lang}: Western digits only, the 14 of the time: {text}");
        assert!(text.contains("2026-12-08 15:04:09"), "{lang}: {text}");
    }
}

#[test]
fn without_the_draft_setting_the_words_are_english_and_the_time_is_the_same() {
    let r = required();
    for lang in ["zh", "arb", "fr", "ru", "hi"] {
        assert_eq!(line(&r, lang), "Generated on 2026-12-08 15:04:09", "{lang}");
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
