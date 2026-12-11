#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Goldens for every numbering case DOC relies on, **pinned to kitchen v0.1.29** (`doc_scheme::KITCHEN_TAG`). canon's answers moved between tags (v0.1.24 mapped Acts 19:40 and
//! 2 Corinthians 13:13 as `Same` and the Psalm 51/52/54/60 titles to one verse), so a kitchen bump that changes any of these must be seen and decided, not absorbed.
//!
//! Nothing here applies a mapping to a cell: slice A only detects and flags. These tests pin the data the later mapping slice and DOC's verse interleaving read.

use doc_scheme::{common_books, differing_units, map, pair_units, Mapping, PairUnit, SchemeId, VerseRef, KITCHEN_TAG};

fn id(name: &str) -> SchemeId {
    SchemeId::parse(name).unwrap_or_else(|| panic!("scheme {name}"))
}

fn show(m: &Mapping) -> String {
    let one = |v: &VerseRef| v.to_string();
    match m {
        Mapping::Same => "same".to_string(),
        Mapping::Moved(v) => format!("moved {}", one(v)),
        Mapping::Merged(v) => format!("merged {}", one(v)),
        Mapping::Split(vs) => format!("split {}", vs.iter().map(one).collect::<Vec<_>>().join(" + ")),
        Mapping::Absent => "absent".to_string(),
    }
}

fn at(from: &str, to: &str, book: &str, chapter: u16, verse: u16) -> String {
    show(&map(id(from), id(to), &VerseRef::new(book, chapter, verse)))
}

