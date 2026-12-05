//! The words of the web pages (stage 4 of the plan): the catalogs the browser reads, served per language by the API.
//!
//! * **Files.** `catalog/web/<area>/en.json` is the English source of one area of the web (`common` for the words the apps and the shared kit use, `passages`,
//!   `stet`, and `doc` for DOC's own pages, slice 4b). Another language's text is `catalog/web/<area>/<lang>.json` with `<lang>.states.json` (approved) or
//!   `catalog/web/<area>/draft/<lang>.json` with its states file (drafts). Same file shape and the same states as the document catalogs; the areas stay separate
//!   on disk and are merged here into one catalog per language (their ids carry the area as a prefix, and a test holds them disjoint from each other and from the
//!   document ids).
//! * **The gate is the document gate.** [`web_store`] builds a [`Store`] over these files with the same rules as for documents: approved text is read when it
//!   records the hash of the English text now in the source and has the English placeholders; a draft is read only with the approval switch `draft`
//!   (`DOC_L10N_APPROVAL`) and never in front of approved text.
//! * **Per string, not per set.** A page may be half translated: [`WebStore::served`] answers for a language every id that the chain (exact tag, parents) can read
//!   in a language other than English; the browser takes English (compiled into the page) for every id that is missing, as Sefer's web does.
//! * **A language is offered** ([`WebStore::languages`]) when its own `common_language_name` (the name of the language in the language) is readable.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::catalog::Catalog;
use crate::store::{no_relative_gateway, Step, Store};
use crate::{Approval, L10nError};

/// The areas of the web catalogs, in the order they are merged.
pub const WEB_AREAS: [&str; 4] = ["common", "passages", "stet", "doc"];

/// The English source of each area (`catalog/web/<area>/en.json`).
pub const WEB_EN: [(&str, &str); 4] = [
    ("common", include_str!("../catalog/web/common/en.json")),
    ("passages", include_str!("../catalog/web/passages/en.json")),
    ("stet", include_str!("../catalog/web/stet/en.json")),
    ("doc", include_str!("../catalog/web/doc/en.json")),
];

/// Approved translations of the web areas: `(area, language, messages, states)`. None is approved yet (the drafts below are all a machine's).
const WEB_APPROVED: [(&str, &str, &str, &str); 0] = [];

macro_rules! web_draft {
    ($area:literal, $lang:literal) => {
        (
            $area,
            $lang,
            include_str!(concat!("../catalog/web/", $area, "/draft/", $lang, ".json")),
            include_str!(concat!("../catalog/web/", $area, "/draft/", $lang, ".states.json")),
        )
    };
}

macro_rules! web_drafts_of {
    ($lang:literal) => {
        [web_draft!("common", $lang), web_draft!("passages", $lang), web_draft!("stet", $lang), web_draft!("doc", $lang)]
    };
}

/// The machine-drafted web strings of the test round: `(area, language, messages, states)`, every message `draft`, each with the hash of the English text it was
/// drafted from. In the build, never read unless the approval switch is `draft`.
pub fn web_drafts() -> Vec<(&'static str, &'static str, &'static str, &'static str)> {
    let mut v = Vec::new();
    v.extend(web_drafts_of!("es-419"));
    v.extend(web_drafts_of!("fr"));
    v.extend(web_drafts_of!("hi"));
    v.extend(web_drafts_of!("id"));
    v.extend(web_drafts_of!("ne"));
    v.extend(web_drafts_of!("nl"));
    v
}

/// The merge of several areas' JSON objects into one object (the areas' ids are disjoint; a repeated id is an error).
fn merge(parts: &[&str]) -> Result<String, L10nError> {
    let mut out = serde_json::Map::new();
    for part in parts {
        let value: serde_json::Value = serde_json::from_str(part).map_err(|e| L10nError::Shape(e.to_string()))?;
        let serde_json::Value::Object(map) = value else { return Err(L10nError::Shape("not an object".into())) };
        for (k, v) in map {
            if out.insert(k.clone(), v).is_some() {
                return Err(L10nError::Shape(format!("`{k}` is in two areas")));
            }
        }
    }
    serde_json::to_string(&out).map_err(|e| L10nError::Shape(e.to_string()))
}

/// The web catalogs of the build with an approval: English plus every language that has approved or draft text.
pub struct WebStore {
    store: Store,
    approval: Approval,
}

/// What the browser is given for one language.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Served {
    /// The tag asked for.
    pub requested: String,
    /// The language the messages are in: the requested tag when at least one message could be read in it (or its parent: the first one that did), else `en`.
    pub language: String,
    /// The approval switch the server runs with (`required` or `draft`).
    pub approval: &'static str,
    /// 8 hex digits over the language, the switch and the messages: the ETag. It changes when a served text, the language or the switch changes.
    pub version: String,
    /// The messages that are not English: ICU source by id. An id that is missing is English in the page.
    pub messages: BTreeMap<String, String>,
}

