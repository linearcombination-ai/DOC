#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! G6 of the right-to-left plan: the direction of a heart language's content is the API's `direction` plus a reviewed override file (`catalog/direction_overrides.json`), and a
//! test that lists the disagreements between the direction and the script of the language's own name. The API flag of a language outside the gateway set is not available
//! offline (the worker has no network), so the evidence the test can read is the gateway flag file (`doc-l10n/catalog/gateway_flags.json`: own name and direction of the
//! flagged languages) and each override's own `national_name`.

use std::collections::BTreeMap;
use std::path::Path;

use doc_docx::script::starts_rtl;
use doc_jobs::direction::{content_direction, override_for, overrides};
use doc_model::model::Direction;

fn is_rtl(d: Direction) -> bool {
    d.is_rtl()
}

#[test]
fn the_override_file_is_well_formed_and_each_entry_is_backed_by_the_script_of_the_languages_own_name() {
    assert!(!overrides().is_empty());
    for (code, o) in overrides() {
        assert_eq!(code, &code.to_ascii_lowercase(), "{code}: keys are lower case");
        assert!(!code.contains('-') && !code.contains('_'), "{code}: an entry is for a language; its regions read it by their parents");
        assert!(o.direction == "ltr" || o.direction == "rtl", "{code}: {}", o.direction);
        assert!(!o.reason.trim().is_empty() && !o.national_name.trim().is_empty(), "{code}: a reason and the evidence are required");
        assert_eq!(starts_rtl(&o.national_name), o.direction == "rtl", "{code}: the script of `{}` disagrees with the override `{}`", o.national_name, o.direction);
    }
    let raw: serde_json::Value = serde_json::from_str(doc_jobs::direction::OVERRIDES_JSON).unwrap();
    assert_eq!(raw["_status"], "UNREVIEWED DRAFT", "nothing here has been reviewed");
}

#[test]
fn the_override_is_looked_up_by_tag_then_parent_and_never_for_another_script() {
    for tag in ["pes", "PES", "pes-IR", "pes_IR", "pes-ir-x-dialect"] {
        assert!(override_for(tag).is_some(), "{tag}");
        assert!(is_rtl(content_direction(tag, "ltr")), "{tag}: the override wins over a wrong flag");
        assert!(is_rtl(content_direction(tag, "")), "{tag}");
    }
    for tag in ["pes-Latn", "pes-latn-IR", "fr", "ur-Deva", "qxr", ""] {
        assert!(override_for(tag).is_none(), "{tag}");
    }
    // no entry: the API's flag, as before
    assert!(is_rtl(content_direction("qxr", "RTL")) && !is_rtl(content_direction("qxr", "ltr")) && !is_rtl(content_direction("qxr", "")));
    assert!(!is_rtl(content_direction("pes-Latn", "ltr")), "a Latin-script Persian text is the API's to say");
}

/// The disagreements, listed: every language of the gateway flag file whose own name is in a right-to-left script but is not flagged `rtl` (or the other way round), after the
/// reviewed overrides. Today it holds one language, Hausa, accepted above (its own name is Ajami, its text Latin); when the flag file is refreshed and a language disagrees the test names it, and the fix is an entry in the override file (or,
/// when the name is the odd one out, a reviewed exception here). An override the API already agrees with is stale.
#[test]
fn the_gateway_flag_file_agrees_with_the_script_of_each_languages_own_name_after_the_reviewed_overrides() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../doc-l10n/catalog/gateway_flags.json");
    let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let flags: BTreeMap<String, (String, String)> = raw["flags"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), (v["national_name"].as_str().unwrap_or("").to_string(), v["direction"].as_str().unwrap_or("ltr").to_string()))).collect();
    assert!(flags.len() >= 30, "{}", flags.len());
    // reviewed exceptions: a language whose own name is in one script and whose text is in the other. Hausa: the API's national name is the Ajami spelling (هَوُسَ), the Hausa
    // texts DOC reads (Bibles, notes) are in the Latin script (Boko) and the API flags it `ltr`: the flag is the right one and the name is the odd one out
    let accepted = ["ha"];
    let mut disagreements = Vec::new();
    for (code, (name, api)) in &flags {
        let by_name = starts_rtl(name);
        let served = is_rtl(content_direction(code, api));
        if by_name != served && !accepted.contains(&code.as_str()) {
            disagreements.push(format!("{code}: own name `{name}` is {} script, the content is served {} (API flag `{api}`)", if by_name { "right-to-left" } else { "left-to-right" }, if served { "rtl" } else { "ltr" }));
        }
    }
    assert!(disagreements.is_empty(), "add a reviewed override to catalog/direction_overrides.json, or accept the language above:\n{}", disagreements.join("\n"));
    // the right-to-left languages of the set are the three the web picker serves
    let rtl: Vec<&String> = flags.iter().filter(|(c, (_, d))| is_rtl(content_direction(c, d))).map(|(c, _)| c).collect();
    assert_eq!(rtl, ["arb", "fa", "ur"], "{rtl:?}");
    // an override that the flag file already agrees with is stale (only a language of the file can be checked)
    for code in overrides().keys() {
        if let Some((_, api)) = flags.get(code.as_str()) {
            assert_ne!(api, &overrides()[code].direction, "{code}: the API already says so, the override is stale");
        }
    }
}
