#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The sniff on the real pinned repositories (the versification scout's table, reproduced with the product's own parse): a whole Bible decides, the New Testament alone of Abu only
//! leans, the French Bible's two deviations are named. Needs `DOC_VERSE_PINS` (CI: the `verse-corpus` job); without it the test says so and passes.

mod support;

use doc_scheme::{resolve, Basis, Confidence, DeclaredBasis};

fn votes(s: &doc_scheme::Sniffed, name: &str) -> (u32, u32) {
    let v = s.standings.iter().find(|v| v.scheme.name() == name).unwrap();
    (v.agree, v.disagree)
}

#[test]
fn the_whole_real_bibles_are_decided_as_the_scout_found() {
    let Some(pins) = support::pins() else { return };
    // (repository, language, resource type, scheme, votes, the winner's votes, the runner-up's votes)
    for (repo, lang, ty, want, voted, first, second) in [
        ("en_ulb", "en", "ulb", "ulb", 250, ("ulb", (250, 0)), ("eng", (249, 1))),
        ("es-419_ulb", "es-419", "ulb", "eng", 250, ("eng", (250, 0)), ("ulb", (249, 1))),
        ("pt-br_ulb", "pt-br", "ulb", "eng", 250, ("eng", (250, 0)), ("ulb", (249, 1))),
        ("sw_ulb", "sw", "ulb", "eng", 250, ("eng", (250, 0)), ("ulb", (249, 1))),
        ("tpi_ulb", "tpi", "ulb", "eng", 250, ("eng", (250, 0)), ("ulb", (249, 1))),
        ("fr_f10", "fr", "f10", "eng", 251, ("eng", (249, 2)), ("ulb", (248, 3))),
        ("zh_cuv", "zh", "cuv", "eng", 250, ("eng", (250, 0)), ("ulb", (249, 1))),
    ] {
        let facts = support::facts_of(&[pins.join(repo)]);
        assert_eq!(facts.book_count(), 66, "{repo}");
        let standing = resolve(lang, ty, &facts);
        let s = &standing.sniff;
        assert_eq!(s.confidence, Confidence::Decided, "{repo}: {:?}", s.standings);
        assert_eq!(s.best.map(|b| b.name()), Some(want), "{repo}");
        assert_eq!(s.voted, voted, "{repo}: votes");
        assert_eq!(votes(s, first.0), first.1, "{repo}: {}", first.0);
        assert_eq!(votes(s, second.0), second.1, "{repo}: {}", second.0);
        assert_eq!(standing.basis, Basis::Sniffed(Confidence::Decided), "{repo}");
        assert!(standing.is_settled() && !standing.declared_disagrees, "{repo}: the table's entry agrees with the sniff");
        assert_eq!(standing.declared.map(|d| d.basis), Some(DeclaredBasis::SniffedEvidence), "{repo}");
    }
}

#[test]
fn only_the_french_bible_has_dissent_and_it_is_exactly_3_john_and_revelation_12() {
    let Some(pins) = support::pins() else { return };
    for repo in ["en_ulb", "es-419_ulb", "pt-br_ulb", "sw_ulb", "tpi_ulb", "zh_cuv"] {
        let facts = support::facts_of(&[pins.join(repo)]);
        assert!(doc_scheme::sniff(&facts).dissent.is_empty(), "{repo}");
    }
    let facts = support::facts_of(&[pins.join("fr_f10")]);
    let s = doc_scheme::sniff(&facts);
    let rules: Vec<&str> = s.dissent.iter().map(|d| d.rule.as_str()).collect();
    assert_eq!(rules, vec!["3Jn.14:15", "Rev.12:17-13.1a"]);
    assert!(s.unmatched.iter().any(|u| u == "2Co.13:12-13"), "{:?}", s.unmatched);
}

