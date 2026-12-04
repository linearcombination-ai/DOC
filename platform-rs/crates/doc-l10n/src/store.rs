//! The catalogs together: the fallback chain, what may be read, and the label sets of a document.
//!
//! **What may be read.** English always. Any other language's message only when its state is `approved`, it records the hash of the English text that is
//! now in the source (an English change resets approval), it parses, and it uses exactly the placeholders the English one does. Everything else is skipped,
//! never shown.
//!
//! **The chain for a language** (captain, rounds 13 and 15): the exact tag (`es-419`), its parents (`es`), the approved related gateway language (the table
//! in `catalog/gateways.json`, and its parents), English. A tag with a script subtag (`ur-deva`) is not a child of the plain language (`ur`): the script
//! decides how it is written.
//!
//! **Labels, whole set or nothing.** A document's labels are a group of ids (every id with one of some prefixes, such as `doc_` and `common_`). A language's labels are used only
//! when *every* id of the group is readable in it; otherwise the next language of the chain is tried for the whole group, and at the end English. A reader
//! never sees two languages mixed in one document's labels. [`Store::lookup`] is the other rule, per string, for pages where a half-translated language is
//! fine.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use crate::catalog::{source_hash, Catalog, Entry, State};
use crate::error::L10nError;
use crate::message::Arg;

/// Which step of the chain answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The requested tag itself (including English asked for as English).
    Exact,
    /// A parent of the requested tag (`es-419` asked, `es` answered).
    Parent,
    /// The related gateway language (or one of its parents).
    Gateway,
    /// English, the last resort.
    English,
}

#[derive(Debug)]
pub struct Store {
    en: Catalog,
    others: BTreeMap<String, Catalog>,
    gateways: BTreeMap<String, String>,
}

/// The parent of a language tag, lower case, or `None` (a script subtag stands alone; a private-use `x` goes with what follows it).
pub fn parent(tag: &str) -> Option<String> {
    let mut parts: Vec<&str> = tag.split('-').collect();
    if parts.len() < 2 {
        return None;
    }
    let last = parts.pop().unwrap_or("");
    if last.len() == 4 && last.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    if parts.last() == Some(&"x") {
        parts.pop();
    }
    if parts.is_empty() {
        return None;
    }
    Some(parts.join("-"))
}

fn normalize(tag: &str) -> String {
    tag.trim().replace('_', "-").to_ascii_lowercase()
}

impl Store {
    pub fn new(en: Catalog) -> Store {
        Store { en, others: BTreeMap::new(), gateways: BTreeMap::new() }
    }

    pub fn add(&mut self, catalog: Catalog) {
        self.others.insert(normalize(catalog.lang()), catalog);
    }

    /// `{"tl": "en", ...}`: language to its related gateway language, flat JSON; an entry whose value is not a string is an error. A key that starts with `_` is a comment (source, pin) and is skipped.
    pub fn set_gateways(&mut self, json: &str) -> Result<(), L10nError> {
        let value: serde_json::Value = serde_json::from_str(json).map_err(|e| L10nError::Shape(e.to_string()))?;
        let serde_json::Value::Object(map) = value else { return Err(L10nError::Shape("gateways: not an object".into())) };
        for (k, v) in map {
            if k.starts_with('_') {
                continue; // `_source`, `_pin`, `_note`: where the table came from, not a language
            }
            let serde_json::Value::String(g) = v else { return Err(L10nError::Shape(format!("gateways: `{k}` is not a string"))) };
            self.gateways.insert(normalize(&k), normalize(&g));
        }
        Ok(())
    }

    pub fn english(&self) -> &Catalog {
        &self.en
    }

    pub fn catalog(&self, lang: &str) -> Option<&Catalog> {
        if normalize(lang) == "en" {
            return Some(&self.en);
        }
        self.others.get(&normalize(lang))
    }

    pub fn languages(&self) -> Vec<&str> {
        self.others.keys().map(String::as_str).collect()
    }

    fn gateway_of(&self, tag: &str) -> Option<&str> {
        let mut t = Some(tag.to_string());
        while let Some(x) = t {
            if let Some(g) = self.gateways.get(&x) {
                return Some(g);
            }
            t = parent(&x);
        }
        None
    }

