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
//! **Relative gateways (rule C; stage 3 not started).** `catalog/gateway_relations.json` is a dated snapshot of DOC's language API: for a language, the
//! gateway languages it depends on, in a stored order (a placeholder order, not a ranking). [`Store::candidate_gateways`] reads that list. The chain tries them
//! through a **rule**, a function from the language and its candidate gateways to the gateways the chain may try, after the exact tag, its parents and the
//! explicit table, and before English ([`Store::chain_with`], [`Store::lookup_with`], [`Store::labels_with`]). A rule cannot invent a gateway: what it returns
//! that is not a candidate is dropped.
//!
//! **The default rule is C** (captain, 2026-12-04) under the approval switch `required`, [`Store::curated_gateways`]: a language with one gateway uses it; a language with several uses them all, in the
//! order of `catalog/gateway_curation.json` (key: the sorted gateways joined with `+`, such as `ar+arb`), so the first of them that has a whole approved label set
//! answers. The curation file is today an **UNREVIEWED DRAFT** (ordered by content count, seeded by machine; it names a place for a reviewer). A combination the
//! file does not name (the snapshot was refreshed and the list was not) falls back to the snapshot's stored order. **Under the switch `draft` the related gateway is the resolver's**
//! ([`crate::resolve_gateway`], the captain's rule of the gateway-language round, 2026-12-05): one gateway, the first relation in ascending code order that is in the API's flagged set after the aliases,
//! unless the exceptions table says otherwise; `required` is rule C exactly as before. [`no_relative_gateway`] (none) is the rule that
//! gives the chain as it was before the snapshot. Nothing outside this crate asks the store for a chain, labels or a lookup of a language other than STET's twelve
//! (which are their own language, answered by the exact tag), so no document and no cache key changes (a test scans the workspace for it).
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
use crate::resolver::{resolve_gateway, GatewaySet, Resolved};

/// Which step of the chain answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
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

/// A rule for relative gateways: from the language (lower case) and its candidate gateways (lower case, in the snapshot's stored order) to the gateways the
/// chain may try, in order. See the module doc; the default is rule C, [`Store::curated_gateways`].
pub type GatewayRule<'a> = &'a dyn Fn(&str, &[&str]) -> Vec<String>;

/// The rule "no relative gateway": the chain, lookups and labels as they were before the snapshot existed. Not the default any more (rule C is).
pub fn no_relative_gateway(_lang: &str, _candidates: &[&str]) -> Vec<String> {
    Vec::new()
}

/// Where the relation snapshot came from, read from its header (`_source`, `_date`, `_rows`, `_dependents`, `_gateways`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelationsInfo {
    pub source: String,
    pub date: String,
    pub rows: usize,
    pub dependents: usize,
    pub gateways: usize,
}

#[derive(Debug)]
pub struct Store {
    en: Catalog,
    others: BTreeMap<String, Catalog>,
    /// the machine-drafted messages (`catalog/draft/`), by language; read only when [`Store::accepts_drafts`] (the approval switch is `draft`), and only
    /// for an id the language's approved catalog does not have
    drafts: BTreeMap<String, Catalog>,
    accept_drafts: bool,
    gateways: BTreeMap<String, String>,
    /// dependent language (lower case) to its gateway languages (lower case), in the order the snapshot lists them
    relations: BTreeMap<String, Vec<String>>,
    relations_info: Option<RelationsInfo>,
    /// sorted gateways joined with `+` to the order to try them in (the curation file)
    curation: BTreeMap<String, Vec<String>>,
    curation_info: Option<CurationInfo>,
    /// the set of gateway languages (the API's flag) with the alias and exceptions tables: the resolver of the approval switch `draft`
    gateway_set: Option<GatewaySet>,
}

/// The curation file's status line: `status` is `UNREVIEWED DRAFT` until a reviewer says otherwise, with their name and the date once there is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurationInfo {
    pub status: String,
    pub reviewed_by: Option<String>,
    pub reviewed_on: Option<String>,
    pub combinations: usize,
}

