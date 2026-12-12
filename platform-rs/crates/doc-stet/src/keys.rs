//! The cache key (`stet/domain/document_generator.py: stet_request_key`). In `as_built` the key is DOC's, byte for byte; a flag set that differs from the as-built
//! preset appends a short hash of the differences, because the file name is the key and two modes must not serve each other's file.

use serde_json::json;
use sha2::{Digest, Sha256};

use crate::compat::Compat;
use crate::model::StetRequest;

const KEY_SCHEMA_VERSION: u64 = 1;
const HASH_HEX_LENGTH: usize = 12;
const MODE_HASH_HEX_LENGTH: usize = 8;
const MAX_LANGS_SLUG_LEN: usize = 20;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// DOC's key for a request: `<langs>_stet_<12 hex>` over `{lang0_code, lang1_code, use_increased_line_spacing}` (the address is not hashed).
pub fn python_key(req: &StetRequest) -> String {
    let slug = format!("{}_stet", doc_request::slug_group([req.lang0_code.as_str(), req.lang1_code.as_str()].into_iter(), "langs", MAX_LANGS_SLUG_LEN));
    let payload = json!({"lang0_code": req.lang0_code, "lang1_code": req.lang1_code, "use_increased_line_spacing": req.use_increased_line_spacing});
    let outer = json!({"version": KEY_SCHEMA_VERSION, "request": payload});
    let digest = Sha256::digest(doc_request::canonical_json(&outer).as_bytes());
    format!("{slug}_{}", &hex(&digest)[..HASH_HEX_LENGTH])
}

/// The key of the document: DOC's, plus `_c<8 hex>` of the flags that differ from `as_built()` when there are any.
pub fn stet_key(req: &StetRequest, compat: &Compat) -> String {
    stet_key_with(&doc_l10n::Labeler::shipped(), req, compat)
}

/// [`stet_key`] with the labeler that resolves the label language: the flag suffix, then `_l<8 hex>`, the catalog version of the labels the document is written in
/// (after the fallback), when they are not English. Nothing is added for English labels, so such a document has the key it always had.
pub fn stet_key_with(labeler: &doc_l10n::Labeler, req: &StetRequest, compat: &Compat) -> String {
    let mut key = python_key(req);
    let diff = compat.differences_from_as_built();
    if !diff.is_empty() {
        let digest = Sha256::digest(diff.join(",").as_bytes());
        key.push_str(&format!("_c{}", &hex(&digest)[..MODE_HASH_HEX_LENGTH]));
    }
    key.push_str(&doc_l10n::key_suffix([&labeler.resolve(doc_l10n::Group::Stet, crate::strings::label_language(req))]));
    // with `note_language_in_context` the key also follows the language and words of each note of each column (`_n<8 hex>`, nothing when every note is English)
    if compat.note_language_in_context {
        key.push_str(&crate::strings::document_notes(labeler, req).key_suffix());
    }
    key
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(spacing: bool) -> StetRequest {
        StetRequest { lang0_code: "es-419".into(), lang1_code: "en".into(), use_increased_line_spacing: spacing }
    }

    /// DOC's key, a flag suffix, and the label suffix: an English source language's key is DOC's, the key of a language whose approved labels are not English adds `_l<8 hex>`.
    #[test]
    fn as_built_key_is_pythons_and_a_flag_set_appends_a_hash() {
        let english = StetRequest { lang0_code: "en".into(), lang1_code: "es-419".into(), use_increased_line_spacing: false };
        assert_eq!(stet_key(&english, &Compat::as_built()), python_key(&english), "English labels leave DOC's key as it is");
        let r = req(false);
        let k0 = stet_key(&r, &Compat::as_built());
        assert!(k0.starts_with(&python_key(&r)) && k0.len() == python_key(&r).len() + 2 + 8 && k0[python_key(&r).len()..].starts_with("_l"), "{k0}: es-419's approved labels are in the key");
        assert!(python_key(&r).starts_with("es-419-en_stet_") || python_key(&r).contains("_stet_"), "{}", python_key(&r));
        assert_ne!(python_key(&r), python_key(&req(true)), "the line spacing is in the hash");
        let c = Compat::as_built().with_overrides("bullet_styles").unwrap_or_default();
        let k = stet_key(&r, &c);
        assert!(k.starts_with(&python_key(&r)) && k.len() == python_key(&r).len() + 2 + MODE_HASH_HEX_LENGTH + 2 + 8, "{k}");
        assert_ne!(k, stet_key(&r, &Compat::fixed()));
    }
}
