#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! STET against DOC's Python, as built: the reader over the 13 bundled files (F1: 1,324 entries), the reference grammar (F2: 204 cases), the builder over the
//! verse maps Python left (F3: 7 pairs, 9,728 passages; F4: 4 crafted sources), the keys (11), both shapes of the fourth column in `tpi`, and each value of the
//! bullet-style flag. The oracle is `fixtures/stet-passages/stet_oracle.json.gz` (`ci/gen_stet_oracle.py`).

mod support;

use doc_stet::{build_entries, build_job, plan, python_key, read_source, stet_key, BuildInput, Compat, NowParts, StetRequest, WordEntryDto};
use doc_wordread::{read_stet, Column4, SourceTable};
use serde_json::Value;
use support::{bundled, crafted, ctx, english, fixture, loaded, pairs, typed_books};

fn table(bytes: &[u8]) -> SourceTable {
    read_stet(bytes).expect("reads").value
}

fn dtos_json(dtos: &[WordEntryDto]) -> Value {
    serde_json::to_value(dtos).unwrap()
}

#[test]
fn f1_the_13_bundled_files_read_to_python_s_1324_entries() {
    let oracle = fixture("stet_oracle.json.gz");
    let en = english();
    let (mut entries, mut equal) = (0, 0);
    for (lang, rec) in oracle["f1"].as_object().unwrap() {
        let lang1 = rec["lang1"].as_str().unwrap();
        let l0 = pairs(&rec["book_lists"][lang.as_str()]);
        let l1 = pairs(&rec["book_lists"][lang1]);
        let got = read_source(&table(&bundled(lang)), &ctx(lang, lang1, &l0, &l1, &en), &Compat::as_built());
        let want = rec["dtos"].as_array().unwrap();
        assert_eq!(got.dtos.len(), want.len(), "{lang}: number of entries");
        let got_json = dtos_json(&got.dtos);
        for (i, (g, w)) in got_json.as_array().unwrap().iter().zip(want).enumerate() {
            entries += 1;
            if g == w {
                equal += 1;
            } else {
                eprintln!("{lang} entry {i}: {g}\n   want {w}");
            }
        }
        let mut names: Vec<(String, String)> = got.lang0_book_codes_and_names.clone();
        names.sort();
        let mut want_names = pairs(&rec["lang0_book_codes_and_names"]);
        want_names.sort();
        assert_eq!(names, want_names, "{lang}: the accumulated (code, name) pairs");
    }
    eprintln!("F1: {equal}/{entries} entries equal");
    assert_eq!((equal, entries), (1324, 1324));
}

#[test]
fn f2_the_204_reference_cases_parse_as_python_does() {
    let oracle = fixture("stet_oracle.json.gz");
    let en = english();
    let f2 = &oracle["f2"];
    let mut ok = 0;
    let cases = f2["cases"].as_array().unwrap();
    for c in cases {
        let (lang0, lang1) = (c["lang0"].as_str().unwrap(), c["lang1"].as_str().unwrap());
        let l0 = pairs(&f2["book_lists"][lang0]);
        let l1 = pairs(&f2["book_lists"][lang1]);
        let mut findings = Vec::new();
        let got = doc_stet::refs::parse_ref(c["ref"].as_str().unwrap(), &ctx(lang0, lang1, &l0, &l1, &en), None, &Compat::as_built(), "case", &mut findings);
        let want = &c["out"]["ok"];
        let same = match (&got, want) {
            (None, Value::Null) => true,
            (Some(p), w) if !w.is_null() => {
                let tails = (doc_stet::refs::extract_chapter_and_beyond(&p.dto.source_reference, &Compat::as_built()), doc_stet::refs::extract_chapter_and_beyond(&p.dto.target_reference, &Compat::as_built()));
                serde_json::to_value(&p.dto).unwrap() == w["dto"] && Value::from(tails.0) == w["tail_source"] && Value::from(tails.1) == w["tail_target"] && p.resolved.iter().map(|(a, b)| vec![a.clone(), b.clone()]).collect::<Vec<_>>() == serde_json::from_value::<Vec<Vec<String>>>(c["resolved"].clone()).unwrap()
            }
            _ => false,
        };
        if same {
            ok += 1;
        } else {
            eprintln!("case {c}\n   got {:?}", got.as_ref().map(|p| &p.dto));
        }
        if got.is_none() {
            assert!(findings.iter().any(|f| f.code == "reference_unparsed"), "an unparsed reference is a finding: {}", c["ref"]);
        }
    }
    eprintln!("F2: {ok}/{} cases equal", cases.len());
    assert_eq!((ok, cases.len()), (204, 204));
}