/// The parent of a language tag, lower case, or `None` (a script subtag stands alone; a private-use `x` goes with what follows it).
pub fn parent(tag: &str) -> Option<String> {
    let mut parts: Vec<&str> = tag.split('-').collect();
    if parts.len() < 2 {
        return None;
    }
    let last = parts.pop().unwrap_or("");
    if last.len() == 4 && last.chars().all(|c| c.is_ascii_alphabetic()) {
        // Simplified Chinese by script is the one script that is a child of its language: the Chinese drafts are Simplified, so `zh-Hans` and `cmn-Hans` read `zh` and `cmn`
        if last.eq_ignore_ascii_case("hans") && matches!(parts.as_slice(), ["zh"] | ["cmn"]) {
            return Some(parts.join("-"));
        }
        return None;
    }
    if parts.last() == Some(&"x") {
        parts.pop();
    }
    if parts.is_empty() {
        return None;
    }
    // Traditional Chinese by region (`zh-TW`, `zh-HK`, `zh-MO`, and Mandarin or Cantonese in them) is not a child of Simplified `zh`: the words of the Chinese drafts are Simplified
    // only, and a reader (or a document) that asked for Taiwan's or Hong Kong's Chinese reads English, as before the drafts. `zh-Hant` and `zh-Hant-TW` already stop at the script.
    if matches!(parts.as_slice(), ["zh"] | ["cmn"] | ["yue"]) && matches!(last, "tw" | "hk" | "mo") {
        return None;
    }
    Some(parts.join("-"))
}

/// A language tag as the catalogs spell it: lower case, an underscore read as a hyphen.
pub(crate) fn normalize_tag(tag: &str) -> String {
    normalize(tag)
}

fn normalize(tag: &str) -> String {
    tag.trim().replace('_', "-").to_ascii_lowercase()
}

/// The seven Bible version names that carry a native title and/or English descriptive words (`ayt`, `tbi`, `nav`, `blv`, `bpb`, `f10`, `cuv`). DOC gives them as they are in
/// every language: they are never machine-drafted (captain's decision, docs/L10N.md "What is machine-drafted"), so they are not part of any label group's translation: no draft
/// has them and the label set of every language shows the English catalog's text.
pub const NEVER_DRAFTED: [&str; 7] = [
    "doc_resource_name_ayt",
    "doc_resource_name_tbi",
    "doc_resource_name_nav",
    "doc_resource_name_blv",
    "doc_resource_name_bpb",
    "doc_resource_name_f10",
    "doc_resource_name_cuv",
];

impl Store {
    pub fn new(en: Catalog) -> Store {
        Store { en, others: BTreeMap::new(), drafts: BTreeMap::new(), accept_drafts: false, gateways: BTreeMap::new(), relations: BTreeMap::new(), relations_info: None, curation: BTreeMap::new(), curation_info: None, gateway_set: None }
    }

    pub fn add(&mut self, catalog: Catalog) {
        self.others.insert(normalize(catalog.lang()), catalog);
    }

    /// Keep a language's draft messages (`catalog/draft/<lang>.json` with its states file). They are never read unless [`Store::set_accept_drafts`] is on.
    pub fn add_draft(&mut self, catalog: Catalog) {
        self.drafts.insert(normalize(catalog.lang()), catalog);
    }

    /// The approval switch (`DOC_L10N_APPROVAL=draft`): with it on, a message in the draft state is read as if approved, provided it records the hash of the
    /// English text now in the source, parses and has the English placeholders (the same checks as for approved text), and the language's approved catalog
    /// does not have the id. Off (the default) nothing draft is ever read.
    pub fn set_accept_drafts(&mut self, on: bool) {
        self.accept_drafts = on;
    }

    pub fn accepts_drafts(&self) -> bool {
        self.accept_drafts
    }

