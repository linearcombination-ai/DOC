#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Plural categories: ICU4X (what the Rust side formats with) against the browser's `Intl.PluralRules` for every language of the gateway set, over 0..=200.
//! The browser's side is a committed table written from Node by `ci/gen_plural_table.mjs` (checked in CI), so this test needs no Node.
//!
//! A difference is **reported, never hidden**: the test prints each one (`--nocapture`), fails on any that is not in `KNOWN` below, and fails on a `KNOWN` entry
//! that no longer differs. `KNOWN` is the list of differences found, each with its reason; it is empty when the two agree.

use doc_l10n::{Arg, Message, PLURAL_ALIASES};
use icu_locale_core::Locale;
use icu_plurals::{PluralCategory, PluralRules};
use serde_json::Value;

/// (language, why): differences between the Rust side and the browser table that were found and are understood. Only a difference of CLDR data versions is left.
const KNOWN: &[(&str, &str)] = &[
    ("vi", "ICU4X 2.4 (newer CLDR) gives Vietnamese `one` for 0 and 1; Node 18 (CLDR 42) gives `other`. A data-version difference, not a tag one (captain, 2026-12-05: leave it noted). The table was written with Node 18.19 (ICU 74); a newer Node may agree with ICU4X here: regenerate with `node ci/gen_plural_table.mjs` on a current Node and re-examine this entry (not wired into CI, whose Node 22 would move the table without anyone reading the difference)"),
];

fn table() -> Value {
    serde_json::from_str(include_str!("fixtures/plural_categories.json")).unwrap()
}

fn letter(c: PluralCategory) -> char {
    match c {
        PluralCategory::Zero => 'z',
        PluralCategory::One => 'o',
        PluralCategory::Two => 't',
        PluralCategory::Few => 'f',
        PluralCategory::Many => 'm',
        PluralCategory::Other => 'x',
    }
}

/// The categories of 0..=limit for a tag, as the table writes them, from **the way the Rust side formats** (`doc_l10n::Message`: ICU4X's rules behind the plural-locale aliases and the hand-written Malagasy rule).
fn ours(tag: &str, limit: u64) -> String {
    let m = Message::new("{n, plural, zero{z} one{o} two{t} few{f} many{m} other{x}}");
    (0..=limit).map(|n| m.format(tag, &[("n", Arg::Int(n as i64))]).unwrap().chars().next().unwrap()).collect()
}

/// The same from ICU4X alone, under the tag as it is (no alias, no hand rule): what the Rust side would say without them.
fn icu4x(tag: &str, limit: u64) -> String {
    let locale: Locale = tag.parse().unwrap();
    let rules = PluralRules::try_new_cardinal((&locale).into()).unwrap();
    (0..=limit).map(|n| letter(rules.category_for(n))).collect()
}

#[test]
fn the_table_covers_the_whole_gateway_set() {
    let t = table();
    let flags: Value = serde_json::from_str(include_str!("../catalog/gateway_flags.json")).unwrap();
    let aliases: Value = serde_json::from_str(include_str!("../catalog/gateway_aliases.json")).unwrap();
    let mut want: Vec<&String> = flags["flags"].as_object().unwrap().keys().chain(aliases["members_added"].as_object().unwrap().keys()).collect();
    want.sort();
    let have: Vec<&String> = t["languages"].as_object().unwrap().keys().collect();
    assert_eq!(have, want, "ci/gen_plural_table.mjs writes a row for every member of the set (flagged or added); regenerate it after a flag refresh");
    assert_eq!(t["limit"], 200);
    assert_eq!(want.len(), 38);
}

