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
//! * **A language is offered** ([`WebStore::languages`]) when its own `common_language_name` (the name of the language in the language) is readable; the list is sorted by
//!   that name (collation), and carries the English name from `common_language_english_name` for the search.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::catalog::Catalog;
use crate::store::{no_relative_gateway, Step, Store};
use crate::languages::{web_drafts, WEB_EN};
use crate::{Approval, L10nError};

/// Approved translations of the web areas: `(area, language, messages, states)`. None is approved yet (the drafts below are all a machine's).
const WEB_APPROVED: [(&str, &str, &str, &str); 0] = [];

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
    /// The name of the language in English (`common_language_english_name`, a message of the language's own files), so a reader can find a language by its English name where
    /// the browser's own data has none (Ilocano, Papuan Malay, Plateau Malagasy, Tok Pisin). `None` when the language's files do not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub english_name: Option<String>,
}

impl WebStore {
    /// Build the store over the shipped web files with `approval`.
    pub fn new(approval: Approval) -> WebStore {
        WebStore::from_parts(&WEB_EN, &WEB_APPROVED, &web_drafts(), approval).with_gateways(crate::GATEWAY_RELATIONS_JSON, crate::GATEWAY_FLAGS_JSON, crate::GATEWAY_ALIASES_JSON, crate::GATEWAY_EXCEPTIONS_JSON)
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

    /// The languages the picker offers: English first, then each language whose own name is readable now, **sorted by that own name** with the Unicode root collation
    /// (ICU4X `icu_collator`: Latin letters first, accents ignored at the first level, then the other scripts in the collation's script order), ties by code.
    /// Not by code: with dozens of languages in six scripts a reader looks for the shape of their own name.
    pub fn languages(&self) -> Vec<WebLanguage> {
        let mut codes: Vec<String> = self.store.languages().into_iter().map(str::to_string).collect();
        codes.extend(self.store.draft_languages().into_iter().map(str::to_string));
        codes.sort();
        codes.dedup();
        let plain = |code: &str, id: &str| self.store.readable(code, id).and_then(|e| e.message.plain()).map(str::to_string);
        let english = WebLanguage {
            code: "en".to_string(),
            name: self.store.english().get("common_language_name").and_then(|e| e.message.plain()).unwrap_or("English").to_string(),
            english_name: self.store.english().get("common_language_english_name").and_then(|e| e.message.plain()).map(str::to_string),
        };
        let mut others: Vec<WebLanguage> = codes
            .into_iter()
            .filter_map(|code| {
                let name = plain(&code, "common_language_name")?;
                let english_name = plain(&code, "common_language_english_name");
                Some(WebLanguage { code, name, english_name })
            })
            .collect();
        let collator = icu_collator::Collator::try_new(icu_collator::CollatorPreferences::default(), icu_collator::options::CollatorOptions::default()).ok();
        others.sort_by(|a, b| {
            let by_name = match &collator {
                Some(c) => c.compare(&a.name, &b.name),
                None => a.name.cmp(&b.name), // the collator's data is compiled in; this only keeps the function total
            };
            by_name.then_with(|| a.code.cmp(&b.code))
        });
        let mut out = vec![english];
        out.extend(others);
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
        let version = self.version_of(&language, &messages, b"");
        Served { requested, language, approval: self.approval.as_str(), version, messages }
    }
    /// 8 hex digits over the switch, the language, an extra marker (empty for the default route) and the messages.
    fn version_of(&self, language: &str, messages: &BTreeMap<String, String>, marker: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.approval.as_str().as_bytes());
        hasher.update([0]);
        hasher.update(language.as_bytes());
        if !marker.is_empty() {
            hasher.update([2]);
            hasher.update(marker);
        }
        for (id, text) in messages {
            hasher.update([0]);
            hasher.update(id.as_bytes());
            hasher.update([1]);
            hasher.update(text.as_bytes());
        }
        hasher.finalize().iter().take(4).map(|b| format!("{b:02x}")).collect()
    }

    /// Read the gateway data the resolver needs into this store: the relation snapshot, the flag snapshot, the alias and the exceptions tables (what [`WebStore::new`] does with the
    /// shipped files). Data that is refused leaves the store as it was (no relation table, no set): [`WebStore::served_related`] then has nothing to resolve with.
    pub fn with_gateways(mut self, relations_json: &str, flags_json: &str, aliases_json: &str, exceptions_json: &str) -> WebStore {
        if crate::GatewaySet::parse(flags_json, aliases_json, exceptions_json).is_ok() && self.store.set_relations(relations_json).is_ok() {
            let _ = self.store.set_gateway_set(flags_json, aliases_json, exceptions_json);
        }
        self
    }

    /// The `?related=1` form of [`WebStore::served`], **under the approval switch `draft` only** (`None` under `required`: the caller serves the default route's answer, so
    /// nothing changes for approved mode). The browser asks for the language it speaks, a heart language such as Batanga; the answer is, in this order:
    ///
    /// 1. the language itself when its words, or its parent's, can be read (`step` `exact` or `parent`: `fr-CA` is answered by `fr`);
    /// 2. else the words of its gateway language, resolved by [`Store::resolve_gateway`] (the captain's rule: exceptions, then the first relation in ascending code order that is in the
    ///    flagged set after the aliases) when that language has words to serve (`step` `gateway`; `language` says which language answered, `requested` stays the tag asked for);
    /// 3. else English (`step` `english`, no messages).
    ///
    /// The `version` carries a marker, so it is never the ETag of the same language asked for by name.
    pub fn served_related(&self, lang: &str) -> Option<(Served, &'static str)> {
        if self.approval != Approval::Draft {
            return None;
        }
        let direct = self.served(lang);
        if direct.language != "en" {
            let step = if direct.language == crate::store::normalize_tag(&direct.requested) { "exact" } else { "parent" };
            let version = self.version_of(&direct.language, &direct.messages, b"related");
            return Some((Served { version, ..direct }, step));
        }
        let gateway = self.store.resolve_gateway(lang).and_then(|r| r.gateway().map(str::to_string)).filter(|g| g != "en");
        if let Some(g) = gateway {
            let via = self.served(&g);
            if via.language != "en" {
                let version = self.version_of(&via.language, &via.messages, b"related");
                return Some((Served { requested: direct.requested, language: via.language, approval: via.approval, version, messages: via.messages }, "gateway"));
            }
        }
        let version = self.version_of("en", &direct.messages, b"related");
        Some((Served { version, ..direct }, "english"))
    }
}

static WEB_STORE: OnceLock<WebStore> = OnceLock::new();

/// The web catalogs of this process, with the approval switch read once from the environment (as [`crate::store`] does for the documents).
pub fn web_store() -> &'static WebStore {
    WEB_STORE.get_or_init(|| WebStore::new(Approval::from_env()))
}