#[test]
fn abu_a_new_testament_of_writer_books_only_leans() {
    let Some(pins) = support::pins() else { return };
    let dirs = support::abu_dirs(&pins);
    assert_eq!(dirs.len(), 27, "the 27 Writer repositories of the pins");
    let facts = support::facts_of(&dirs);
    assert_eq!(facts.book_count(), 27);
    let standing = resolve("abu", "reg", &facts);
    assert_eq!(standing.sniff.confidence, Confidence::Leaning, "{:?}", standing.sniff.standings);
    assert_eq!(standing.sniff.best.map(|b| b.name()), Some("eng"));
    assert_eq!(standing.sniff.voted, 5, "the New Testament alone supplies five votes");
    assert_eq!(votes(&standing.sniff, "eng"), (5, 0));
    assert!(standing.declared.is_none(), "no entry is guessed for Abu: the proposal is in the task report");
    assert_eq!(standing.basis, Basis::Sniffed(Confidence::Leaning));
    assert!(!standing.is_settled(), "leaning is not settled");
    assert_eq!(standing.scheme_for_counts().name(), "eng");
    // one book at a time: nothing to vote with
    let one = support::facts_of(&dirs[..1]);
    assert_eq!(doc_scheme::sniff(&one).confidence, Confidence::Undetermined);
}

/// DOC's real French pair (`f10` first, the `ulb` second: `order_usfm` puts the French `ulb` second) pairs verses by their label. The two Bibles follow the same scheme as far as
/// canon can tell (`eng`), so the walk has one unit per verse and the **two** verses the French `f10` does not number show up as unpaired: 3 John 1:15 and Revelation 12:18 of the
/// `ulb` (the interleave scout's "2 verses of the second Bible DOC loses, with no finding"). Nothing of DOC is changed by this: the walk is data, no document reads it.
#[test]
fn the_walk_of_the_real_french_pair_shows_the_two_verses_doc_loses_today() {
    let Some(pins) = support::pins() else { return };
    let f10_dir = pins.join("fr_f10");
    let ulb_dir = pins.join("fr_ulb");
    if !ulb_dir.is_dir() {
        eprintln!("{} is not there (fixtures/fr_ulb_pin.json; CI: the `verse-corpus` job): skipped", ulb_dir.display());
        return;
    }
    let f10 = support::facts_of(&[f10_dir]);
    let ulb = support::facts_of(&[ulb_dir]);
    assert_eq!((f10.book_count(), ulb.book_count()), (66, 27), "the f10 Bible is whole, the fr ulb is the New Testament");
    let f10_standing = resolve("fr", "f10", &f10);
    let ulb_standing = resolve("fr", "ulb", &ulb);
    let (a, b) = (f10_standing.scheme.unwrap(), ulb_standing.scheme_for_counts());
    assert_eq!(a.name(), "eng");
    assert_eq!(b.name(), "eng", "the fr ulb numbers like English (a New Testament alone: {:?})", ulb_standing.sniff.confidence);
    let mut lost: Vec<String> = Vec::new();
    let mut units_walked = 0usize;
    for book in ulb.books() {
        let walk = doc_scheme::pair_units(a, b, &book);
        units_walked += walk.len();
        for u in doc_scheme::unpaired(&walk, &f10, &ulb) {
            lost.push(format!("{} (f10 lacks {:?}, ulb lacks {:?})", u.unit.here.iter().chain(&u.unit.there).map(ToString::to_string).collect::<Vec<_>>().join(" / "), u.missing_here.iter().map(ToString::to_string).collect::<Vec<_>>(), u.missing_there.iter().map(ToString::to_string).collect::<Vec<_>>()));
        }
    }
    assert_eq!(units_walked, 7959, "one unit per verse of the 27 New Testament books (the ulb has 7,959)");
    assert_eq!(
        lost,
        vec![
            r#"3JN 1:15 / 3JN 1:15 (f10 lacks ["3JN 1:15"], ulb lacks [])"#.to_string(),
            r#"REV 12:18 / REV 12:18 (f10 lacks ["REV 12:18"], ulb lacks [])"#.to_string(),
        ]
    );
}
