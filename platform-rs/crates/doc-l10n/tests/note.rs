#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The words of a note that sits inside one language's column (captain, 2026-12-12): the order is the column's own language, its parent, its approved related gateway, the document's
//! first language, English; approved text always, a machine draft only under the approval switch `draft`; an English column is English. Tested on a store of private-use languages
//! (never in the shipped catalog), under both values of the switch, and on the shipped catalog for the case the captain's hand test found (es-419 second, English first).

use doc_l10n::{shipped_store, source_hash, Approval, Catalog, DocumentNotes, Labeler, NoteStep, Store, COLUMN_NOTE_IDS, EN_JSON};
use serde_json::{json, Map, Value};

const RELATIONS: &str = r#"{"_source": "test fixture", "_date": "2026-12-12", "_rows": 2, "_dependents": 2, "_gateways": 2, "relations": {"qgw": ["qap"], "qgx": ["qdr"]}}"#;

/// The four notes of a language as `[<tag>] <English>`, approved or draft.
fn catalog(lang: &str, state: &str) -> Catalog {
    let english = doc_l10n::store().english();
    let (mut messages, mut states) = (Map::new(), Map::new());
    for id in COLUMN_NOTE_IDS {
        let en = english.get(id).unwrap().message.source();
        messages.insert(id.to_string(), Value::String(format!("[{lang}] {en}")));
        states.insert(id.to_string(), json!({"state": state, "en": source_hash(en)}));
    }
    Catalog::translation(lang, &Value::Object(messages).to_string(), Some(&Value::Object(states).to_string())).unwrap()
}

/// qap: approved. qap-xx: no catalog of its own (parent qap). qgw: no catalog, its gateway is qap. qfi: approved (a "first language"). qdr: machine draft only.
/// qdp: a draft whose parent qdp-parent... (see the test). qgx: no catalog, its gateway is qdr (a draft).
fn store(approval: Approval, approved: &[&str], drafts: &[&str]) -> Store {
    let mut store = Store::new(Catalog::english(EN_JSON).unwrap());
    store.set_relations(RELATIONS).unwrap();
    for l in approved {
        store.add(catalog(l, "approved"));
    }
    for l in drafts {
        store.add_draft(catalog(l, "draft"));
    }
    store.set_accept_drafts(approval == Approval::Draft);
    store
}

fn labeler(approval: Approval, approved: &[&str], drafts: &[&str]) -> Labeler {
    Labeler::with_store(store(approval, approved, drafts))
}

const MISSING: &str = "common_verse_missing_note";

fn read(l: &Labeler, column: &str, first: &str) -> (String, NoteStep, bool) {
    let n = l.note_words(MISSING, column, first, None);
    (n.text(), n.step, n.draft)
}

/// Both switch values; `body` gets the labeler of each and which it is.
fn both(approved: &[&str], drafts: &[&str], body: impl Fn(&Labeler, Approval)) {
    for approval in [Approval::Required, Approval::Draft] {
        body(&labeler(approval, approved, drafts), approval);
    }
}

#[test]
fn the_columns_own_language_answers_first() {
    // approved text is read under both switch values; English first language does not matter
    both(&["qap", "qfi"], &[], |l, _| {
        assert_eq!(read(l, "qap", "qfi"), ("[qap] not in this Bible".into(), NoteStep::Own, false));
        assert_eq!(read(l, "QAP", "en"), ("[qap] not in this Bible".into(), NoteStep::Own, false), "the tag is read as the catalogs do: any case");
    });
}

#[test]
fn then_its_parent() {
    both(&["qap", "qfi"], &[], |l, _| {
        assert_eq!(read(l, "qap-xx", "qfi"), ("[qap] not in this Bible".into(), NoteStep::Parent, false));
    });
}

#[test]
fn then_its_approved_related_gateway_only_when_the_tag_and_its_parent_have_no_words() {
    both(&["qap", "qfi"], &[], |l, _| {
        assert_eq!(read(l, "qgw", "qfi"), ("[qap] not in this Bible".into(), NoteStep::Gateway, false), "qgw has no words; its gateway qap has: before the first language qfi");
    });
    // the parent comes before the gateway: qap-xx has the relation of its parent only through the chain, but its parent qap has words first
    both(&["qap", "qfi"], &[], |l, _| {
        assert_eq!(read(l, "qap-xx", "qfi").1, NoteStep::Parent);
    });
}

#[test]
fn then_the_documents_first_language_then_english() {
    both(&["qfi"], &[], |l, _| {
        assert_eq!(read(l, "qzz", "qfi"), ("[qfi] not in this Bible".into(), NoteStep::First, false), "no words in qzz, its parent or any gateway: the first language's");
        assert_eq!(read(l, "qzz-xx", "qfi").1, NoteStep::First);
        assert_eq!(read(l, "qzz", "qzy"), ("not in this Bible".into(), NoteStep::English, false), "nothing in the first language either: English");
        assert_eq!(read(l, "qzz", "en"), ("not in this Bible".into(), NoteStep::English, false));
        assert_eq!(read(l, "qzz", ""), ("not in this Bible".into(), NoteStep::English, false));
        // an empty column is the first language's
        assert_eq!(read(l, "", "qfi"), ("[qfi] not in this Bible".into(), NoteStep::Own, false));
    });
}