/// Python's flat text of a verse span, and ours.
fn flat(html: &str) -> String {
    doc_verse::oracle::verse_paragraphs(html).concat()
}

#[test]
fn f3_f4_the_11_documents_build_python_s_word_entries_and_keys() {
    let oracle = fixture("stet_oracle.json.gz");
    let books = typed_books();
    let (mut passages, mut text_equal, mut header_equal, mut entries_equal, mut entries) = (0, 0, 0, 0, 0);
    let mut keys = 0;
    for (name, doc) in oracle["docs"].as_object().unwrap() {
        let req: StetRequest = serde_json::from_value(doc["request"].clone()).unwrap();
        // DOC's key is `python_key`; the key of the document adds `_l<8 hex>` (the catalog version of the labels) when the source language's labels are not English: the twelve
        // approved STET languages (stage 3). English leaves it as it was, so Python's key is the document's key for the English documents.
        let (python, ours) = (python_key(&req), stet_key(&req, &Compat::as_built()));
        let suffix = ours.strip_prefix(python.as_str());
        let expected_suffix = suffix.is_some_and(|s| if req.lang0_code == "en" { s.is_empty() } else { s.len() == 10 && s.starts_with("_l") });
        if python == doc["key"].as_str().unwrap() && expected_suffix {
            keys += 1;
        } else {
            eprintln!("{name}: key {ours} (DOC's {python}) want {}", doc["key"]);
        }
        let dtos_value = match doc["dtos_in_f1"].as_str() {
            Some(l) => &oracle["f1"][l]["dtos"],
            None => &doc["dtos"],
        };
        let dtos: Vec<WordEntryDto> = serde_json::from_value(dtos_value.clone()).unwrap();
        let types = |l: &str| -> Vec<String> { doc["resource_types"][l]["types"].as_array().unwrap().iter().map(|t| t[0].as_str().unwrap().to_string()).collect() };
        let p = plan(&req.lang0_code, &req.lang1_code, &types(&req.lang0_code), &types(&req.lang1_code), &pairs(&doc["lang0_book_codes_and_names"]));
        let src = loaded(doc, "lang0", &books);
        let tgt = loaded(doc, "lang1", &books);
        let want_books: Vec<&str> = doc["books"].as_array().unwrap().iter().filter(|b| b["side"] == "lang0").map(|b| b["book"].as_str().unwrap()).collect();
        let mut loaded_codes: Vec<&str> = src.iter().map(|b| b.verses.book.as_str()).collect();
        loaded_codes.sort_unstable();
        let mut want_sorted = want_books.clone();
        want_sorted.sort_unstable();
        want_sorted.dedup(); // DOC loads a book that appears under two names twice; the second load is identical
        loaded_codes.dedup();
        assert_eq!(loaded_codes, want_sorted, "{name}: the books Python read");
        assert_eq!(p.books.iter().map(String::as_str).collect::<Vec<_>>(), want_sorted, "{name}: the plan names the books Python read");
        let built = build_entries(
            &BuildInput { lang0: &req.lang0_code, lang1: &req.lang1_code, lang0_type: &p.lang0_type, lang1_type: &p.lang1_type, dtos: &dtos, source_books: &src, target_books: &tgt },
            &Compat::as_built(),
        )
        .unwrap();
        let want = doc["word_entries"].as_array().unwrap();
        assert_eq!(built.entries.len(), want.len(), "{name}");
        for (g, w) in built.entries.iter().zip(want) {
            entries += 1;
            let mut all = g.definition == w["definition"].as_str().unwrap() && g.words == serde_json::from_value::<Vec<String>>(w["words"].clone()).unwrap() && g.strongs_numbers == w["strongs_numbers"].as_str().unwrap() && g.bolded_phrases == serde_json::from_value::<Vec<String>>(w["bolded_phrases"].clone()).unwrap();
            let wp = w["passage_entries"].as_array().unwrap();
            assert_eq!(g.passage_entries.len(), wp.len(), "{name}: passages of {:?}", g.words);
            for (gp, wpe) in g.passage_entries.iter().zip(wp) {
                passages += 1;
                let head = gp.source_reference == wpe["source_reference"].as_str().unwrap() && gp.target_reference == wpe["target_reference"].as_str().unwrap() && gp.occurrence_index == wpe["occurrence_index"].as_i64().unwrap() && gp.occurrence_total == wpe["occurrence_total"].as_i64().unwrap() && gp.source_text_with_bolding.as_deref() == wpe["source_text_with_bolding"].as_str();
                let (ws, wt) = (wpe["source_text"].as_str().unwrap(), wpe["target_text"].as_str().unwrap());
                let text = match &gp.source_text_with_bolding {
                    Some(b) => gp.source_text == *b && gp.source_text == ws && gp.target_text == flat(wt),
                    None => gp.source_text == flat(ws) && gp.target_text == flat(wt),
                };
                header_equal += usize::from(head);
                text_equal += usize::from(text);
                all &= head && text;
                if !head && !name.ends_with("abu") || !text && !name.ends_with("abu") {
                    eprintln!("{name} {:?} {}: head {head} text {text}\n  got  {:?} | {:?}\n  want {:?} | {:?}", g.words, gp.source_reference, gp.source_text, gp.target_text, flat(ws), flat(wt));
                }
            }
            entries_equal += usize::from(all);
        }
    }
    eprintln!("F3/F4: keys {keys}/11; entries {entries_equal}/{entries}; passages {passages}: headers {header_equal}, texts {text_equal}");
    assert_eq!(keys, 11);
    assert_eq!(entries_equal, entries, "every word entry equals Python's (flat text)");
    assert_eq!(text_equal, passages);
    assert_eq!(header_equal, passages);
}

