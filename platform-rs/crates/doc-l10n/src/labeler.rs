//! The labels of a generated document: which language's words it is written in, and the data a builder needs to write them.
//!
//! A document (DOC's, Passages', STET's) asks a [`Labeler`] for the label set of a language ([`Labeler::resolve`]) and gets a [`LabelSet`]: the language whose
//! words answered, the chain step that answered, the catalog version of those words, and the ICU source of every label of the document's group. Nothing in a
//! `LabelSet` needs the store afterwards, so it can be handed to a writer, a child process or the interleaver as data (it is `Serialize`/`Deserialize`).
//!
//! **Rules** (captain, rounds 13 to 21; the mechanics are [`Store::labels`]):
//!
//! * Only approved text is read. The chain is the exact tag, its parents, the approved related gateway language (rule C, the default), English.
//! * The set is whole or nothing: a language answers only when *every* label of the document's group is readable in it ([`Group`]); otherwise the next step of
//!   the chain answers for the whole group, at the end English. A document never mixes two languages' labels.
//! * **English is as it was.** A set that resolved to English carries no messages: every label is read from the English catalog by [`crate::text`] and
//!   [`crate::fmt`], the very code path that wrote the English documents before the labels followed a language.
//! * The catalog version ([`LabelSet::version`]) is that of the words written after the fallback; [`key_suffix`] turns the sets a document uses into the
//!   suffix of its cache key: `_l<8 hex>` for each distinct non-English version, nothing at all when every label is English.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::message::{Arg, Message};
use crate::store::{Step, Store};

/// A label group: the ids a document kind writes. A language's labels are used for the document only when the whole group is approved in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Group {
    /// DOC's documents: resource-type names, title page, testament phrases, "Chapter N", the page footer, and the list separator.
    Doc,
    /// Passages: title, header, footer and the bridge note.
    Passages,
    /// STET: header, footer, date format and the four column titles. The bridge note is not in the group: it is a draft in the 12 languages that have the
    /// rest approved, and a language must not lose its approved labels for it (see `doc-stet`'s `labels`).
    Stet,
}

impl Group {
    /// The id prefixes of the group (an id is in the group when it starts with one of them).
    pub fn prefixes(self) -> &'static [&'static str] {
        match self {
            Group::Doc => &["doc_", "common_list_separator"],
            Group::Passages => &["passages_", "common_bridge_note"],
            Group::Stet => &["stet_"],
        }
    }

    /// What the group's document is called in a finding.
    pub fn document(self) -> &'static str {
        match self {
            Group::Doc => "DOC",
            Group::Passages => "Passages",
            Group::Stet => "STET",
        }
    }
}

/// The labels of one document in one language, resolved: see the module doc.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelSet {
    /// The group the set is for.
    #[serde(default = "default_group")]
    pub group: String,
    /// The language the document asked for, lower case (`es-419`).
    pub requested: String,
    /// The language whose words these are (`es`, or `en` after a fallback to English).
    pub language: String,
    /// Which step of the chain answered.
    pub step: Step,
    /// The catalog version of the words ([`crate::Labels::version`]): 8 hex digits.
    pub version: String,
    /// The ICU source of each label of the group in [`LabelSet::language`]. Empty when the language is English: English is read from the English catalog.
    pub messages: BTreeMap<String, String>,
    /// Is any of the words machine-drafted text that no one has approved? Only possible when the approval switch is `draft` ([`crate::Approval`]); the
    /// version already differs from approved text's, and the findings file says so ([`LabelSet::findings`]).
    #[serde(default)]
    pub draft: bool,
}

fn default_group() -> String {
    String::new()
}

impl LabelSet {
    /// The set of a document whose labels are English (what a document without a label language has).
    pub fn english(group: Group) -> LabelSet {
        Labeler::shipped().resolve(group, "en")
    }

    /// Are the words English?
    pub fn is_english(&self) -> bool {
        self.language == "en"
    }

    /// Did the labels come from a step other than the language asked for? An English variant (`en-gb`) answered by English is not a fallback worth saying.
    pub fn fell_back(&self) -> bool {
        let primary = self.requested.split('-').next().unwrap_or("");
        self.step != Step::Exact && !self.requested.is_empty() && !(self.language == "en" && primary == "en")
    }

