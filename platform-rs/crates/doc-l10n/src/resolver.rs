//! Which gateway language a heart language reads its words from: the captain-approved rule of the gateway-language round (2026-12-05), as a pure function.
//!
//! **The rule.** For a heart language:
//!
//! 1. the reviewer's **exceptions table** (`catalog/gateway_exceptions.json`) wins over the data: it gives a gateway language or `none` (the words stay English). The lookup is by the
//!    heart language's tag, then its parents, as every lookup here is;
//! 2. otherwise a heart language that **is itself** one of the aliased languages `pt`, `es` or `ar` (the alias table's `heart_aliases`) reads the alias target directly
//!    (`pt-br`, `es-419`, `arb`), as do its dialect tags (`es-ES`); it does not go through its own relations (captain, 2026-12-05);
//! 3. otherwise its **relations** (the API's `gateway_language_to_dependent_language`, the snapshot `catalog/gateway_relations.json`) are taken in **ascending code order**
//!    (byte order of the lower-cased code: the API has no order of its own), each read through the **alias table** (`catalog/gateway_aliases.json`: `pt` to `pt-br`, `es` to
//!    `es-419`, `ar` to `arb`, ...), and the **first one that is in the set** is the answer ("first relation" means this);
//! 4. no relation, or none in the set after the aliases, is no gateway: the words stay English. A relation to `en` is an answer too (the set holds English, the source): the caller
//!    reads it as English.
//!
//! **The set** is the languages the API itself flags as gateways (`catalog/gateway_flags.json`, a dated snapshot written by `ci/refresh_gateway_flags.py`): 37 on 2026-12-05, English
//! among them, **plus the languages the captain added by hand** (`members_added` in `catalog/gateway_aliases.json`: Dutch, `nl`, 2026-12-05, which the API does not flag but which has
//! label files of its own). 38 members in all; `flagged()` stays the API's 37. It is not DOC's own list of 96 (`catalog/gateways.json`), which says only which tab of the language page a language is on and which the chain's explicit step
//! still reads in `required` mode.
//!
//! This replaces the earlier rule C (the order of `catalog/gateway_curation.json`, by content count) **only under the approval switch `draft`**: `Store::chain` and everything built on
//! it ([`crate::Store::labels`], [`crate::Labeler`]) use this rule when the store accepts drafts, and rule C, unchanged, when it does not.

use std::collections::{BTreeMap, BTreeSet};

use crate::error::L10nError;
use crate::store::parent;

/// What an entry of the exceptions table says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Exception {
    /// A gateway language of the set: the heart language reads it.
    Gateway(String),
    /// `"none"`: no gateway, the words stay English.
    None,
}

/// How [`resolve_gateway`] answered, with enough to count the outcomes and to explain one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolved {
    /// The exceptions table decided (for the heart tag `key`, which may be a parent of the tag asked for): a gateway, or `None` for "none".
    Exception { key: String, gateway: Option<String> },
    /// The first relation (ascending code order) that is in the set after the aliases: `relation` is the code as the API names it (`pt`), `gateway` what it was read as (`pt-br`).
    Relation { relation: String, gateway: String },
    /// The heart language is itself `heart` (`pt`, `es`, `ar`, or a dialect tag of one: `heart` is the key that matched), read as `gateway` (`pt-br`, `es-419`, `arb`) without its relations.
    SelfAlias { heart: String, gateway: String },
    /// The language has relations, but none is in the set even after the aliases (`ms`, `zlm`, `bg`, `bi`, `bem`, `abs`, ...).
    NotInSet,
    /// The language has no relation at all.
    NoRelation,
}

impl Resolved {
    /// The gateway language the heart language reads, when there is one. `Some("en")` is possible (the language's only gateway is English); the caller reads it as English.
    pub fn gateway(&self) -> Option<&str> {
        match self {
            Resolved::Exception { gateway, .. } => gateway.as_deref(),
            Resolved::Relation { gateway, .. } | Resolved::SelfAlias { gateway, .. } => Some(gateway),
            Resolved::NotInSet | Resolved::NoRelation => None,
        }
    }
}

/// The set of gateway languages with the two tables of the rule. Built by [`GatewaySet::parse`]; every code is kept lower-case.
#[derive(Clone, Debug, Default)]
pub struct GatewaySet {
    members: BTreeSet<String>,
    flagged: usize,
    date: String,
    added: BTreeSet<String>,
    aliases: BTreeMap<String, String>,
    heart_aliases: BTreeSet<String>,
    exceptions: BTreeMap<String, Exception>,
    exceptions_status: String,
    exceptions_owner: String,
}

