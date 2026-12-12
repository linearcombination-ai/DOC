//! The words of the generated documents, as a catalog.
//!
//! * Format: ICU MessageFormat in flat JSON, snake_case ids with the area first (`doc_chapter_label`, `stet_header`, `common_*` for words several areas
//!   share), whole sentences with placeholders: Sefer's convention, so a file here is a file Sefer's tools and the Svelte side read unchanged.
//! * [`english`] is the source, compiled in from `catalog/en.json`. The code asks for text by id: [`text`] for a message without placeholders, [`fmt`] for
//!   one with. Both answer with the id itself if the id does not exist (a bug the tests in `tests/catalog.rs` make impossible to ship: they read every call
//!   in the workspace and every id in the catalog).
//! * [`Store`] holds the other languages and answers the questions of the localization plan (fallback chain, approval, whole label sets, version hash).
//! * [`Labeler`] is what a document asks for the labels of a language ([`LabelSet`]): the chain, the approval gate, the whole-set rule, the catalog version for
//!   the cache key ([`key_suffix`]) and a finding when the labels fell back. A label in English is still [`text`] and [`fmt`]. `docs/L10N.md` describes the design.

// the finding built in `labeler.rs` is spelled `doc_l10n::fmt(...)`, as everywhere, so the catalog test's scan of the workspace reads it
extern crate self as doc_l10n;

mod catalog;
mod error;
mod generated;
mod labeler;
mod message;
mod note;
mod resolver;
mod source_note;
mod store;
mod web;

use std::sync::OnceLock;

pub use catalog::{source_hash, Catalog, Entry, State};
pub use error::L10nError;
pub use generated::{iso_timestamp, Moment};
pub use labeler::{key_suffix, Group, LabelSet, Labeler};
pub use note::{ColumnNotes, DocumentNotes, NoteExtra, NoteStep, NoteWords, COLUMN_NOTE_IDS};
pub use source_note::{SourceNoteWords, SOURCE_NOTE_IDS};
pub use message::{Arg, Message, HAND_WRITTEN_PLURALS, PLURAL_ALIASES};
pub use resolver::{resolve_gateway, Exception, GatewaySet, Resolved};
pub use languages::{web_drafts, WEB_AREAS, WEB_EN};
pub use web::{web_store, Served, WebLanguage, WebStore};
pub use store::{no_relative_gateway, NEVER_DRAFTED, parent, CurationInfo, GatewayRule, Labels, RelationsInfo, Step, Store};

/// The English source catalog (`catalog/en.json`).
pub const EN_JSON: &str = include_str!("../catalog/en.json");
/// The language-to-gateway-language table (`catalog/gateways.json`).
pub const GATEWAYS_JSON: &str = include_str!("../catalog/gateways.json");
/// The dated snapshot of DOC's language API relations, language to its gateway languages (`catalog/gateway_relations.json`, written by
/// `ci/refresh_gateway_relations.py`). Read by the store; the chain tries it through rule C (the default) or a rule the caller passes.
pub const GATEWAY_RELATIONS_JSON: &str = include_str!("../catalog/gateway_relations.json");
/// The curation list for languages with several gateways (`catalog/gateway_curation.json`): rule C's order. An UNREVIEWED DRAFT until a reviewer signs it.
pub const GATEWAY_CURATION_JSON: &str = include_str!("../catalog/gateway_curation.json");

/// The API's own gateway flag, a dated snapshot (`catalog/gateway_flags.json`, written by `ci/refresh_gateway_flags.py`): the SET of the gateway-language resolver.
pub const GATEWAY_FLAGS_JSON: &str = include_str!("../catalog/gateway_flags.json");
/// The alias table of the resolver (`catalog/gateway_aliases.json`): a relation to `pt` is read as `pt-br`, and so on. Captain-approved.
pub const GATEWAY_ALIASES_JSON: &str = include_str!("../catalog/gateway_aliases.json");
/// The reviewer's exceptions to the resolver (`catalog/gateway_exceptions.json`): heart code to a gateway or `none`. An UNREVIEWED DRAFT with no owner yet.
pub const GATEWAY_EXCEPTIONS_JSON: &str = include_str!("../catalog/gateway_exceptions.json");

/// The approved translations the build carries: the 12 STET languages' header, footer and column titles (captain, 2026-12-04; source: DLR's Word files),
/// each with its states file. The bridge-note wording of those languages is still a draft, in the folder named draft, which nothing includes.
const TRANSLATIONS: [(&str, &str, &str); 12] = [
    ("bg", include_str!("../catalog/bg.json"), include_str!("../catalog/bg.states.json")),
    ("ceb", include_str!("../catalog/ceb.json"), include_str!("../catalog/ceb.states.json")),
    ("es-419", include_str!("../catalog/es-419.json"), include_str!("../catalog/es-419.states.json")),
    ("fr", include_str!("../catalog/fr.json"), include_str!("../catalog/fr.states.json")),
    ("gu", include_str!("../catalog/gu.json"), include_str!("../catalog/gu.states.json")),
    ("id", include_str!("../catalog/id.json"), include_str!("../catalog/id.states.json")),
    ("pt-br", include_str!("../catalog/pt-br.json"), include_str!("../catalog/pt-br.states.json")),
    ("ru", include_str!("../catalog/ru.json"), include_str!("../catalog/ru.states.json")),
    ("sw", include_str!("../catalog/sw.json"), include_str!("../catalog/sw.states.json")),
    ("tl", include_str!("../catalog/tl.json"), include_str!("../catalog/tl.states.json")),
    ("tpi", include_str!("../catalog/tpi.json"), include_str!("../catalog/tpi.states.json")),
    ("vi", include_str!("../catalog/vi.json"), include_str!("../catalog/vi.states.json")),
];