#[test]
fn the_7_real_pairs_hold_9728_passages() {
    let oracle = fixture("stet_oracle.json.gz");
    let n: usize = oracle["docs"].as_object().unwrap().values().filter(|d| d["crafted"] == false).flat_map(|d| d["word_entries"].as_array().unwrap().iter()).map(|w| w["passage_entries"].as_array().unwrap().len()).sum();
    assert_eq!(n, 9728);
}

/// The two shapes of the fourth column, in one document (tpi), row by row: a bold list leaves the third column in force, marked-up blocks replace it; no row carries
/// both and no row's reading depends on another's.
#[test]
fn tpi_has_both_shapes_of_the_fourth_column_and_rows_share_no_state() {
    let oracle = fixture("stet_oracle.json.gz");
    let en = english();
    let rec = &oracle["f1"]["tpi"];
    let l0 = pairs(&rec["book_lists"]["tpi"]);
    let l1 = pairs(&rec["book_lists"]["en"]);
    let t = table(&bundled("tpi"));
    let c = ctx("tpi", "en", &l0, &l1, &en);
    let got = read_source(&t, &c, &Compat::as_built());
    let rows: Vec<&doc_wordread::Row> = t.tables.iter().flat_map(|t| t.rows.iter()).collect();
    assert_eq!(rows.len(), got.dtos.len());
    let (mut lists, mut marked, mut ignored_third) = (0, 0, 0);
    for (row, dto) in rows.iter().zip(&got.dtos) {
        match row.column4() {
            Column4::BoldList { phrases } => {
                lists += 1;
                assert_eq!(dto.bolded_phrases, phrases);
                assert!(dto.passage_ref_dtos.iter().all(|p| p.source_text_with_bolding.is_none()), "a bold-list row has no marked-up text");
            }
            Column4::Marked { blocks } => {
                marked += 1;
                assert!(row.column3_ignored());
                assert_eq!(dto.passage_ref_dtos.len(), blocks.len(), "one reference per marked-up block");
                assert!(dto.passage_ref_dtos.iter().all(|p| p.source_text_with_bolding.is_some()));
                if row.cells.get(2).is_some_and(|c| !c.trim().is_empty()) {
                    ignored_third += 1;
                }
            }
            Column4::Absent => {}
        }
    }
    eprintln!("tpi: {lists} bold-list rows, {marked} marked-up rows ({ignored_third} of them with a third column that is ignored)");
    assert!(lists > 0 && marked > 0, "both shapes in one document");
    // no shared state: read the rows in the opposite order, then each alone; the entries are the same
    let mut reversed = t.clone();
    for tb in &mut reversed.tables {
        tb.rows.reverse();
    }
    let back = read_source(&reversed, &c, &Compat::as_built());
    let mut want = got.dtos.clone();
    want.reverse();
    assert_eq!(back.dtos, want, "reading the rows in reverse gives the same entries");
}

