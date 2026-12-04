//! The words of the generated documents, as a catalog.
//!
//! * Format: ICU MessageFormat in flat JSON, snake_case ids with the area first (`doc_chapter_label`, `stet_header`, `common_*` for words several areas
//!   share), whole sentences with placeholders: Sefer's convention, so a file here is a file Sefer's tools and the Svelte side read unchanged.
//! * [`english`] is the source, compiled in from `catalog/en.json`. The code asks for text by id: [`text`] for a message without placeholders, [`fmt`] for
//!   one with. Both answer with the id itself if the id does not exist (a bug the tests in `tests/catalog.rs` make impossible to ship: they read every call
//!   in the workspace and every id in the catalog).
//! * [`Store`] holds the other languages and answers the questions of the localization plan (fallback chain, approval, whole label sets, version hash).
//!   Nothing but English is read yet: the documents call [`text`] and [`fmt`], which are English. `docs/L10N.md` describes the whole design.

mod catalog;
mod error;
mod message;
mod store;

use std::sync::OnceLock;

pub use catalog::{source_hash, Catalog, Entry, State};
pub use error::L10nError;
pub use message::{Arg, Message};
pub use store::{parent, Labels, Step, Store};

/// The English source catalog (`catalog/en.json`).
pub const EN_JSON: &str = include_str!("../catalog/en.json");
/// The language-to-gateway-language table (`catalog/gateways.json`).
pub const GATEWAYS_JSON: &str = include_str!("../catalog/gateways.json");

static STORE: OnceLock<Store> = OnceLock::new();

/// The catalogs the build carries: English, and the gateway table. (The translations are not compiled in: nothing reads them yet.)
pub fn store() -> &'static Store {
    STORE.get_or_init(|| {
        let en = Catalog::english(EN_JSON).unwrap_or_else(|_| Catalog::empty());
        let mut store = Store::new(en);
        let _ = store.set_gateways(GATEWAYS_JSON);
        store
    })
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