// `DRAFTS` (the label drafts: `catalog/draft/<lang>.json` with `<lang>.states.json`) and the web areas and drafts are listed by `build.rs` from the catalog directories:
// adding a language is adding its files (`docs/L10N.md`). The drafts are in the build but **never read** unless the approval switch is `draft` ([`Approval`], the
// environment variable [`APPROVAL_ENV`]). A draft file with no states file (the twelve STET languages' bridge notes) is not included.
mod languages;
use languages::DRAFTS;

/// The environment variable of the approval switch: `required` (the default) or `draft`.
pub const APPROVAL_ENV: &str = "DOC_L10N_APPROVAL";

/// Whose text a document's labels may be written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Approval {
    /// Approved translations only (the default: what the platform has always done).
    Required,
    /// Machine-drafted translations are read as if approved, for a test round. Documents made this way carry the `_l<8 hex>` cache-key suffix of their
    /// words and an info finding (`labels_used_draft`) saying so.
    Draft,
}

impl Approval {
    /// `draft` (any case, spaces ignored) is [`Approval::Draft`]; anything else, an unset variable included, is [`Approval::Required`]: a misspelling never lets
    /// unapproved text through.
    pub fn parse(value: Option<&str>) -> Approval {
        match value.map(|v| v.trim().to_ascii_lowercase()) {
            Some(v) if v == "draft" => Approval::Draft,
            _ => Approval::Required,
        }
    }

    pub fn from_env() -> Approval {
        Approval::parse(std::env::var(APPROVAL_ENV).ok().as_deref())
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Approval::Required => "required",
            Approval::Draft => "draft",
        }
    }
}

static STORE: OnceLock<Store> = OnceLock::new();

/// The catalogs the build carries: English, the gateway table (`catalog/gateways.json`: DOC's own `GATEWAY_LANGUAGES` plus two API-only gateways, written by `ci/gen_gateways.py`), the relation snapshot
/// (`catalog/gateway_relations.json`, read but not used by the default chain) and the approved STET translations.
///
/// The approval switch is read once, from [`APPROVAL_ENV`] (`required` by default; see [`Approval`]).
pub fn store() -> &'static Store {
    STORE.get_or_init(|| shipped_store(Approval::from_env()))
}

/// The approval the process runs with ([`store`] fixed it at its first use).
pub fn approval() -> Approval {
    if store().accepts_drafts() {
        Approval::Draft
    } else {
        Approval::Required
    }
}

/// A fresh store over the shipped catalogs with the given approval (what [`store`] is, for the switch's value): for tests of both settings in one process.
pub fn shipped_store(approval: Approval) -> Store {
    {
        let en = Catalog::english(EN_JSON).unwrap_or_else(|_| Catalog::empty());
        let mut store = Store::new(en);
        let _ = store.set_gateways(GATEWAYS_JSON);
        let _ = store.set_relations(GATEWAY_RELATIONS_JSON);
        let _ = store.set_curation(GATEWAY_CURATION_JSON);
        let _ = store.set_gateway_set(GATEWAY_FLAGS_JSON, GATEWAY_ALIASES_JSON, GATEWAY_EXCEPTIONS_JSON);
        for (lang, messages, states) in TRANSLATIONS {
            if let Ok(c) = Catalog::translation(lang, messages, Some(states)) {
                store.add(c);
            }
        }
        for (lang, messages, states) in DRAFTS {
            if let Ok(c) = Catalog::translation(lang, messages, Some(states)) {
                store.add_draft(c);
            }
        }
        store.set_accept_drafts(approval == Approval::Draft);
        store
    }
}