    /// The languages to try for `lang`, in order, each with the step that it is; always ends with English.
    pub fn chain(&self, lang: &str) -> Vec<(String, Step)> {
        let tag = normalize(lang);
        let mut out: Vec<(String, Step)> = Vec::new();
        let push = |t: String, s: Step, out: &mut Vec<(String, Step)>| {
            if !out.iter().any(|(x, _)| *x == t) {
                out.push((t, s));
            }
        };
        if tag.is_empty() || tag == "en" {
            return vec![("en".to_string(), if tag == "en" { Step::Exact } else { Step::English })];
        }
        push(tag.clone(), Step::Exact, &mut out);
        let mut p = parent(&tag);
        while let Some(x) = p {
            push(x.clone(), Step::Parent, &mut out);
            p = parent(&x);
        }
        if let Some(g) = self.gateway_of(&tag) {
            let mut c = Some(g.to_string());
            while let Some(x) = c {
                push(x.clone(), Step::Gateway, &mut out);
                c = parent(&x);
            }
        }
        push("en".to_string(), Step::English, &mut out);
        out
    }

    /// The entry of `lang` for `id` if it may be read (see the module doc).
    pub fn readable(&self, lang: &str, id: &str) -> Option<&Entry> {
        let lang = normalize(lang);
        let english = self.en.get(id)?;
        if lang == "en" {
            return Some(english);
        }
        let entry = self.others.get(&lang)?.get(id)?;
        if entry.state != State::Approved || entry.source_hash.as_deref() != Some(source_hash(english.message.source()).as_str()) {
            return None;
        }
        let (mine, theirs) = (entry.message.placeholders().ok()?, english.message.placeholders().ok()?);
        let mut a = mine;
        let mut b = theirs;
        a.sort();
        b.sort();
        (a == b).then_some(entry)
    }

    /// Per string: the first language of the chain that has `id` readable, with the step.
    pub fn lookup(&self, lang: &str, id: &str) -> Option<(String, Step, &Entry)> {
        self.chain(lang).into_iter().find_map(|(l, step)| self.readable(&l, id).map(|e| (l, step, e)))
    }

    /// The ids of a label group: every English id that starts with one of `prefixes`.
    pub fn group(&self, prefixes: &[&str]) -> Vec<&str> {
        self.en.ids().filter(|id| prefixes.iter().any(|p| id.starts_with(p))).collect()
    }

    /// The labels of a document in `lang`: the first language of the chain whose whole group is readable (English at the end, which always is).
    pub fn labels(&self, lang: &str, prefixes: &[&str]) -> Labels<'_> {
        let ids = self.group(prefixes);
        for (cand, step) in self.chain(lang) {
            if cand == "en" || ids.iter().all(|id| self.readable(&cand, id).is_some()) {
                return Labels { store: self, requested: normalize(lang), lang: cand, step, prefixes: prefixes.iter().map(|p| (*p).to_string()).collect() };
            }
        }
        Labels { store: self, requested: normalize(lang), lang: "en".to_string(), step: Step::English, prefixes: prefixes.iter().map(|p| (*p).to_string()).collect() }
    }
}

/// The labels of one document: a language chosen for the whole group, and the group.
#[derive(Clone, Debug)]
pub struct Labels<'a> {
    store: &'a Store,
    requested: String,
    lang: String,
    step: Step,
    prefixes: Vec<String>,
}

impl Labels<'_> {
    /// The language the document asked for, and the one whose words it got (for a note such as "these labels are English because es-419 has no approved set").
    pub fn requested(&self) -> &str {
        &self.requested
    }
    pub fn language(&self) -> &str {
        &self.lang
    }
    pub fn step(&self) -> Step {
        self.step
    }

    fn entry(&self, id: &str) -> Option<&Entry> {
        if !self.prefixes.iter().any(|p| id.starts_with(p.as_str())) {
            return None;
        }
        self.store.readable(&self.lang, id)
    }

    /// A message that takes no placeholder.
    pub fn text(&self, id: &str) -> Option<&str> {
        self.entry(id)?.message.plain()
    }

    /// A message with its placeholders filled.
    pub fn fmt(&self, id: &str, args: &[(&str, Arg<'_>)]) -> Result<String, L10nError> {
        self.entry(id).ok_or_else(|| L10nError::Unknown(id.to_string()))?.message.format(&self.lang, args)
    }

    /// The catalog version of this label set: the first 8 hex digits of a SHA-256 over every id of the group and the text that will be written for it
    /// *after the fallback*. Two documents with the same words have the same version, whichever language the words came from; a change to a language
    /// that is not used here does not move it. It is what goes into a document's cache key once the labels follow a language (not yet: today every
    /// label is English and the key is unchanged).
    pub fn version(&self) -> String {
        let mut hasher = Sha256::new();
        for id in self.store.group(&self.prefixes.iter().map(String::as_str).collect::<Vec<_>>()) {
            hasher.update(id.as_bytes());
            hasher.update([0]);
            if let Some(e) = self.entry(id) {
                hasher.update(e.message.source().as_bytes());
            }
            hasher.update([0]);
        }
        hasher.finalize().iter().take(4).map(|b| format!("{b:02x}")).collect()
    }
}