/// A language the picker offers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WebLanguage {
    pub code: String,
    /// The name of the language in the language (`common_language_name`).
    pub name: String,
}

impl WebStore {
    /// Build the store over the shipped web files with `approval`.
    pub fn new(approval: Approval) -> WebStore {
        WebStore::from_parts(&WEB_EN, &WEB_APPROVED, &web_drafts(), approval)
    }

    /// Build a store from the given parts (for tests that need fixtures): the English areas and the approved and draft translations of `(area, lang, messages, states)`.
    pub fn from_parts(
        english: &[(&str, &str)],
        approved: &[(&str, &str, &str, &str)],
        drafts: &[(&str, &str, &str, &str)],
        approval: Approval,
    ) -> WebStore {
        let en_json = merge(&english.iter().map(|(_, j)| *j).collect::<Vec<_>>()).unwrap_or_else(|_| "{}".to_string());
        let en = Catalog::english(&en_json).unwrap_or_else(|_| Catalog::empty());
        let mut store = Store::new(en);
        for (is_draft, list) in [(false, approved), (true, drafts)] {
            let mut langs: Vec<&str> = list.iter().map(|(_, l, _, _)| *l).collect();
            langs.sort_unstable();
            langs.dedup();
            for lang in langs {
                let of_lang: Vec<&(&str, &str, &str, &str)> = list.iter().filter(|(_, l, _, _)| *l == lang).collect();
                let (Ok(messages), Ok(states)) = (merge(&of_lang.iter().map(|t| t.2).collect::<Vec<_>>()), merge(&of_lang.iter().map(|t| t.3).collect::<Vec<_>>())) else {
                    continue; // a broken file serves nothing for that language; tests/web.rs makes that impossible to ship
                };
                if let Ok(c) = Catalog::translation(lang, &messages, Some(&states)) {
                    if is_draft {
                        store.add_draft(c);
                    } else {
                        store.add(c);
                    }
                }
            }
        }
        store.set_accept_drafts(approval == Approval::Draft);
        WebStore { store, approval }
    }

    pub fn approval(&self) -> Approval {
        self.approval
    }

    /// The underlying store (English, approved and draft catalogs of the web areas), for tests.
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// Every id of the English catalog.
    pub fn ids(&self) -> Vec<&str> {
        self.store.english().ids().collect()
    }

    /// The languages the picker offers: English first, then each language whose own name is readable now (by code).
    pub fn languages(&self) -> Vec<WebLanguage> {
        let mut codes: Vec<String> = self.store.languages().into_iter().map(str::to_string).collect();
        codes.extend(self.store.draft_languages().into_iter().map(str::to_string));
        codes.sort();
        codes.dedup();
        let mut out = vec![WebLanguage { code: "en".to_string(), name: self.store.english().get("common_language_name").and_then(|e| e.message.plain()).unwrap_or("English").to_string() }];
        for code in codes {
            if let Some(entry) = self.store.readable(&code, "common_language_name") {
                if let Some(name) = entry.message.plain() {
                    out.push(WebLanguage { code, name: name.to_string() });
                }
            }
        }
        out
    }

    /// The messages of `lang`, per string through the chain (exact tag, parents; no relative gateway: the reader chose the language), English left to the page.
    pub fn served(&self, lang: &str) -> Served {
        let requested = lang.trim().to_string();
        let mut messages = BTreeMap::new();
        let mut language = "en".to_string();
        for id in self.store.english().ids() {
            if let Some((l, step, entry)) = self.store.lookup_with(&requested, id, &no_relative_gateway) {
                if step != Step::English && l != "en" {
                    if language == "en" {
                        language = l.clone();
                    }
                    messages.insert(id.to_string(), entry.message.source().to_string());
                }
            }
        }
        let mut hasher = Sha256::new();
        hasher.update(self.approval.as_str().as_bytes());
        hasher.update([0]);
        hasher.update(language.as_bytes());
        for (id, text) in &messages {
            hasher.update([0]);
            hasher.update(id.as_bytes());
            hasher.update([1]);
            hasher.update(text.as_bytes());
        }
        let version = hasher.finalize().iter().take(4).map(|b| format!("{b:02x}")).collect();
        Served { requested, language, approval: self.approval.as_str(), version, messages }
    }
}

static WEB_STORE: OnceLock<WebStore> = OnceLock::new();

/// The web catalogs of this process, with the approval switch read once from the environment (as [`crate::store`] does for the documents).
pub fn web_store() -> &'static WebStore {
    WEB_STORE.get_or_init(|| WebStore::new(Approval::from_env()))
}