fn bullet_lines(dtos: &[WordEntryDto]) -> usize {
    dtos.iter().flat_map(|d| d.definition.lines()).filter(|l| l.starts_with("- ")).count()
}

fn style_paragraphs(t: &SourceTable, pred: impl Fn(&str) -> bool) -> usize {
    t.tables.iter().flat_map(|t| &t.rows).flat_map(|r| &r.definition).filter(|p| p.style.as_deref().is_some_and(&pred)).count()
}

/// `bullet_styles`: off (as built) the "...Bullet" paragraph styles are plain paragraphs, on they are list items; the other flag values change nothing else.
#[test]
fn bullet_styles_off_reads_them_as_plain_and_on_as_list_items() {
    let oracle = fixture("stet_oracle.json.gz");
    let en = english();
    for (lang, bullets) in [("gu", 227usize), ("id", 214usize)] {
        let rec = &oracle["f1"][lang];
        let l0 = pairs(&rec["book_lists"][lang]);
        let l1 = pairs(&rec["book_lists"]["en"]);
        let t = table(&bundled(lang));
        let c = ctx(lang, "en", &l0, &l1, &en);
        let off = read_source(&t, &c, &Compat::as_built());
        let on = read_source(&t, &c, &Compat::as_built().with_overrides("bullet_styles").unwrap());
        let by_style = style_paragraphs(&t, |s| s.to_lowercase().contains("bullet") && s != "List Paragraph");
        eprintln!("{lang}: {by_style} paragraphs in a ...Bullet style; list lines off {} on {}", bullet_lines(&off.dtos), bullet_lines(&on.dtos));
        assert_eq!(by_style, bullets, "{lang}: the number of paragraphs the flag changes");
        assert_eq!(bullet_lines(&on.dtos) - bullet_lines(&off.dtos), bullets);
        // the sample the captain asked for: the same entries each way (written when DOC_STET_SAMPLE_OUT names a directory; CI publishes it)
        if let Ok(out) = std::env::var("DOC_STET_SAMPLE_OUT") {
            let differing: Vec<Value> = off.dtos.iter().zip(&on.dtos).filter(|(a, b)| a.definition != b.definition).take(3).map(|(a, b)| serde_json::json!({"words": a.words, "definition_bullet_styles_off": a.definition, "definition_bullet_styles_on": b.definition})).collect();
            let sample = serde_json::json!({"lang": lang, "paragraphs_in_a_bullet_style": by_style, "entries_changed": off.dtos.iter().zip(&on.dtos).filter(|(a, b)| a.definition != b.definition).count(), "first_three": differing});
            std::fs::create_dir_all(&out).unwrap();
            std::fs::write(std::path::Path::new(&out).join(format!("stet_bullet_sample_{lang}.json")), serde_json::to_string_pretty(&sample).unwrap()).unwrap();
        }
        // off is Python's reading (F1 proves it equal); on differs only in the definitions
        for (a, b) in off.dtos.iter().zip(&on.dtos) {
            assert_eq!((&a.words, &a.passage_ref_dtos, &a.bolded_phrases), (&b.words, &b.passage_ref_dtos, &b.bolded_phrases));
        }
        let off_f = doc_stet::reader_findings(&t, &[], &Compat::as_built(), lang);
        let on_f = doc_stet::reader_findings(&t, &[], &Compat::as_built().with_overrides("bullet_styles").unwrap(), lang);
        assert!(off_f.iter().any(|f| f.code == "definition_style_read_as_plain"), "{lang}: off says which styles it leaves plain");
        assert!(on_f.iter().any(|f| f.code == "definition_style_read_as_bullet"), "{lang}: on says which styles it reads as list items");
        assert!(!off_f.iter().any(|f| f.code == "definition_style_read_as_bullet"));
        // the flag is a different key, so the two outputs do not serve each other
        let req = StetRequest { lang0_code: lang.to_string(), lang1_code: "en".to_string(), use_increased_line_spacing: false };
        assert_ne!(stet_key(&req, &Compat::as_built()), stet_key(&req, &Compat::as_built().with_overrides("bullet_styles").unwrap()));
    }
}

