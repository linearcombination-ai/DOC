//! A language's catalog: Sefer's file shape (one flat JSON object, snake_case ids to ICU messages) plus the approval state of each message, kept in a
//! second file beside it so the message file stays exactly what Sefer's tools and the Svelte side read.
//!
//! ```text
//! catalog/en.json              {"doc_chapter_label": "Chapter {number}", ...}      the source; every message is approved by definition
//! catalog/es-419.json          same ids, translated
//! catalog/es-419.states.json   {"doc_chapter_label": {"state": "approved", "en": "1a2b3c4d"}, ...}
//! ```
//!
//! `en` in a state is the hash of the English text the translation was made from ([`source_hash`]); when the English changes the translation stops being
//! read until a person approves it again. A message with no state is a draft.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use crate::error::L10nError;
use crate::message::Message;

/// Where a translation stands. Only [`State::Approved`] is ever read for a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    Draft,
    Proposed,
    Approved,
}

impl State {
    pub fn parse(s: &str) -> Option<State> {
        match s {
            "draft" => Some(State::Draft),
            "proposed" => Some(State::Proposed),
            "approved" => Some(State::Approved),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            State::Draft => "draft",
            State::Proposed => "proposed",
            State::Approved => "approved",
        }
    }
}

/// One message with its state.
#[derive(Debug)]
pub struct Entry {
    pub message: Message,
    pub state: State,
    /// [`source_hash`] of the English text this message translated (`None` for English itself, and for a draft that never recorded it).
    pub source_hash: Option<String>,
}

/// The first 8 hex digits of the SHA-256 of an English message text: what a translation records about its source.
pub fn source_hash(english: &str) -> String {
    let digest = Sha256::digest(english.as_bytes());
    digest.iter().take(4).map(|b| format!("{b:02x}")).collect()
}

/// A language's messages by id.
#[derive(Debug)]
pub struct Catalog {
    lang: String,
    entries: BTreeMap<String, Entry>,
}

fn flat(json: &str) -> Result<BTreeMap<String, String>, L10nError> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|e| L10nError::Shape(e.to_string()))?;
    let serde_json::Value::Object(map) = value else { return Err(L10nError::Shape("not an object".into())) };
    let mut out = BTreeMap::new();
    for (k, v) in map {
        match v {
            serde_json::Value::String(s) => {
                out.insert(k, s);
            }
            _ => return Err(L10nError::Shape(format!("`{k}` is not a string"))),
        }
    }
    Ok(out)
}

impl Catalog {
    /// An English catalog with no message (what the build falls back to if the compiled-in file were unreadable; a test holds that it is not).
    pub fn empty() -> Catalog {
        Catalog { lang: "en".to_string(), entries: BTreeMap::new() }
    }

    /// The source language: every message is approved, none records a source hash.
    pub fn english(json: &str) -> Result<Catalog, L10nError> {
        let entries = flat(json)?.into_iter().map(|(id, text)| (id, Entry { message: Message::new(text), state: State::Approved, source_hash: None })).collect();
        Ok(Catalog { lang: "en".to_string(), entries })
    }

    /// Another language: the messages file and, if there is one, its states file.
    pub fn translation(lang: &str, messages_json: &str, states_json: Option<&str>) -> Result<Catalog, L10nError> {
        let messages = flat(messages_json)?;
        let mut states: BTreeMap<String, (State, Option<String>)> = BTreeMap::new();
        if let Some(text) = states_json {
            let value: serde_json::Value = serde_json::from_str(text).map_err(|e| L10nError::Shape(e.to_string()))?;
            let serde_json::Value::Object(map) = value else { return Err(L10nError::Shape("states: not an object".into())) };
            for (id, v) in map {
                let state = v.get("state").and_then(|s| s.as_str()).and_then(State::parse).ok_or_else(|| L10nError::Shape(format!("states: `{id}` has no valid state")))?;
                let en = v.get("en").and_then(|s| s.as_str()).map(str::to_string);
                states.insert(id, (state, en));
            }
        }
        let entries = messages
            .into_iter()
            .map(|(id, text)| {
                let (state, source_hash) = states.get(&id).cloned().unwrap_or((State::Draft, None));
                (id, Entry { message: Message::new(text), state, source_hash })
            })
            .collect();
        Ok(Catalog { lang: lang.to_string(), entries })
    }

    pub fn lang(&self) -> &str {
        &self.lang
    }

    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.entries.get(id)
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