/// The English text of a message that takes no placeholder; the id itself when there is no such message.
pub fn text(id: &'static str) -> &'static str {
    store().english().get(id).and_then(|e| e.message.plain()).unwrap_or(id)
}

/// The English text of a message with its placeholders filled; the id itself when there is no such message or it cannot be formatted.
pub fn fmt(id: &str, args: &[(&str, Arg<'_>)]) -> String {
    match store().english().get(id) {
        Some(e) => e.message.format("en", args).unwrap_or_else(|_| id.to_string()),
        None => id.to_string(),
    }
}

/// How a document names a language in the notice for a language with no verse text: `Gujarati (gu)` when a name is known and is not the code itself, else the code.
pub fn language_shown(name: Option<&str>, code: &str) -> String {
    match name {
        Some(n) if !n.is_empty() && n != code => format!("{n} ({code})"),
        _ => code.to_string(),
    }
}

/// The notice a document carries for a language with no verse text at all (`common_stet_no_verse_text`, the one message of the STET, DOC and Passages documents):
/// the approved message of `label_language` when the catalog has one (none is yet), else English. `shown` is [`language_shown`].
pub fn no_verse_text_notice(label_language: &str, shown: &str) -> String {
    store()
        .readable(label_language, "common_stet_no_verse_text")
        .and_then(|e| Message::new(e.message.source()).format(label_language, &[("language", shown.into())]).ok())
        .unwrap_or_else(|| fmt("common_stet_no_verse_text", &[("language", shown.into())]))
}

/// The line under the reference of one passage that has no text (`common_no_passage_text`): the approved message of `label_language` when the catalog has one
/// (none is yet; a draft is read only under the approval switch), else English. Read outside every label group, like [`no_verse_text_notice`] (a language must
/// not lose its approved labels for it).
pub fn no_passage_text_note(label_language: &str) -> String {
    store()
        .readable(label_language, "common_no_passage_text")
        .and_then(|e| Message::new(e.message.source()).format(label_language, &[]).ok())
        .unwrap_or_else(|| text("common_no_passage_text").to_string())
}

/// The quiet note after the number of a verse the other language prints and this Bible does not have (`common_verse_missing_note`, "not in this Bible"; captain D4): the approved
/// message of `label_language` when the catalog has one (none is yet; a draft is read only under the approval switch), else English. Read outside every label group, like
/// [`no_passage_text_note`] (a language must not lose its approved labels for it).
pub fn verse_missing_note(label_language: &str) -> String {
    store()
        .readable(label_language, "common_verse_missing_note")
        .and_then(|e| Message::new(e.message.source()).format(label_language, &[]).ok())
        .unwrap_or_else(|| text("common_verse_missing_note").to_string())
}

/// The sentence of the page that stands in for the Translation Words of a language the document does not print (`common_tw_link_out`), in the language of `label_language`:
/// its approved message when the catalog has one (none yet), else, only under the approval switch `draft`, its machine draft; `None` when neither is readable (the caller then
/// reads the English message with [`fmt`]). `shown` is [`language_shown`], `url` the address of the language's Translation Words. Read outside every label group, like
/// [`no_verse_text_notice`] (a language must not lose its approved labels for it).
pub fn tw_link_out_text(label_language: &str, shown: &str, url: &str) -> Option<String> {
    store().readable(label_language, "common_tw_link_out").and_then(|e| Message::new(e.message.source()).format(label_language, &[("language", shown.into()), ("url", url.into())]).ok())
}

/// The type codes of the resources whose names the catalog holds (`doc_resource_name_<code>`, a hyphen in the code is an underscore in the id): the same 17 as
/// the lookup table `RESOURCE_TYPE_CODES_AND_NAMES`, which a test holds equal. `udb` is not one of them, and so has no name, as before.
pub const RESOURCE_TYPE_CODES: [&str; 17] = ["ayt", "bc", "blv", "bpb", "cuv", "f10", "nav", "reg", "rg", "tbi", "tn", "tn-condensed", "tq", "tw", "ugnt", "uhb", "ulb"];

/// The display name of a resource type, from its code; `None` for a code that has none.
pub fn resource_type_name(code: &str) -> Option<&'static str> {
    if !RESOURCE_TYPE_CODES.contains(&code) {
        return None;
    }
    store().english().get(&format!("doc_resource_name_{}", code.replace('-', "_"))).and_then(|e| e.message.plain())
}

/// The code of the resource type with this English display name: for the places that are given only the name (older inputs); the reverse of [`resource_type_name`].
pub fn resource_type_code(name: &str) -> Option<&'static str> {
    RESOURCE_TYPE_CODES.iter().copied().find(|c| resource_type_name(c) == Some(name))
}

/// The bridge note as a template with `{}` where the label goes ("Text of the bridge {}."), the form STET's writer takes: the catalog message
/// `common_bridge_note` with its placeholder given as `{}`.
pub fn bridge_note_template() -> &'static str {
    static T: OnceLock<String> = OnceLock::new();
    T.get_or_init(|| fmt("common_bridge_note", &[("label", Arg::Str("{}"))]))
}

/// `items` as a list in the pattern of `locale` ("a, b, and c" in English, "a, b y c" in Spanish, one item alone, two with "and"). Not what the documents
/// use today for their lists (they join with a fixed separator, byte for byte as before); it is what a message takes a list in once a language's own
/// list pattern is wanted.
pub fn list(locale: &str, items: &[&str]) -> String {
    use writeable::Writeable;
    let prefs = icu_locale_core::Locale::try_from_str(locale).map(|l| icu_list::ListFormatterPreferences::from(&l)).unwrap_or_default();
    match icu_list::ListFormatter::try_new_and(prefs, icu_list::options::ListFormatterOptions::default()) {
        Ok(f) => f.format(items.iter()).write_to_string().into_owned(),
        Err(_) => items.join(", "),
    }
}