    /// The label `id` with its placeholders filled, in the set's language; English text (from the English catalog) for an English set or an id the set does
    /// not carry; the id itself for an id that does not exist at all ([`crate::fmt`]).
    pub fn fmt(&self, id: &str, args: &[(&str, Arg<'_>)]) -> String {
        match self.messages.get(id) {
            Some(source) => Message::new(source.as_str()).format(&self.language, args).unwrap_or_else(|_| crate::fmt(id, args)),
            None => crate::fmt(id, args),
        }
    }

    /// A label that takes no placeholder.
    pub fn text(&self, id: &str) -> String {
        self.fmt(id, &[])
    }

    /// The display name of a resource type in the set's language (`doc_resource_name_<code>`); `None` for a code the catalog has no name for (as
    /// [`crate::resource_type_name`]).
    pub fn resource_type_name(&self, code: &str) -> Option<String> {
        crate::resource_type_name(code)?;
        Some(self.text(&format!("doc_resource_name_{}", code.replace('-', "_"))))
    }

    /// Mark the set as using draft text beyond its own messages (a notice or a note read outside the group), and fold that text into the version so the cache
    /// key follows it. For an English set (no draft is possible) nothing changes.
    pub fn note_draft_text(&mut self, texts: &[&str]) {
        if texts.is_empty() || self.is_english() {
            return;
        }
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(self.version.as_bytes());
        for t in texts {
            hasher.update([0]);
            hasher.update(b"draft");
            hasher.update(t.as_bytes());
        }
        self.version = hasher.finalize().iter().take(4).map(|b| format!("{b:02x}")).collect();
        self.draft = true;
    }

    /// The info finding for a document whose labels are machine-drafted text (`None` when they are not): code `labels_used_draft`. Like `labels_fell_back`, its
    /// code is free text in the findings file; no contract file changes.
    pub fn draft_finding(&self, group: Group) -> Option<serde_json::Value> {
        if !self.draft {
            return None;
        }
        let message = doc_l10n::fmt("finding_labels_used_draft", &[("document", group.document().into()), ("requested", self.requested.as_str().into()), ("language", self.language.as_str().into())]);
        Some(serde_json::json!({"code": "labels_used_draft", "severity": "info", "lang": self.requested, "label_language": self.language, "message": message}))
    }

    /// Every finding the labels of a document have: the fallback one, then the draft one.
    pub fn findings(&self, group: Group) -> Vec<serde_json::Value> {
        self.finding(group).into_iter().chain(self.draft_finding(group)).collect()
    }

    /// The info finding for a document whose labels fell back (`None` when they did not): code `labels_fell_back`, naming the language asked for, the one
    /// answered and the step. The finding's code is not one of the contract's `FindingCode`s (the findings file's `code` is free text, as for `compat_flags`
    /// and `usfm_repaired`), so no contract file changes.
    pub fn finding(&self, group: Group) -> Option<serde_json::Value> {
        if !self.fell_back() {
            return None;
        }
        let step = match self.step {
            Step::Exact => "exact",
            Step::Parent => "parent",
            Step::Gateway => "gateway",
            Step::English => "english",
        };
        let message = doc_l10n::fmt(
            "finding_labels_fell_back",
            &[("document", group.document().into()), ("requested", self.requested.as_str().into()), ("language", self.language.as_str().into()), ("step", step.into())],
        );
        Some(serde_json::json!({"code": "labels_fell_back", "severity": "info", "lang": self.requested, "label_language": self.language, "step": step, "message": message}))
    }
}

/// The cache-key suffix of the label sets a document uses: `_l<version>` for each distinct non-English set, in the order given, and nothing when every
/// set is English, so a document whose labels are English has the key it always had.
pub fn key_suffix<'a>(sets: impl IntoIterator<Item = &'a LabelSet>) -> String {
    let mut seen: Vec<&str> = Vec::new();
    let mut out = String::new();
    for s in sets {
        if !s.is_english() && !seen.contains(&s.version.as_str()) {
            seen.push(s.version.as_str());
            out.push_str("_l");
            out.push_str(&s.version);
        }
    }
    out
}

/// What resolves label languages: the shipped catalogs, or (for a test) a store of its own.
#[derive(Clone, Default)]
pub struct Labeler {
    own: Option<Arc<Store>>,
}

impl std::fmt::Debug for Labeler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", if self.own.is_some() { "Labeler(own store)" } else { "Labeler(shipped)" })
    }
}

impl Labeler {
    /// The catalogs the build carries ([`crate::store`]): what every process uses.
    pub fn shipped() -> Labeler {
        Labeler { own: None }
    }

    /// A labeler over a store of its own: for tests, which build a store with a fixture language (never in the shipped catalog).
    pub fn with_store(store: Store) -> Labeler {
        Labeler { own: Some(Arc::new(store)) }
    }

    /// The store it reads.
    pub fn store(&self) -> &Store {
        match &self.own {
            Some(s) => s,
            None => crate::store(),
        }
    }

    /// The label set of `lang` for the documents of `group`. An empty or English language gives the English set.
    pub fn resolve(&self, group: Group, lang: &str) -> LabelSet {
        let store = self.store();
        let labels = store.labels(lang, group.prefixes());
        let language = labels.language().to_string();
        let messages: BTreeMap<String, String> = if language == "en" {
            BTreeMap::new()
        } else {
            store.group(group.prefixes()).into_iter().filter_map(|id| labels.source(id).map(|s| (id.to_string(), s.to_string()))).collect()
        };
        let draft = language != "en" && labels.uses_draft();
        let mut set = LabelSet { group: group.document().to_string(), requested: labels.requested().to_string(), language, step: labels.step(), version: labels.version(), messages, draft };
        // The notice for a language with no verse text (`common_stet_no_verse_text`) and the line of a passage with no text (`common_no_passage_text`) are read outside every group
        // (a language must not lose its approved labels for them), by DOC, Passages and STET alike. When the approval switch is `draft` and one comes from a draft, the set is marked
        // and its version follows the text, so the cache key does too.
        let drafts: Vec<&str> = ["common_stet_no_verse_text", "common_no_passage_text"]
            .into_iter()
            .filter_map(|id| match store.readable_kind(&set.language, id) {
                Some((entry, true)) => Some(entry.message.source()),
                _ => None,
            })
            .collect();
        set.note_draft_text(&drafts);
        set
    }

    /// The label set of each of `langs`, keyed by the tag as given (a repeated language once).
    pub fn resolve_all<'a>(&self, group: Group, langs: impl IntoIterator<Item = &'a str>) -> BTreeMap<String, LabelSet> {
        let mut out = BTreeMap::new();
        for l in langs {
            out.entry(l.to_string()).or_insert_with(|| self.resolve(group, l));
        }
        out
    }
}