fn shape(what: &str, m: &str) -> L10nError {
    L10nError::Shape(format!("{what}: {m}"))
}

fn top(json: &str, what: &str) -> Result<serde_json::Map<String, serde_json::Value>, L10nError> {
    match serde_json::from_str::<serde_json::Value>(json).map_err(|e| shape(what, &e.to_string()))? {
        serde_json::Value::Object(map) => Ok(map),
        _ => Err(shape(what, "not an object")),
    }
}

fn norm(tag: &str) -> String {
    tag.trim().replace('_', "-").to_ascii_lowercase()
}

impl GatewaySet {
    /// Read the three files: the flag snapshot (`catalog/gateway_flags.json`: `_date`, `_flagged`, `flags`), the alias table (`aliases`) and the exceptions table (`_status`, `_owner`,
    /// `exceptions`). Refused (nothing is built) when: the flag count in the header is not the number of flags; the set is empty; an alias points at a language that is not in the set,
    /// or starts at one that is; an alias is to itself; an exception names a gateway that is not in the set; a value is not a string.
    pub fn parse(flags_json: &str, aliases_json: &str, exceptions_json: &str) -> Result<GatewaySet, L10nError> {
        let f = top(flags_json, "gateway flags")?;
        let date = f.get("_date").and_then(serde_json::Value::as_str).ok_or_else(|| shape("gateway flags", "`_date` is missing"))?.to_string();
        let count = f.get("_flagged").and_then(serde_json::Value::as_u64).ok_or_else(|| shape("gateway flags", "`_flagged` is missing"))? as usize;
        let Some(serde_json::Value::Object(flags)) = f.get("flags") else { return Err(shape("gateway flags", "`flags` is missing or not an object")) };
        let mut members: BTreeSet<String> = flags.keys().map(|k| norm(k)).collect();
        if members.len() != flags.len() || members.len() != count || members.is_empty() {
            return Err(shape("gateway flags", &format!("the header says {count} flagged languages, the data has {} ({} distinct)", flags.len(), members.len())));
        }
        let a = top(aliases_json, "gateway aliases")?;
        // languages the captain added to the set by hand: not API flags, so a flagged one named here is a mistake, and so is a repeat
        let mut added = BTreeSet::new();
        if let Some(value) = a.get("members_added") {
            let serde_json::Value::Object(extra) = value else { return Err(shape("gateway aliases", "`members_added` is not an object (language to the reason it was added)")) };
            for (code, why) in extra {
                if !why.is_string() {
                    return Err(shape("gateway aliases", &format!("`members_added` `{code}`: the reason is not a string")));
                }
                let code = norm(code);
                if !members.insert(code.clone()) {
                    return Err(shape("gateway aliases", &format!("`members_added` `{code}` is already flagged by the API or listed twice")));
                }
                added.insert(code);
            }
        }
        let Some(serde_json::Value::Object(alias_map)) = a.get("aliases") else { return Err(shape("gateway aliases", "`aliases` is missing or not an object")) };
        let mut aliases = BTreeMap::new();
        for (from, to) in alias_map {
            let serde_json::Value::String(to) = to else { return Err(shape("gateway aliases", &format!("`{from}` is not a string"))) };
            let (from, to) = (norm(from), norm(to));
            if from == to || members.contains(&from) || !members.contains(&to) {
                return Err(shape("gateway aliases", &format!("`{from}` to `{to}`: the target must be in the set, the source must not be, and they must differ")));
            }
            aliases.insert(from, to);
        }
        let mut heart_aliases = BTreeSet::new();
        if let Some(value) = a.get("heart_aliases") {
            let serde_json::Value::Array(list) = value else { return Err(shape("gateway aliases", "`heart_aliases` is not an array")) };
            for code in list {
                let serde_json::Value::String(code) = code else { return Err(shape("gateway aliases", "`heart_aliases` holds a value that is not a string")) };
                let code = norm(code);
                if !aliases.contains_key(&code) {
                    return Err(shape("gateway aliases", &format!("`heart_aliases` `{code}` has no alias to read it as")));
                }
                heart_aliases.insert(code);
            }
        }
        let e = top(exceptions_json, "gateway exceptions")?;
        let text = |k: &str| e.get(k).and_then(serde_json::Value::as_str).map(str::to_string);
        let exceptions_status = text("_status").ok_or_else(|| shape("gateway exceptions", "`_status` is missing or not a string"))?;
        let exceptions_owner = text("_owner").ok_or_else(|| shape("gateway exceptions", "`_owner` is missing or not a string (an empty string says there is no owner yet)"))?;
        let Some(serde_json::Value::Object(exc_map)) = e.get("exceptions") else { return Err(shape("gateway exceptions", "`exceptions` is missing or not an object")) };
        let mut exceptions = BTreeMap::new();
        for (heart, value) in exc_map {
            let serde_json::Value::String(v) = value else { return Err(shape("gateway exceptions", &format!("`{heart}` is not a string"))) };
            let v = norm(v);
            let exception = if v == "none" {
                Exception::None
            } else if members.contains(&v) {
                Exception::Gateway(v)
            } else {
                return Err(shape("gateway exceptions", &format!("`{heart}` names `{v}`, which is not in the gateway set (use a gateway of the set or \"none\")")));
            };
            if exceptions.insert(norm(heart), exception).is_some() {
                return Err(shape("gateway exceptions", &format!("`{heart}` is listed twice (case folded)")));
            }
        }
        Ok(GatewaySet { members, flagged: count, date, added, aliases, heart_aliases, exceptions, exceptions_status, exceptions_owner })
    }