/// The job of a real document: serialisable, the same entries as the builder's, the strings of the source language.
#[test]
fn the_job_carries_the_entries_and_the_source_language_strings() {
    let oracle = fixture("stet_oracle.json.gz");
    let books = typed_books();
    let doc = &oracle["docs"]["f3_fr__en"];
    let req: StetRequest = serde_json::from_value(doc["request"].clone()).unwrap();
    let dtos: Vec<WordEntryDto> = serde_json::from_value(oracle["f1"]["fr"]["dtos"].clone()).unwrap();
    let types = |l: &str| -> Vec<String> { doc["resource_types"][l]["types"].as_array().unwrap().iter().map(|t| t[0].as_str().unwrap().to_string()).collect() };
    let p = plan("fr", "en", &types("fr"), &types("en"), &pairs(&doc["lang0_book_codes_and_names"]));
    let built = build_entries(&BuildInput { lang0: "fr", lang1: "en", lang0_type: &p.lang0_type, lang1_type: &p.lang1_type, dtos: &dtos, source_books: &loaded(doc, "lang0", &books), target_books: &loaded(doc, "lang1", &books) }, &Compat::as_built()).unwrap();
    let n = built.entries.len();
    let now = NowParts { year: 2026, month: 11, day: 26, hour: 12, minute: 0, second: 0 };
    let job = build_job(&req, built, &now, &Compat::as_built()).unwrap();
    assert_eq!(job.entries.len(), n);
    assert_eq!(job.column_headers.len(), 4);
    let json = serde_json::to_string(&job).unwrap();
    let back: doc_stet::StetDocJob = serde_json::from_str(&json).unwrap();
    assert_eq!(back, job);
    assert!(!job.header_phrase.is_empty() && !job.footer_phrase.is_empty());
}

#[test]
fn the_crafted_sources_read_and_the_findings_name_what_python_drops() {
    let en = english();
    let oracle = fixture("stet_oracle.json.gz");
    for (name, file, lang0, lang1) in [("f4_en_es419", "stet_en.docx", "en", "es-419"), ("f4_es419_en", "stet_es-419.docx", "es-419", "en")] {
        let doc = &oracle["docs"][name];
        let l0 = pairs(&doc["book_lists"][lang0]);
        let l1 = pairs(&doc["book_lists"][lang1]);
        let got = read_source(&table(&crafted(file)), &ctx(lang0, lang1, &l0, &l1, &en), &Compat::as_built());
        assert_eq!(dtos_json(&got.dtos), doc["dtos"], "{name}");
    }
}

/// What the reader and the row parser say about the 13 bundled files that Python does without a word: counts per finding code and language (printed; CI keeps the log).
#[test]
fn what_the_13_bundled_files_make_visible_that_python_leaves_silent() {
    let oracle = fixture("stet_oracle.json.gz");
    let en = english();
    let mut total: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for (lang, rec) in oracle["f1"].as_object().unwrap() {
        let l0 = pairs(&rec["book_lists"][lang.as_str()]);
        let l1 = pairs(&rec["book_lists"]["en"]);
        let t = table(&bundled(lang));
        let c = ctx(lang, "en", &l0, &l1, &en);
        let compat = Compat::as_built();
        let r = read_source(&t, &c, &compat);
        let mut per: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
        for f in doc_stet::reader_findings(&t, &[], &compat, lang).iter().chain(r.findings.iter()) {
            *per.entry(f.code.to_string()).or_default() += 1;
            *total.entry(f.code.to_string()).or_default() += 1;
        }
        eprintln!("FINDINGS {lang}: {per:?}");
    }
    eprintln!("FINDINGS all 13: {total:?}");
}