fn units(us: &[PairUnit]) -> Vec<String> {
    let side = |vs: &[VerseRef]| format!("[{}]", vs.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "));
    us.iter().map(|u| format!("{} <-> {}", side(&u.here), side(&u.there))).collect()
}

#[test]
fn the_goldens_are_pinned_to_the_kitchen_tag_the_platform_builds_against() {
    let script = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/fetch-kitchen.sh")).unwrap();
    assert!(script.contains(&format!("${{KITCHEN_REF:-{KITCHEN_TAG}}}")), "KITCHEN_TAG is not the pin of scripts/fetch-kitchen.sh: re-read every golden of this file");
}

#[test]
fn acts_19_40_and_41() {
    // the English ULB numbers Acts 19 with 40 verses (`ulb`); every other real Bible with 41 (`eng`)
    assert_eq!(id("ulb").last_verse("act", 19), Some(40));
    assert_eq!(id("eng").last_verse("act", 19), Some(41));
    assert_eq!(at("ulb", "eng", "act", 19, 39), "same");
    assert_eq!(at("ulb", "eng", "act", 19, 40), "same");
    assert_eq!(at("ulb", "eng", "act", 19, 41), "absent", "the ulb has no 19:41: its 19:40 holds what eng numbers 40 and 41");
    assert_eq!(at("eng", "ulb", "act", 19, 40), "same");
    assert_eq!(at("eng", "ulb", "act", 19, 41), "absent");
    assert_eq!(at("eng", "org", "act", 19, 41), "absent");
    assert_eq!(units(&differing_units(id("ulb"), id("eng"), "act")), vec!["[] <-> [ACT 19:41]"]);
    assert_eq!(units(&differing_units(id("eng"), id("ulb"), "act")), vec!["[ACT 19:41] <-> []"]);
}

#[test]
fn second_corinthians_13_12_to_14() {
    assert_eq!(id("ulb").last_verse("2co", 13), Some(13));
    assert_eq!(id("eng").last_verse("2co", 13), Some(14));
    assert_eq!(at("eng", "ulb", "2co", 13, 11), "same");
    assert_eq!(at("eng", "ulb", "2co", 13, 12), "merged 2CO 13:12");
    assert_eq!(at("eng", "ulb", "2co", 13, 13), "merged 2CO 13:12");
    assert_eq!(at("eng", "ulb", "2co", 13, 14), "moved 2CO 13:13");
    assert_eq!(at("ulb", "eng", "2co", 13, 12), "split 2CO 13:12 + 2CO 13:13");
    assert_eq!(at("ulb", "eng", "2co", 13, 13), "moved 2CO 13:14");
    assert_eq!(at("ulb", "eng", "2co", 13, 14), "absent");
    assert_eq!(units(&differing_units(id("eng"), id("ulb"), "2co")), vec!["[2CO 13:12, 2CO 13:13] <-> [2CO 13:12]", "[2CO 13:14] <-> [2CO 13:13]"]);
    assert_eq!(units(&differing_units(id("ulb"), id("eng"), "2co")), vec!["[2CO 13:12] <-> [2CO 13:12, 2CO 13:13]", "[2CO 13:13] <-> [2CO 13:14]"]);
}

#[test]
fn only_three_units_of_the_whole_bible_differ_between_ulb_and_eng() {
    // the versification scout's "5 verses" are Acts 19:40-41 and 2 Corinthians 13:12-14: Acts 19:40 holds both verses' text in the ulb, which canon calls `same` (19:41 is the unit that has
    // no counterpart)
    let mut all: Vec<String> = Vec::new();
    for book in common_books(id("eng"), id("ulb")) {
        for u in differing_units(id("eng"), id("ulb"), &book) {
            all.extend(units(std::slice::from_ref(&u)));
        }
    }
    assert_eq!(all, vec!["[ACT 19:41] <-> []", "[2CO 13:12, 2CO 13:13] <-> [2CO 13:12]", "[2CO 13:14] <-> [2CO 13:13]"]);
}

#[test]
fn psalm_titles_51_52_54_60() {
    // the title is verse 0 in eng and ulb; the Hebrew numbering gives it verses 1 and 2 (the longer titles)
    assert_eq!(at("eng", "org", "psa", 3, 0), "moved PSA 3:1");
    assert_eq!(at("eng", "org", "psa", 3, 1), "moved PSA 3:2");
    for n in [51u16, 52, 54, 60] {
        assert_eq!(at("eng", "org", "psa", n, 0), format!("split PSA {n}:1 + PSA {n}:2"), "psalm {n}");
        assert_eq!(at("eng", "org", "psa", n, 1), format!("moved PSA {n}:3"), "psalm {n}");
        assert_eq!(at("org", "eng", "psa", n, 1), format!("merged PSA {n}:0"), "psalm {n}");
        assert_eq!(at("org", "eng", "psa", n, 2), format!("merged PSA {n}:0"), "psalm {n}");
        assert_eq!(at("org", "eng", "psa", n, 3), format!("moved PSA {n}:1"), "psalm {n}");
    }
    assert_eq!(at("eng", "org", "psa", 51, 19), "moved PSA 51:21");
    assert_eq!(id("eng").last_verse("psa", 51), Some(19));
    assert_eq!(id("org").last_verse("psa", 51), Some(21));
    assert_eq!(id("eng").last_verse("psa", 3), Some(8));
    assert_eq!(id("org").last_verse("psa", 3), Some(9));
}

#[test]
fn joel_2_and_3() {
    assert_eq!((id("eng").chapters("jol"), id("org").chapters("jol")), (Some(3), Some(4)));
    assert_eq!(at("eng", "org", "jol", 2, 27), "same");
    assert_eq!(at("eng", "org", "jol", 2, 28), "moved JOL 3:1");
    assert_eq!(at("eng", "org", "jol", 2, 32), "moved JOL 3:5");
    assert_eq!(at("eng", "org", "jol", 3, 1), "moved JOL 4:1");
    assert_eq!(at("org", "eng", "jol", 3, 1), "moved JOL 2:28");
    assert_eq!(at("org", "eng", "jol", 4, 1), "moved JOL 3:1");
    let d = units(&differing_units(id("eng"), id("org"), "jol"));
    assert_eq!(d.len(), 26);
    assert_eq!(d.first().map(String::as_str), Some("[JOL 2:28] <-> [JOL 3:1]"));
    assert_eq!(d.last().map(String::as_str), Some("[JOL 3:21] <-> [JOL 4:21]"));
}

#[test]
fn malachi_3_and_4() {
    assert_eq!((id("eng").chapters("mal"), id("org").chapters("mal")), (Some(4), Some(3)));
    assert_eq!(at("eng", "org", "mal", 3, 18), "same");
    assert_eq!(at("eng", "org", "mal", 3, 19), "absent", "eng's Malachi 3 ends at 18");
    assert_eq!(at("eng", "org", "mal", 4, 1), "moved MAL 3:19");
    assert_eq!(at("eng", "org", "mal", 4, 6), "moved MAL 3:24");
    assert_eq!(at("org", "eng", "mal", 3, 19), "moved MAL 4:1");
    assert_eq!(at("org", "eng", "mal", 3, 24), "moved MAL 4:6");
    let d = units(&differing_units(id("eng"), id("org"), "mal"));
    assert_eq!(d, vec!["[MAL 4:1] <-> [MAL 3:19]", "[MAL 4:2] <-> [MAL 3:20]", "[MAL 4:3] <-> [MAL 3:21]", "[MAL 4:4] <-> [MAL 3:22]", "[MAL 4:5] <-> [MAL 3:23]", "[MAL 4:6] <-> [MAL 3:24]"]);
}

#[test]
fn numbers_16_and_17() {
    assert_eq!(id("eng").last_verse("num", 16), Some(50));
    assert_eq!(id("org").last_verse("num", 16), Some(35));
    assert_eq!(at("eng", "org", "num", 16, 35), "same");
    assert_eq!(at("eng", "org", "num", 16, 36), "moved NUM 17:1");
    assert_eq!(at("eng", "org", "num", 16, 50), "moved NUM 17:15");
    assert_eq!(at("eng", "org", "num", 17, 1), "moved NUM 17:16");
    assert_eq!(at("eng", "org", "num", 17, 13), "moved NUM 17:28");
    assert_eq!(at("org", "eng", "num", 17, 1), "moved NUM 16:36");
    assert_eq!(at("org", "eng", "num", 17, 16), "moved NUM 17:1");
    assert_eq!(differing_units(id("eng"), id("org"), "num").len(), 46);
}

#[test]
fn first_kings_4_and_5() {
    assert_eq!(id("eng").last_verse("1ki", 4), Some(34));
    assert_eq!(id("org").last_verse("1ki", 4), Some(20));
    assert_eq!(at("eng", "org", "1ki", 4, 20), "same");
    assert_eq!(at("eng", "org", "1ki", 4, 21), "moved 1KI 5:1");
    assert_eq!(at("eng", "org", "1ki", 4, 34), "moved 1KI 5:14");
    assert_eq!(at("eng", "org", "1ki", 5, 1), "moved 1KI 5:15");
    assert_eq!(at("eng", "org", "1ki", 5, 18), "moved 1KI 5:32");
    assert_eq!(at("org", "eng", "1ki", 5, 1), "moved 1KI 4:21");
    assert_eq!(at("org", "eng", "1ki", 5, 15), "moved 1KI 5:1");
    assert_eq!(differing_units(id("eng"), id("org"), "1ki").len(), 44);
}

#[test]
fn revelation_12_and_the_russian_doxology_are_in_the_russian_schemes_only() {
    // 18 verses in eng, org and ulb; the Russian Synodal numbering has 17 and puts the English 12:18 into 13:1 (the French f10 does the same, and no scheme has it as its own)
    for s in ["eng", "org", "ulb"] {
        assert_eq!(id(s).last_verse("rev", 12), Some(18), "{s}");
    }
    assert_eq!(id("rsc").last_verse("rev", 12), Some(17));
    assert_eq!(at("eng", "rsc", "rev", 12, 18), "merged REV 13:1");
    assert_eq!(at("eng", "rsc", "rom", 16, 25), "moved ROM 14:24");
    // 3 John has 15 verses in every scheme: the French Bible's 14 is a deviation no scheme represents
    for s in SchemeId::all() {
        assert_eq!(s.last_verse("3jn", 1), Some(15), "{s}");
    }
}

#[test]
fn the_walk_of_a_book_is_one_unit_per_verse_when_the_schemes_agree_and_finds_the_verses_only_one_side_numbers() {
    let jude = pair_units(id("eng"), id("eng"), "jud");
    assert_eq!(jude.len(), 25);
    assert!(jude.iter().all(PairUnit::is_same));
    assert!(differing_units(id("eng"), id("eng"), "jud").is_empty());
    // a book the first scheme does not number gives nothing; a code that is no book gives nothing
    assert!(pair_units(id("eng"), id("eng"), "xyz").is_empty());
    // the walk reaches a verse only the second scheme numbers (the dismissal of Acts 19 in a 41-verse Bible read from a 40-verse one)
    let acts = pair_units(id("ulb"), id("eng"), "act");
    let lone: Vec<&PairUnit> = acts.iter().filter(|u| u.here.is_empty()).collect();
    assert_eq!(lone.len(), 1);
    assert_eq!(units(&[lone[0].clone()]), vec!["[] <-> [ACT 19:41]"]);
    // it comes after the unit holding the verse before it, in `from`'s order
    let place = acts.iter().position(|u| u.here.is_empty()).unwrap();
    assert_eq!(units(&acts[place - 1..place]), vec!["[ACT 19:40] <-> [ACT 19:40]"]);
}
