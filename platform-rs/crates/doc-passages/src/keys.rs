//! The cache key (`passages/domain/document_generator.py: document_request_key`). In `as_built` the key is DOC's, byte for byte (the golden
//! `en_mat_1passages_b3cd5734a8fa` still passes); a flag set that differs from the as-built preset appends a short hash of the differences, because the file
//! name is the key and two modes must not serve each other's file.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::compat::Compat;
use crate::model::PassagesRequest;

const KEY_SCHEMA_VERSION: u64 = 1;
const HASH_HEX_LENGTH: usize = 12;
const MODE_HASH_HEX_LENGTH: usize = 8;
const MAX_LANGS_SLUG_LEN: usize = 20;
const MAX_BOOKS_SLUG_LEN: usize = 30;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// DOC's key for a request: `<langs>_<books>_<N>passages_<12 hex>`.
pub fn python_key(req: &PassagesRequest) -> String {
    let langs = [Some(req.lang0_code.as_str()), req.lang1_code.as_deref()].into_iter().flatten();
    let slug = format!(
        "{}_{}_{}passages",
        doc_request::slug_group(langs, "langs", MAX_LANGS_SLUG_LEN),
        doc_request::slug_group(req.bible_references.iter().map(|r| r.reference.book_code.as_str()), "books", MAX_BOOKS_SLUG_LEN),
        req.bible_references.len()
    );
    let passages: Vec<Value> = req.bible_references.iter().map(|r| serde_json::to_value(r).unwrap_or(Value::Null)).collect();
    let payload = json!({"lang0_code": req.lang0_code, "lang0_name": req.lang0_name, "lang1_code": req.lang1_code, "lang1_name": req.lang1_name, "passages": passages});
    let outer = json!({"version": KEY_SCHEMA_VERSION, "request": payload});
    let digest = Sha256::digest(doc_request::canonical_json(&outer).as_bytes());
    format!("{slug}_{}", &hex(&digest)[..HASH_HEX_LENGTH])
}

/// The key of the document: DOC's, plus `_c<8 hex>` of the flags that differ from `as_built()` when there are any.
pub fn passages_key(req: &PassagesRequest, compat: &Compat) -> String {
    passages_key_with(&doc_l10n::Labeler::shipped(), req, compat)
}

/// [`passages_key`] with the labeler that resolves the label languages: the flag suffix, then `_l<8 hex>` for each distinct non-English label set the document
/// uses (the catalog version of its words after the fallback; see [`crate::labels`]) and, with `note_language_in_context`, `_n<8 hex>` of the notes that are not English (their
/// language, words and draft mark, column by column). Nothing is added when every label and note is English, so the key of such a document is the one it always had (with the flag
/// set the flag hash itself is new, once).
pub fn passages_key_with(labeler: &doc_l10n::Labeler, req: &PassagesRequest, compat: &Compat) -> String {
    let mut key = python_key(req);
    let diff = compat.differences_from_as_built();
    if !diff.is_empty() {
        let digest = Sha256::digest(diff.join(",").as_bytes());
        key.push_str(&format!("_c{}", &hex(&digest)[..MODE_HASH_HEX_LENGTH]));
    }
    key.push_str(&crate::labels::DocLabels::resolve_with(labeler, req, compat).key_suffix());
    key
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BibleReference, BibleReferenceWithAvailability};

    fn mat_request() -> PassagesRequest {
        PassagesRequest {
            lang0_code: "en".into(),
            lang0_name: "English".into(),
            lang1_code: None,
            lang1_name: None,
            bible_references: vec![BibleReferenceWithAvailability {
                reference: BibleReference { lang_code: Some("en".into()), book_code: "mat".into(), book_name: "Matthew".into(), start_chapter: 5, start_chapter_verse_ref: "3".into(), end_chapter: None, end_chapter_verse_ref: None },
                is_available: true,
            }],
        }
    }

    #[test]
    fn as_built_key_is_pythons_and_a_flag_set_appends_a_hash() {
        let r = mat_request();
        assert_eq!(passages_key(&r, &Compat::as_built()), python_key(&r));
        assert!(python_key(&r).starts_with("en_mat_1passages_"));
        let fixed = passages_key(&r, &Compat::fixed());
        assert!(fixed.starts_with(&python_key(&r)) && fixed.len() == python_key(&r).len() + 2 + MODE_HASH_HEX_LENGTH, "{fixed}");
        assert_ne!(fixed, passages_key(&r, &Compat::as_built().with_overrides("middle_chapters").unwrap_or_default()));
        assert_ne!(passages_key(&r, &Compat::fixed()), passages_key(&r, &Compat::as_built().with_overrides("-bridge_text_under_each_member").unwrap_or_default()));
    }
}