#[test]
fn an_english_column_is_english_whatever_the_first_language_has() {
    both(&["qfi", "qap"], &[], |l, _| {
        for column in ["en", "en-gb", "EN"] {
            assert_eq!(read(l, column, "qfi"), ("not in this Bible".into(), NoteStep::Own, false), "{column}");
        }
    });
}

#[test]
fn a_gateway_comes_before_the_first_language_and_a_parent_before_a_gateway() {
    both(&["qap", "qfi"], &[], |l, _| {
        // qgw: its gateway qap answers, not the first language qfi
        assert_eq!(read(l, "qgw", "qfi").0, "[qap] not in this Bible");
        // the first language's own chain is read after the column's: a first language qgw answers through its gateway qap
        assert_eq!(read(l, "qzz", "qgw"), ("[qap] not in this Bible".into(), NoteStep::First, false));
    });
}

#[test]
fn a_draft_is_read_only_under_the_switch_draft_and_never_as_approved() {
    // own draft only
    let required = labeler(Approval::Required, &["qfi"], &["qdr"]);
    assert_eq!(read(&required, "qdr", "qfi"), ("[qfi] not in this Bible".into(), NoteStep::First, false), "required: the draft is skipped, the first language answers");
    assert_eq!(read(&required, "qdr", "en"), ("not in this Bible".into(), NoteStep::English, false));
    let draft = labeler(Approval::Draft, &["qfi"], &["qdr"]);
    assert_eq!(read(&draft, "qdr", "qfi"), ("[qdr] not in this Bible".into(), NoteStep::Own, true), "draft: the column's own draft, marked draft");
    assert_eq!(read(&draft, "qdr", "en"), ("[qdr] not in this Bible".into(), NoteStep::Own, true));
    // a draft of the gateway
    assert_eq!(read(&draft, "qgx", "qfi"), ("[qdr] not in this Bible".into(), NoteStep::Gateway, true));
    assert_eq!(read(&required, "qgx", "qfi").1, NoteStep::First);
    // the first language's draft
    assert_eq!(read(&draft, "qzz", "qdr"), ("[qdr] not in this Bible".into(), NoteStep::First, true));
    assert_eq!(read(&required, "qzz", "qdr"), ("not in this Bible".into(), NoteStep::English, false));
}

#[test]
fn approved_text_beats_a_draft_of_the_same_language_and_an_own_draft_beats_an_approved_parent() {
    // the same language approved and drafted: approved, not a draft
    let both_kinds = labeler(Approval::Draft, &["qap"], &["qap"]);
    assert_eq!(read(&both_kinds, "qap", "en"), ("[qap] not in this Bible".into(), NoteStep::Own, false));
    // an own draft (qap-xx) before an approved parent (qap): under draft the order is own first, under required the parent
    let draft = labeler(Approval::Draft, &["qap"], &["qap-xx"]);
    assert_eq!(read(&draft, "qap-xx", "en"), ("[qap-xx] not in this Bible".into(), NoteStep::Own, true));
    let required = labeler(Approval::Required, &["qap"], &["qap-xx"]);
    assert_eq!(read(&required, "qap-xx", "en"), ("[qap] not in this Bible".into(), NoteStep::Parent, false));
}

#[test]
fn the_words_the_document_has_always_had_are_read_after_approved_text_and_before_a_draft() {
    let legacy = |lang: &str| (lang == "qdr").then(|| "[legacy] {label}".to_string());
    let draft = labeler(Approval::Draft, &[], &["qdr"]);
    let n = draft.note_words("common_bridge_note", "qdr", "en", Some(&legacy));
    assert_eq!((n.fmt(&[("label", "3-4".into())]), n.step, n.draft), ("[legacy] 3-4".to_string(), NoteStep::Own, false));
    let approved = labeler(Approval::Draft, &["qdr"], &[]);
    assert_eq!(approved.note_words("common_bridge_note", "qdr", "en", Some(&legacy)).fmt(&[("label", "3-4".into())]), "[qdr] Text of the bridge 3-4.", "approved text first");
    assert!(draft.note_words("common_bridge_note", "qdr", "en", None).draft, "no legacy words: the draft");
}

#[test]
fn every_note_of_a_column_is_resolved_on_its_own() {
    let l = labeler(Approval::Draft, &["qap"], &["qdr"]);
    let c = l.column_notes("qdr", "qap", None);
    assert!(c.all().iter().all(|n| n.draft && n.language == "qdr"));
    assert_eq!(c.bridge_note("3-4"), "[qdr] Text of the bridge 3-4.");
    assert_eq!(c.bridge_template(), "[qdr] Text of the bridge {}.");
    assert_eq!(c.no_passage_text(), "[qdr] No text is available for this passage.");
    assert_eq!(c.no_verse_text("Gujarati (gu)"), "[qdr] No Bible text is available for Gujarati (gu) in the source catalog, so its verse cells are empty.");
    let e = l.column_notes("en", "qap", None);
    assert!(e.all().iter().all(|n| n.is_english() && !n.draft));
    assert_eq!(e.bridge_note("3-4"), "Text of the bridge 3-4.");
}