#[test]
fn icu4x_and_the_browser_agree_for_every_language_of_the_set() {
    let t = table();
    let limit = t["limit"].as_u64().unwrap();
    let mut differing: Vec<(String, String)> = Vec::new();
    for (lang, row) in t["languages"].as_object().unwrap() {
        let browser = row["categories"].as_str().unwrap();
        let ours = ours(lang, limit);
        assert_eq!(browser.len() as u64, limit + 1);
        if ours != browser {
            let n = ours.chars().zip(browser.chars()).position(|(a, b)| a != b).unwrap();
            let why = format!("first at {n}: Rust {:?}, browser {:?} (browser resolved {})", ours.as_bytes()[n] as char, browser.as_bytes()[n] as char, row["resolved"]);
            println!("PLURAL DIFFERENCE {lang}: {why}");
            differing.push((lang.clone(), why));
        }
    }
    for (lang, why) in &differing {
        assert!(KNOWN.iter().any(|(l, _)| l == lang), "{lang} differs and is not a known difference: {why}");
    }
    for (lang, _) in KNOWN {
        assert!(differing.iter().any(|(l, _)| l == lang), "{lang} is listed as a known difference but no longer differs: remove it");
    }
}

#[test]
fn the_aliases_and_the_malagasy_rule_close_the_differences_icu4x_alone_has() {
    // ICU4X has no plural data under the gateway's own tag for these and falls to the root rules (`other` only); the browser maps the tag first (CLDR aliases and script-less fallback).
    // The plural-locale aliases (`PLURAL_ALIASES`) do the same mapping in Rust; Malagasy (`mg`, which `plt` maps to) has no rule in ICU4X's compiled data at all, so it is written by hand.
    let t = table();
    assert_eq!(PLURAL_ALIASES, [("arb", "ar"), ("tl", "fil"), ("ur-deva", "ur")]);
    for (tag, mapped) in PLURAL_ALIASES {
        let browser = t["languages"][tag]["categories"].as_str().unwrap();
        assert_eq!(icu4x(mapped, 200), browser, "{tag} through {mapped}, ICU4X alone");
        assert_eq!(ours(tag, 200), browser, "{tag}: the Rust side");
        assert!(icu4x(tag, 200).chars().all(|c| c == 'x'), "{tag} on its own is other only in ICU4X");
    }
    assert_eq!(ours("tl-PH", 200), ours("tl", 200));
    assert_eq!(ours("ur-Deva-IN", 200), t["languages"]["ur-deva"]["categories"].as_str().unwrap());
    assert!(icu4x("mg", 200).chars().all(|c| c == 'x'), "ICU4X has no plural rule for Malagasy");
    assert_eq!(t["languages"]["plt"]["resolved"], "mg");
    let mg = t["languages"]["plt"]["categories"].as_str().unwrap();
    assert!(mg.starts_with("ooxx") && mg[2..].chars().all(|c| c == 'x'), "Malagasy (CLDR `one: n = 0..1`): 0 and 1 are one, everything else other");
    assert_eq!(ours("plt", 200), mg, "the hand-written rule, 0..=200");
    assert_eq!(ours("mg", 200), mg);
    // a negative number is read by its absolute value (the fraction case is a unit test in src/message.rs)
    let m = Message::new("{n, plural, one{o} other{x}}");
    assert_eq!(m.format("plt", &[("n", Arg::Int(-1))]).unwrap(), "o");
    // Dutch has its own ICU4X rule and needs neither
    assert_eq!(ours("nl", 200), t["languages"]["nl"]["categories"].as_str().unwrap());
    assert_eq!(&ours("vi", 200)[..3], "oox", "the Rust side (ICU4X 2.4 (newer CLDR) says Vietnamese 0 and 1 are `one`; Node 18 (CLDR 42) says `other`");
    assert_eq!(&t["languages"]["vi"]["categories"].as_str().unwrap()[..3], "xxx");
}

#[test]
fn ilo_and_pmy_use_other_only_in_both() {
    // Neither has plural data (Node resolved them to its default locale and the table says `unsupported`); the policy of the round is `other` only, and ICU4X's root rules agree
    let t = table();
    for lang in ["ilo", "pmy"] {
        let row = &t["languages"][lang];
        assert_eq!(row["unsupported"], true, "{lang}");
        assert!(row["categories"].as_str().unwrap().chars().all(|c| c == 'x'), "{lang}: table is other only");
        assert!(icu4x(lang, 200).chars().all(|c| c == 'x'), "{lang}: ICU4X is other only");
    }
}