/// The word entries of one oracle document under a flag set (the same inputs as F3/F4: Python's parsed entries, Python's book lists and resource types, the verse
/// maps Python left).
fn entries_of(oracle: &Value, doc: &Value, books: &std::collections::HashMap<(String, String, String), doc_verse::BookVerses>, compat: &Compat) -> Vec<doc_stet::WordEntry> {
    let req: StetRequest = serde_json::from_value(doc["request"].clone()).unwrap();
    let dtos_value = match doc["dtos_in_f1"].as_str() {
        Some(l) => &oracle["f1"][l]["dtos"],
        None => &doc["dtos"],
    };
    let dtos: Vec<WordEntryDto> = serde_json::from_value(dtos_value.clone()).unwrap();
    let types = |l: &str| -> Vec<String> { doc["resource_types"][l]["types"].as_array().unwrap().iter().map(|t| t[0].as_str().unwrap().to_string()).collect() };
    let p = plan(&req.lang0_code, &req.lang1_code, &types(&req.lang0_code), &types(&req.lang1_code), &pairs(&doc["lang0_book_codes_and_names"]));
    build_entries(&BuildInput { lang0: &req.lang0_code, lang1: &req.lang1_code, lang0_type: &p.lang0_type, lang1_type: &p.lang1_type, dtos: &dtos, source_books: &loaded(doc, "lang0", books), target_books: &loaded(doc, "lang1", books) }, compat).unwrap().entries
}

/// How many passages of the 11 documents the captain's default (round 8: the text of a bridge under every member verse, `bridge_aware_lookup`) changes against
/// Python's, as pinned by this test; the list is in `stet_bridge_changes.json` (`DOC_STET_SAMPLE_OUT`), which CI keeps.
const BRIDGE_PASSAGES_CHANGED: usize = 0;

/// The golden re-pinned for exactly one difference. The default set (`Compat::standard()`) builds the same entries as Python's everywhere except a verse inside a
/// bridge (`3` of `3-4`): Python prints nothing for it, the default prints the bridge's text. Every changed passage is such a case: its text was empty on the
/// changed side, is not now, and nothing else in the passage (reference, badge, marked-up text, the other side) differs. With the flag off the default set is
/// Python again (`-bridge_aware_lookup,-bullet_styles`; `f3_f4_...` above runs on `as_built()`). The entries here are built from Python's own parsed entries, so
/// the bullet flag (a source-reading flag) cannot change them.
#[test]
fn the_default_set_differs_from_python_only_where_a_bridge_member_verse_had_no_text() {
    let oracle = fixture("stet_oracle.json.gz");
    let books = typed_books();
    let default = Compat::default();
    assert_eq!(default.differences_from_as_built(), vec!["+bridge_aware_lookup", "+bullet_styles"]);
    assert_eq!(Compat::default().with_overrides("-bridge_aware_lookup,-bullet_styles").unwrap(), Compat::as_built(), "the two flags off is the as-Python comparison");
    let (mut compared, mut changes): (usize, Vec<Value>) = (0, Vec::new());
    let mut empty_as_built = 0;
    let mut per_doc: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for (name, doc) in oracle["docs"].as_object().unwrap() {
        let py = entries_of(&oracle, doc, &books, &Compat::as_built());
        let ours = entries_of(&oracle, doc, &books, &default);
        assert_eq!(py.len(), ours.len(), "{name}");
        for (a, b) in py.iter().zip(&ours) {
            assert!(a.words == b.words && a.strongs_numbers == b.strongs_numbers && a.definition == b.definition && a.bolded_phrases == b.bolded_phrases, "{name}: {:?}", a.words);
            assert_eq!(a.passage_entries.len(), b.passage_entries.len(), "{name}: {:?}", a.words);
            for (p, q) in a.passage_entries.iter().zip(&b.passage_entries) {
                compared += 1;
                empty_as_built += usize::from(p.source_text_with_bolding.is_none() && p.source_text.is_empty() || p.target_text.is_empty());
                assert!(
                    p.source_reference == q.source_reference
                        && p.target_reference == q.target_reference
                        && p.occurrence_index == q.occurrence_index
                        && p.occurrence_total == q.occurrence_total
                        && p.source_text_with_bolding == q.source_text_with_bolding,
                    "{name}: {:?}: the reference, the badge or the marked-up text changed",
                    a.words
                );
                let mut sides = Vec::new();
                for (side, was, now, was_p, now_p) in [("source", &p.source_text, &q.source_text, &p.source_paragraphs, &q.source_paragraphs), ("target", &p.target_text, &q.target_text, &p.target_paragraphs, &q.target_paragraphs)] {
                    if was != now || was_p != now_p {
                        assert!(was.is_empty() && !now.is_empty(), "{name}: {:?} {} {side}: only an empty text may change (was {was:?}, now {now:?})", a.words, p.source_reference);
                        sides.push(side);
                    }
                }
                if !sides.is_empty() {
                    *per_doc.entry(name.clone()).or_default() += 1;
                    changes.push(serde_json::json!({"document": name, "words": a.words, "source_reference": p.source_reference, "target_reference": p.target_reference, "sides_that_gain_text": sides, "source_text_now": q.source_text, "target_text_now": q.target_text}));
                }
            }
        }
    }
    eprintln!("BRIDGE: {} of {compared} passages change under the default set (verse inside a bridge now prints the bridge's text): {per_doc:?}", changes.len());
    eprintln!("BRIDGE: {empty_as_built} passages have an empty source or target text as built (a verse the book lacks, a book not loaded, a range...); none of them is a verse inside a bridge");
    if let Ok(out) = std::env::var("DOC_STET_SAMPLE_OUT") {
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(std::path::Path::new(&out).join("stet_bridge_changes.json"), serde_json::to_string_pretty(&serde_json::json!({"compared": compared, "changed": changes.len(), "per_document": per_doc, "passages": changes})).unwrap()).unwrap();
    }
    assert_eq!(changes.len(), BRIDGE_PASSAGES_CHANGED, "the passages the bridge default changes, pinned");
}