#[test]
fn the_key_follows_the_language_the_words_and_the_draft_mark_of_each_note() {
    let notes = |l: &Labeler, first: &str, second: &str| DocumentNotes { columns: vec![l.column_notes(first, first, None), l.column_notes(second, first, None)] };
    let approved = labeler(Approval::Draft, &["qap", "qfi"], &[]);
    // English only: no suffix, the key is what it always was
    assert_eq!(notes(&approved, "en", "en").key_suffix(), "");
    // a language with no words in a document whose first language is English: English notes, no suffix
    assert_eq!(notes(&approved, "en", "qzz").key_suffix(), "");
    let a = notes(&approved, "en", "qap");
    let suffix = a.key_suffix();
    assert!(suffix.starts_with("_n") && suffix.len() == 10, "{suffix}");
    // the same words in the other column are another key; so is another language
    assert_ne!(notes(&approved, "qap", "en").key_suffix(), suffix);
    assert_ne!(notes(&approved, "en", "qfi").key_suffix(), suffix);
    // a draft is never the same cache entry as approved text, even for the same words
    let drafts = labeler(Approval::Draft, &[], &["qap"]);
    let d = notes(&drafts, "en", "qap");
    assert!(d.uses_draft() && !a.uses_draft());
    assert_ne!(d.key_suffix(), suffix);
    // a changed word is another key
    let mut changed = a.clone();
    changed.columns[1].verse_missing = labeler(Approval::Draft, &["qfi"], &[]).note_words(MISSING, "qfi", "en", None);
    assert_ne!(changed.key_suffix(), suffix);
    // the findings: one per language of a draft, not said twice, nothing for approved text
    assert!(a.findings(&[]).is_empty());
    let f = d.findings(&[]);
    assert_eq!(f.len(), 1);
    assert_eq!((f[0]["code"].as_str(), f[0]["label_language"].as_str(), f[0]["lang"].as_str(), f[0]["severity"].as_str()), (Some("labels_used_draft"), Some("qap"), Some("qap"), Some("info")));
    assert!(d.findings(&["qap"]).is_empty(), "a language the label set already said is not said again");
}

/// The captain's hand test: a Passages document with English first and es-419 second said "not in this Bible" in the es-419 column. With the shipped catalog, the switch `draft`, and
/// es-419 as the column, the note is the es-419 draft; the English column is English; under `required` (no approved text of the notes exists) nothing changes.
#[test]
fn the_shipped_es_419_draft_is_the_es_419_columns_note_under_the_switch_draft() {
    let draft = Labeler::with_store(shipped_store(Approval::Draft));
    let required = Labeler::with_store(shipped_store(Approval::Required));
    for (first, second) in [("en", "es-419"), ("es-419", "en")] {
        let es = if second == "es-419" { second } else { first };
        let n = draft.note_words(MISSING, es, first, None);
        assert_eq!((n.text().as_str(), n.language.as_str(), n.step, n.draft), ("no est\u{e1} en esta Biblia", "es-419", NoteStep::Own, true), "{first}+{second}");
        let en = draft.note_words(MISSING, "en", first, None);
        assert_eq!((en.text().as_str(), en.language.as_str(), en.draft), ("not in this Bible", "en", false), "{first}+{second}: the English column stays English");
        let r = required.note_words(MISSING, es, first, None);
        assert_eq!((r.text().as_str(), r.language.as_str(), r.draft), ("not in this Bible", "en", false), "{first}+{second}: required, no approved text exists: English");
    }
    // the bridge note, the line of a passage with no text and the notice are es-419's too
    let c = draft.column_notes("es-419", "en", None);
    assert_eq!(c.bridge_note("3-4"), "Texto de los vers\u{ed}culos unidos 3-4.");
    assert_eq!(c.no_passage_text(), "No hay texto disponible para este pasaje.");
    assert!(c.no_verse_text("Gujarati (gu)").starts_with("No hay texto b\u{ed}blico disponible para Gujarati (gu)"));
    // a regional tag with no draft of its own reads its parent's draft (es-mx has none: es is not drafted either, so its gateway/first language answers): it never reads English when a step has words
    let mx = draft.note_words(MISSING, "es-mx", "es-419", None);
    assert!(mx.language == "es-419" || mx.language == "es", "{}", mx.language);
    assert!(draft.note_words(MISSING, "zq", "es-419", None).language == "es-419", "a language with no words reads the first language's, not English");
    assert!(required.note_words(MISSING, "zq", "es-419", None).is_english());
}
