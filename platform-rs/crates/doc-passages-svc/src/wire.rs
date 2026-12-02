//! The wire shapes of the Passages routes, for the OpenAPI document (the routes themselves serialise the `doc-passages` types, which carry the same fields in the
//! same order). Mirrors DOC's pydantic models `BibleReference` (`passages/reviewers_guide/model.py`) and `PassagesDocumentRequest`
//! (`passages/domain/model.py`). A pydantic `Optional[X]` with no default is required and may be `null`: the schema says so (`required`, `nullable`).

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// A passage: a book, a chapter and verses, optionally ending in another chapter.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct BibleReferenceBody {
    #[schema(required = true, nullable = true)]
    pub lang_code: Option<String>,
    pub book_code: String,
    pub book_name: String,
    pub start_chapter: i64,
    pub start_chapter_verse_ref: String,
    #[schema(required = true, nullable = true)]
    pub end_chapter: Option<i64>,
    #[schema(required = true, nullable = true)]
    pub end_chapter_verse_ref: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct BibleReferenceWithAvailabilityBody {
    pub reference: BibleReferenceBody,
    pub is_available: bool,
}

/// The body of `POST /passages/document_docx`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct PassagesDocumentRequestBody {
    pub lang0_code: String,
    pub lang0_name: String,
    #[schema(required = true, nullable = true)]
    pub lang1_code: Option<String>,
    #[schema(required = true, nullable = true)]
    pub lang1_name: Option<String>,
    pub bible_references: Vec<BibleReferenceWithAvailabilityBody>,
    /// Where to mail the document; `null` for no email.
    #[schema(required = true, nullable = true)]
    pub email_address: Option<String>,
}