/// The mechanism on a bridge of our own, since the 11 documents' references never land inside one: verse 3 of a book whose only text for it is the bridge `3-4`.
/// As built (Python) the passage is empty on both sides; the default set prints the bridge's text under verse 3, and the finding says so.
#[test]
fn a_verse_inside_a_bridge_prints_the_bridge_s_text_by_default_and_nothing_as_python_does() {
    use doc_stet::{LoadedBook, PassageRefDto};
    let name = doc_lookup::tables_gen::RESOURCE_TYPE_CODES_AND_NAMES.iter().find(|(c, _)| *c == "ulb").map(|(_, n)| (*n).to_string()).unwrap();
    let chapters = serde_json::json!({"1": [["1", "<span class=\"verse\">\nOne.\n</span>"], ["3-4", "<span class=\"verse\">\nThree and four.\n</span>"]]});
    let book = |lang: &str| LoadedBook { lang: lang.into(), resource_type_name: name.clone(), national_book_name: "Juan".into(), verses: support::book_from_oracle("jhn", &chapters) };
    let dto = WordEntryDto {
        words: vec!["w".into()],
        passage_ref_dtos: vec![PassageRefDto { lang0_code: "en".into(), lang1_code: "es".into(), book_code: "jhn".into(), book_name: "John".into(), chapter_num: 1, source_reference: "John 1:3".into(), target_reference: "John 1:3".into(), verse_refs: vec!["3".into()], source_text_with_bolding: None }],
        ..WordEntryDto::default()
    };
    let (src, tgt) = (vec![book("en")], vec![book("es")]);
    let input = BuildInput { lang0: "en", lang1: "es", lang0_type: "ulb", lang1_type: "ulb", dtos: std::slice::from_ref(&dto), source_books: &src, target_books: &tgt };
    let py = build_entries(&input, &Compat::as_built()).unwrap();
    assert_eq!((py.entries[0].passage_entries[0].source_text.as_str(), py.entries[0].passage_entries[0].target_text.as_str()), ("", ""), "Python prints nothing for a verse inside a bridge");
    assert!(py.findings.iter().any(|f| f.code == "verse_inside_bridge"), "{:?}", py.findings.iter().map(|f| &f.code).collect::<Vec<_>>());
    let ours = build_entries(&input, &Compat::default()).unwrap();
    let p = &ours.entries[0].passage_entries[0];
    assert_eq!((p.source_text.as_str(), p.target_text.as_str()), ("Three and four.", "Three and four."), "the default prints the bridge's text under verse 3");
    assert_eq!(p.source_paragraphs, vec!["Three and four.".to_string()]);
    assert!(ours.findings.iter().any(|f| f.code == "verse_from_bridge"));
    // verse 1 is not in a bridge: the same in both
    let mut one = dto.clone();
    one.passage_ref_dtos[0].verse_refs = vec!["1".into()];
    one.passage_ref_dtos[0].source_reference = "John 1:1".into();
    let input = BuildInput { dtos: std::slice::from_ref(&one), ..input };
    assert_eq!(build_entries(&input, &Compat::as_built()).unwrap().entries[0].passage_entries[0].source_text, build_entries(&input, &Compat::default()).unwrap().entries[0].passage_entries[0].source_text);
}
