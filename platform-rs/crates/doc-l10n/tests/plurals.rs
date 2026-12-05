#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Plural categories: ICU4X (what the Rust side formats with) against the browser's `Intl.PluralRules` for every language of the gateway set, over 0..=200.
//! The browser's side is a committed table written from Node by `ci/gen_plural_table.mjs` (checked in CI), so this test needs no Node.
//!
//! A difference is **reported, never hidden**: the test prints each one (`--nocapture`), fails on any that is not in `KNOWN` below, and fails on a `KNOWN` entry
//! that no longer differs. `KNOWN` is the list of differences found, each with its reason; it is empty when the two agree.

use icu_locale_core::Locale;
use icu_plurals::{PluralCategory, PluralRules};
use serde_json::Value;

/// (language, why): differences between ICU4X and the browser table that were found and are understood. Empty: none found.
const KNOWN: &[(&str, &str)] = &[
    ("arb", "ICU4X has no data for the tag `arb` (root rules, other only); the browser maps it to `ar` (zero/one/two/few/many/other). Needs a plural-locale alias `arb` -> `ar` before Arabic is drafted"),
    ("tl", "ICU4X has no rule for `tl` (other only); the browser maps it to `fil` (one/other). Needs `tl` -> `fil`"),
    ("ur-deva", "the script subtag stops ICU4X's fallback to `ur` (other only); the browser uses `ur` (one/other). Needs `ur-deva` -> `ur`"),
    ("plt", "the browser maps `plt` to `mg` (one/other); ICU4X's compiled data has no plural rule for `mg` at all, so no alias helps: Malagasy messages keep to forms that do not need a plural, or `other` only, until ICU4X has it"),
    ("vi", "ICU4X 2.4 (newer CLDR) gives Vietnamese `one` for 0 and 1; Node 18 (CLDR 42) gives `other`. A data-version difference, not a tag one. The table was written with Node 18.19 (ICU 74); a newer Node may agree with ICU4X here: regenerate with `node ci/gen_plural_table.mjs` on a current Node and re-examine this entry (not wired into CI, whose Node 22 would move the table without anyone reading the difference)"),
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

/// The categories of 0..=limit for a tag, as the table writes them.
fn icu4x(tag: &str, limit: u64) -> String {
    let locale: Locale = tag.parse().unwrap();
    let rules = PluralRules::try_new_cardinal((&locale).into()).unwrap();
    (0..=limit).map(|n| letter(rules.category_for(n))).collect()
}

#[test]
fn the_table_covers_the_whole_gateway_set() {
    let t = table();
    let flags: Value = serde_json::from_str(include_str!("../catalog/gateway_flags.json")).unwrap();
    let want: Vec<&String> = flags["flags"].as_object().unwrap().keys().collect();
    let have: Vec<&String> = t["languages"].as_object().unwrap().keys().collect();
    assert_eq!(have, want, "ci/gen_plural_table.mjs writes a row for every flagged language; regenerate it after a flag refresh");
    assert_eq!(t["limit"], 200);
    assert_eq!(want.len(), 37);
}

#[test]
fn icu4x_and_the_browser_agree_for_every_language_of_the_set() {
    let t = table();
    let limit = t["limit"].as_u64().unwrap();
    let mut differing: Vec<(String, String)> = Vec::new();
    for (lang, row) in t["languages"].as_object().unwrap() {
        let browser = row["categories"].as_str().unwrap();
        let ours = icu4x(lang, limit);
        assert_eq!(browser.len() as u64, limit + 1);
        if ours != browser {
            let n = ours.chars().zip(browser.chars()).position(|(a, b)| a != b).unwrap();
            let why = format!("first at {n}: ICU4X {:?}, browser {:?} (browser resolved {})", ours.as_bytes()[n] as char, browser.as_bytes()[n] as char, row["resolved"]);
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
fn the_tag_differences_are_the_tags_the_browser_maps_and_icu4x_does_not() {
    // ICU4X has no plural data under the gateway's own tag for these and falls to the root rules (`other` only); the browser maps the tag first (CLDR aliases and script-less fallback).
    // With the mapped tag ICU4X gives the browser's answer, except Malagasy (`mg`), for which ICU4X's compiled data has no rule at all.
    let t = table();
    for (tag, mapped) in [("arb", "ar"), ("tl", "fil"), ("ur-deva", "ur")] {
        assert_eq!(icu4x(mapped, 200), t["languages"][tag]["categories"].as_str().unwrap(), "{tag} through {mapped}");
        assert!(icu4x(tag, 200).chars().all(|c| c == 'x'), "{tag} on its own is other only in ICU4X");
    }
    assert!(icu4x("mg", 200).chars().all(|c| c == 'x'), "ICU4X has no plural rule for Malagasy");
    assert_eq!(t["languages"]["plt"]["resolved"], "mg");
    assert_eq!(&icu4x("vi", 200)[..3], "oox", "ICU4X 2.4 (newer CLDR) says Vietnamese 0 and 1 are `one`; Node 18 (CLDR 42) says `other`");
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