#[test]
fn the_languages_with_more_than_one_form_are_the_expected_ones() {
    // a guard on the table itself: the categories used within 0..=200 (Arabic has six; Russian is one/few/many; most of the set has one/other; East and South-East Asian ones are other only)
    let t = table();
    let used = |l: &str| -> String {
        let mut v: Vec<char> = t["languages"][l]["categories"].as_str().unwrap().chars().collect();
        v.sort_unstable();
        v.dedup();
        v.into_iter().collect()
    };
    assert_eq!(used("arb"), "fmotxz");
    assert_eq!(used("ru"), "fmo");
    for l in ["id", "vi", "th", "zh", "lo", "km", "my", "tpi", "ilo", "pmy"] {
        assert_eq!(used(l), "x", "{l}");
    }
    for l in ["en", "fr", "es-419", "hi", "ne", "sw", "tl", "pt-br"] {
        assert_eq!(used(l), "ox", "{l}");
    }
}

/// The plural message of the Passages web catalog (`passages_loading_books`) as the Arabic-script drafts write it: every category the language has has its own branch (Arabic six,
/// Persian and Urdu two), and the message formats for every number the table covers. The branch is found by the words (the Arabic dual says `للغتين`, the singular `للغة`).
#[test]
fn the_arabic_script_drafts_write_every_category_their_language_has() {
    let drafts: [(&str, &str, &[&str]); 3] = [
        ("arb", include_str!("../catalog/web/passages/draft/arb.json"), &["zero", "one", "two", "few", "many", "other"]),
        ("fa", include_str!("../catalog/web/passages/draft/fa.json"), &["one", "other"]),
        ("ur", include_str!("../catalog/web/passages/draft/ur.json"), &["one", "other"]),
    ];
    let t = table();
    for (lang, json, categories) in drafts {
        let messages: std::collections::BTreeMap<String, String> = serde_json::from_str(json).unwrap();
        let text = &messages["passages_loading_books"];
        for c in categories {
            assert!(text.contains(&format!("{c} {{")), "{lang}: the message has no `{c}` branch: {text}");
        }
        let m = Message::new(text.clone());
        m.check().unwrap();
        // the categories the table says are used within 0..=200 are the ones written (no branch is missing for a number a person can reach)
        let used: std::collections::BTreeSet<char> = t["languages"][lang]["categories"].as_str().unwrap().chars().collect();
        let written: std::collections::BTreeSet<char> = categories.iter().map(|c| match *c { "zero" => 'z', "one" => 'o', "two" => 't', "few" => 'f', "many" => 'm', _ => 'x' }).collect();
        assert!(used.is_subset(&written), "{lang}: used {used:?}, written {written:?}");
        // and `ur` has `one` for 1 only (0 is other), `fa` for 0 and 1: both formats differ between one and many
        let one = m.format(lang, &[("count", Arg::Int(1))]).unwrap();
        let many = m.format(lang, &[("count", Arg::Int(5))]).unwrap();
        assert_ne!(one, many, "{lang}: one and many read differently");
        for n in 0..=200 {
            let s = m.format(lang, &[("count", Arg::Int(n))]).unwrap();
            assert!(!s.is_empty() && !s.contains('{'), "{lang} {n}: {s}");
        }
    }
    // Arabic: the dual is its own word, the zero is the plural
    let arb: std::collections::BTreeMap<String, String> = serde_json::from_str(include_str!("../catalog/web/passages/draft/arb.json")).unwrap();
    let m = Message::new(arb["passages_loading_books"].clone());
    let say = |n: i64| m.format("arb", &[("count", Arg::Int(n))]).unwrap();
    assert!(say(1).contains("للغة المختارة") && !say(1).contains("للغات"));
    assert!(say(2).contains("للغتين المختارتين"));
    assert!(say(0).contains("للغات المختارة") && say(11).contains("للغات المختارة") && say(100).contains("للغات المختارة"));
}