    /// Is `code` (any case) a member of the set?
    pub fn contains(&self, code: &str) -> bool {
        self.members.contains(&norm(code))
    }

    /// The members, in code order.
    pub fn members(&self) -> impl Iterator<Item = &str> {
        self.members.iter().map(String::as_str)
    }

    /// The members that are drafting targets: every one except English, the source.
    pub fn targets(&self) -> impl Iterator<Item = &str> {
        self.members().filter(|m| *m != "en")
    }

    /// The languages added to the set by hand (not API flags), in code order.
    pub fn added(&self) -> impl Iterator<Item = &str> {
        self.added.iter().map(String::as_str)
    }

    /// The languages that read their alias target when they are the heart language themselves (`ar`, `es`, `pt`).
    pub fn heart_aliases(&self) -> impl Iterator<Item = &str> {
        self.heart_aliases.iter().map(String::as_str)
    }

    /// The number of flagged languages the snapshot records (English included): the API's count, not the size of the set (see [`GatewaySet::members`]).
    pub fn flagged(&self) -> usize {
        self.flagged
    }

    /// The day the flag snapshot was read.
    pub fn date(&self) -> &str {
        &self.date
    }

    /// What the alias table makes of a relation code (itself when it has no entry).
    pub fn alias(&self, code: &str) -> String {
        let c = norm(code);
        self.aliases.get(&c).cloned().unwrap_or(c)
    }

    /// The alias table, source to target.
    pub fn aliases(&self) -> &BTreeMap<String, String> {
        &self.aliases
    }

    /// The exceptions table, heart code to what it says.
    pub fn exceptions(&self) -> &BTreeMap<String, Exception> {
        &self.exceptions
    }

    /// The exceptions file's status line (`UNREVIEWED DRAFT` until a reviewer signs it) and its owner (empty until there is one).
    pub fn exceptions_review(&self) -> (&str, &str) {
        (&self.exceptions_status, &self.exceptions_owner)
    }
}

/// The captain-approved rule, as a pure function: see the module doc. `relations` is the heart language's relation codes as the data lists them, **in any order** (they are put in
/// ascending code order here), or empty when it has none. The heart tag is looked up in the exceptions table (and its parents) first.
pub fn resolve_gateway(heart: &str, relations: &[&str], set: &GatewaySet) -> Resolved {
    let mut tag = Some(norm(heart));
    while let Some(t) = tag {
        if let Some(exception) = set.exceptions.get(&t) {
            let gateway = match exception {
                Exception::Gateway(g) => Some(g.clone()),
                Exception::None => None,
            };
            return Resolved::Exception { key: t, gateway };
        }
        tag = parent(&t);
    }
    // a heart language that is itself `pt`, `es` or `ar` (or a dialect tag of one, never a member of the set) reads the alias target directly
    let mut tag = Some(norm(heart));
    while let Some(t) = tag {
        if set.members.contains(&t) {
            break;
        }
        if set.heart_aliases.contains(&t) {
            let gateway = set.alias(&t);
            return Resolved::SelfAlias { heart: t, gateway };
        }
        tag = parent(&t);
    }
    if relations.is_empty() {
        return Resolved::NoRelation;
    }
    let mut ordered: Vec<String> = relations.iter().map(|r| norm(r)).collect();
    ordered.sort_unstable();
    ordered.dedup();
    for relation in ordered {
        let gateway = set.alias(&relation);
        if set.members.contains(&gateway) {
            return Resolved::Relation { relation, gateway };
        }
    }
    Resolved::NotInSet
}