    /// The languages that have draft messages (whether or not the switch is on).
    pub fn draft_languages(&self) -> Vec<&str> {
        self.drafts.keys().map(String::as_str).collect()
    }

    /// A language's draft catalog (for tests and the report; not what [`Store::readable`] reads unless the switch is on).
    pub fn draft_catalog(&self, lang: &str) -> Option<&Catalog> {
        self.drafts.get(&normalize(lang))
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

    /// The relation snapshot (`catalog/gateway_relations.json`, written by `ci/refresh_gateway_relations.py`): `{"_source", "_date", "_rows", "_dependents",
    /// "_gateways", "relations": {"cds": ["ar", "arb", "fr"], ...}}`. Checked on reading: the header counts must be what the data has (rows is the number of
    /// listed pairs), a list is non-empty strings without repeats, a language is not its own gateway, and two keys may not be the same language once lower-cased.
    /// The listed order of a language's gateways is kept as it is. Reading it changes nothing about the chain (see the module doc).
    pub fn set_relations(&mut self, json: &str) -> Result<RelationsInfo, L10nError> {
        let shape = |m: &str| L10nError::Shape(format!("gateway relations: {m}"));
        let value: serde_json::Value = serde_json::from_str(json).map_err(|e| shape(&e.to_string()))?;
        let serde_json::Value::Object(top) = value else { return Err(shape("not an object")) };
        let text = |k: &str| top.get(k).and_then(serde_json::Value::as_str).map(str::to_string).ok_or_else(|| shape(&format!("`{k}` is missing or not a string")));
        let count = |k: &str| top.get(k).and_then(serde_json::Value::as_u64).map(|n| n as usize).ok_or_else(|| shape(&format!("`{k}` is missing or not a number")));
        let (source, date) = (text("_source")?, text("_date")?);
        let (rows, dependents, gateways) = (count("_rows")?, count("_dependents")?, count("_gateways")?);
        let Some(serde_json::Value::Object(map)) = top.get("relations") else { return Err(shape("`relations` is missing or not an object")) };
        let mut relations: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut pairs = 0usize;
        let mut distinct: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for (dep, list) in map {
            let serde_json::Value::Array(items) = list else { return Err(shape(&format!("`{dep}` is not a list"))) };
            let dep_n = normalize(dep);
            let mut gates: Vec<String> = Vec::new();
            for item in items {
                let serde_json::Value::String(g) = item else { return Err(shape(&format!("`{dep}`: a gateway is not a string"))) };
                let g = normalize(g);
                if g.is_empty() || g == dep_n || gates.contains(&g) {
                    return Err(shape(&format!("`{dep}`: empty, repeated, or its own gateway: `{g}`")));
                }
                distinct.insert(g.clone());
                gates.push(g);
            }
            if gates.is_empty() {
                return Err(shape(&format!("`{dep}` has no gateway")));
            }
            pairs += gates.len();
            if relations.insert(dep_n, gates).is_some() {
                return Err(shape(&format!("`{dep}` is listed twice (case folded)")));
            }
        }
        if (pairs, relations.len(), distinct.len()) != (rows, dependents, gateways) {
            return Err(shape(&format!(
                "the header says {rows} rows, {dependents} dependents, {gateways} gateways; the data has {pairs}, {}, {}",
                relations.len(),
                distinct.len()
            )));
        }
        let info = RelationsInfo { source, date, rows, dependents, gateways };
        self.relations = relations;
        self.relations_info = Some(info.clone());
        Ok(info)
    }

    /// `catalog/gateway_curation.json`: `{"_status", "_reviewed_by", "_reviewed_on", "combinations": {"ar+arb": ["arb", "ar"], ...}}`. Each combination's list
    /// must be the same set of gateways as its key (lower case), without repeats; `_status` must be a string (a draft says `UNREVIEWED DRAFT`).
    pub fn set_curation(&mut self, json: &str) -> Result<CurationInfo, L10nError> {
        let shape = |m: &str| L10nError::Shape(format!("gateway curation: {m}"));
        let value: serde_json::Value = serde_json::from_str(json).map_err(|e| shape(&e.to_string()))?;
        let serde_json::Value::Object(top) = value else { return Err(shape("not an object")) };
        let status = top.get("_status").and_then(serde_json::Value::as_str).ok_or_else(|| shape("`_status` is missing or not a string"))?.to_string();
        let opt = |k: &str| top.get(k).and_then(serde_json::Value::as_str).map(str::to_string);
        let Some(serde_json::Value::Object(map)) = top.get("combinations") else { return Err(shape("`combinations` is missing or not an object")) };
        let mut curation = BTreeMap::new();
        for (key, list) in map {
            let serde_json::Value::Array(items) = list else { return Err(shape(&format!("`{key}` is not a list"))) };
            let mut order: Vec<String> = Vec::new();
            for item in items {
                let serde_json::Value::String(g) = item else { return Err(shape(&format!("`{key}`: a gateway is not a string"))) };
                let g = normalize(g);
                if order.contains(&g) {
                    return Err(shape(&format!("`{key}`: `{g}` is repeated")));
                }
                order.push(g);
            }
            let mut sorted = order.clone();
            sorted.sort();
            if sorted.len() < 2 || sorted.join("+") != *key {
                return Err(shape(&format!("`{key}`: the list is not the same set of gateways as the key")));
            }
            curation.insert(key.clone(), order);
        }
        let info = CurationInfo { status, reviewed_by: opt("_reviewed_by"), reviewed_on: opt("_reviewed_on"), combinations: curation.len() };
        self.curation = curation;
        self.curation_info = Some(info.clone());
        Ok(info)
    }

    /// The curation file's status, when one was read.
    pub fn curation_info(&self) -> Option<&CurationInfo> {
        self.curation_info.as_ref()
    }

    /// The set of gateway languages (`catalog/gateway_flags.json`) with the alias and exceptions tables, for the resolver ([`Store::resolve_gateway`]). Refused as
    /// [`GatewaySet::parse`] says; a refused file leaves the store without a set (and so with rule C under every switch).
    pub fn set_gateway_set(&mut self, flags_json: &str, aliases_json: &str, exceptions_json: &str) -> Result<(), L10nError> {
        self.gateway_set = Some(GatewaySet::parse(flags_json, aliases_json, exceptions_json)?);
        Ok(())
    }

    /// The set of gateway languages and its tables, when they were read.
    pub fn gateway_set(&self) -> Option<&GatewaySet> {
        self.gateway_set.as_ref()
    }

    /// The gateway language `lang` reads under the captain-approved rule of the gateway-language round ([`resolve_gateway`]): its exceptions, else its relations in ascending code order
    /// through the aliases, the first in the set. The relations are the language's own row of the snapshot, else its nearest parent's (as [`Store::candidate_gateways`]).
    /// `None` when no set was read.
    pub fn resolve_gateway(&self, lang: &str) -> Option<Resolved> {
        let set = self.gateway_set.as_ref()?;
        Some(resolve_gateway(lang, &self.candidate_gateways(lang), set))
    }

    /// Is the resolver the rule of this store's default chain? Only with the approval switch `draft` (drafts accepted) and a set read: `required` keeps rule C exactly.
    fn uses_resolver(&self) -> bool {
        self.accept_drafts && self.gateway_set.is_some()
    }

    /// Rule C, the default: one candidate is used as it is; several are used all, in the order the curation file gives for that exact set (the snapshot's
    /// stored order when the file does not name the set). See the module doc.
    pub fn curated_gateways(&self, _lang: &str, candidates: &[&str]) -> Vec<String> {
        if candidates.len() < 2 {
            return candidates.iter().map(|c| (*c).to_string()).collect();
        }
        let mut sorted: Vec<&str> = candidates.to_vec();
        sorted.sort_unstable();
        match self.curation.get(&sorted.join("+")) {
            Some(order) => order.clone(),
            None => candidates.iter().map(|c| (*c).to_string()).collect(),
        }
    }

    /// Where the relation snapshot came from, when one was read.
    pub fn relations_info(&self) -> Option<&RelationsInfo> {
        self.relations_info.as_ref()
    }

    /// The candidate gateways of `lang` in the snapshot's stored order (lower case): the list of the exact tag if it has one, else of the nearest parent that
    /// has one (`aoa-x-dialect` to `aoa`; a script subtag stands alone, as everywhere here); empty when there is none. **Not a chain step:** a rule decides
    /// what the chain does with it.
    pub fn candidate_gateways(&self, lang: &str) -> Vec<&str> {
        let mut t = Some(normalize(lang));
        while let Some(x) = t {
            if let Some(list) = self.relations.get(&x) {
                return list.iter().map(String::as_str).collect();
            }
            t = parent(&x);
        }
        Vec::new()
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

    /// The languages to try for `lang`, in order, each with the step that it is; always ends with English. Relative gateways by rule C ([`Store::curated_gateways`]),
    /// **except** with the approval switch `draft`, where they are the single gateway of the captain-approved resolver ([`Store::resolve_gateway`]).
    pub fn chain(&self, lang: &str) -> Vec<(String, Step)> {
        if self.uses_resolver() {
            self.chain_over(lang, &|tag| self.resolver_gateways(tag))
        } else {
            self.chain_with(lang, &|l, c| self.curated_gateways(l, c))
        }
    }

    /// The related gateway of the resolver for the chain: the one gateway it answers, unless that is English (English is always the last step, as itself) or nothing.
    fn resolver_gateways(&self, tag: &str) -> Vec<String> {
        match self.resolve_gateway(tag).as_ref().and_then(Resolved::gateway) {
            Some(g) if g != "en" => vec![g.to_string()],
            _ => Vec::new(),
        }
    }

    /// [`Store::chain`] with a rule for relative gateways: after the explicit table's gateway, the gateways `rule` returns for the language's candidates (only
    /// ones that are candidates), each followed by its parents, as steps of kind [`Step::Gateway`]; then English.
    pub fn chain_with(&self, lang: &str, rule: GatewayRule<'_>) -> Vec<(String, Step)> {
        self.chain_over(lang, &|tag| {
            let candidates = self.candidate_gateways(tag);
            if candidates.is_empty() {
                return Vec::new();
            }
            // a rule chooses among the candidates, it does not add languages; English is always the last step, as itself
            rule(tag, &candidates).into_iter().map(|g| normalize(&g)).filter(|g| g != "en" && candidates.contains(&g.as_str())).collect()
        })
    }

    /// The chain with `related` giving the relative gateways to try (lower-case, already chosen) after the explicit table's gateway.
    fn chain_over(&self, lang: &str, related: &dyn Fn(&str) -> Vec<String>) -> Vec<(String, Step)> {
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
        for g in related(&tag) {
            let mut c = Some(g);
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
        self.readable_kind(lang, id).map(|(e, _)| e)
    }

    /// Only approved text (never a draft, whatever the switch says): what a caller that must not change with the switch reads.
    pub fn readable_approved(&self, lang: &str, id: &str) -> Option<&Entry> {
        let lang = normalize(lang);
        let english = self.en.get(id)?;
        if lang == "en" {
            return Some(english);
        }
        let entry = self.others.get(&lang)?.get(id)?;
        (entry.state == State::Approved && Self::agrees(english, entry)).then_some(entry)
    }

    /// [`Store::readable`] with whether the text read is a draft (`true` only when the switch is on and the language's approved catalog had no readable
    /// message for `id`).
    pub fn readable_kind(&self, lang: &str, id: &str) -> Option<(&Entry, bool)> {
        if let Some(e) = self.readable_approved(lang, id) {
            return Some((e, false));
        }
        if !self.accept_drafts {
            return None;
        }
        let lang = normalize(lang);
        let english = self.en.get(id)?;
        let entry = self.drafts.get(&lang)?.get(id)?;
        (entry.state == State::Draft && Self::agrees(english, entry)).then_some((entry, true))
    }

    /// A translation is readable when it records the hash of the English text now in the source and uses exactly the English placeholders.
    fn agrees(english: &Entry, entry: &Entry) -> bool {
        if entry.source_hash.as_deref() != Some(source_hash(english.message.source()).as_str()) {
            return false;
        }
        let (Ok(mut a), Ok(mut b)) = (entry.message.placeholders(), english.message.placeholders()) else { return false };
        a.sort();
        b.sort();
        a == b
    }

    /// Per string: the first language of the chain that has `id` readable, with the step.
    pub fn lookup(&self, lang: &str, id: &str) -> Option<(String, Step, &Entry)> {
        self.chain(lang).into_iter().find_map(|(l, step)| self.readable(&l, id).map(|e| (l, step, e)))
    }

    /// [`Store::lookup`] with a rule for relative gateways ([`Store::chain_with`]).
    pub fn lookup_with(&self, lang: &str, id: &str, rule: GatewayRule<'_>) -> Option<(String, Step, &Entry)> {
        self.chain_with(lang, rule).into_iter().find_map(|(l, step)| self.readable(&l, id).map(|e| (l, step, e)))
    }

    /// The ids of a label group: every English id that starts with one of `prefixes`, except [`NEVER_DRAFTED`] (those are not translated, so a language is complete
    /// without them and a document in any language shows the English text).
    pub fn group(&self, prefixes: &[&str]) -> Vec<&str> {
        self.en.ids().filter(|id| prefixes.iter().any(|p| id.starts_with(p)) && !NEVER_DRAFTED.contains(id)).collect()
    }

    /// The labels of a document in `lang`: the first language of the chain whose whole group is readable (English at the end, which always is).
    pub fn labels(&self, lang: &str, prefixes: &[&str]) -> Labels<'_> {
        self.labels_over(lang, prefixes, self.chain(lang))
    }

    /// [`Store::labels`] with a rule for relative gateways ([`Store::chain_with`]).
    pub fn labels_with(&self, lang: &str, prefixes: &[&str], rule: GatewayRule<'_>) -> Labels<'_> {
        self.labels_over(lang, prefixes, self.chain_with(lang, rule))
    }

    fn labels_over(&self, lang: &str, prefixes: &[&str], chain: Vec<(String, Step)>) -> Labels<'_> {
        let ids = self.group(prefixes);
        for (cand, step) in chain {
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

    /// The ICU source of the message `id` in the chosen language (`None` for an id outside the group): what a [`crate::LabelSet`] carries.
    pub fn source(&self, id: &str) -> Option<&str> {
        self.entry(id).map(|e| e.message.source())
    }

    fn entry(&self, id: &str) -> Option<&Entry> {
        self.entry_kind(id).map(|(e, _)| e)
    }

    fn entry_kind(&self, id: &str) -> Option<(&Entry, bool)> {
        if !self.prefixes.iter().any(|p| id.starts_with(p.as_str())) {
            return None;
        }
        self.store.readable_kind(&self.lang, id)
    }

    /// Does any label of the group come from a draft (only possible when the approval switch is `draft`)?
    pub fn uses_draft(&self) -> bool {
        self.store.group(&self.prefixes.iter().map(String::as_str).collect::<Vec<_>>()).into_iter().any(|id| self.entry_kind(id).is_some_and(|(_, d)| d))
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
            if let Some((e, draft)) = self.entry_kind(id) {
                hasher.update(e.message.source().as_bytes());
                if draft {
                    // a draft is never the same cache entry as approved text, even when the words come out the same
                    hasher.update(b"\x01draft");
                }
            }
            hasher.update([0]);
        }
        hasher.finalize().iter().take(4).map(|b| format!("{b:02x}")).collect()
    }
}
