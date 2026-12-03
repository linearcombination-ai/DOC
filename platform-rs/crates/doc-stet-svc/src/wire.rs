//! The wire shape of the STET document request, for the OpenAPI document. Mirrors DOC's pydantic model `StetDocumentRequest` (`stet/domain/model.py`): the two language
//! codes are required strings, `use_increased_line_spacing` defaults to `false`, `email_address` is required and may be `null` (a pydantic `Optional[EmailStr]` with no
//! default).

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// The body of `POST /stet/documents_docx`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct StetDocumentRequestBody {
    /// The source language (the language of the Word file with the words and their passages).
    pub lang0_code: String,
    /// The target language.
    pub lang1_code: String,
    #[serde(default)]
    #[schema(default = false)]
    pub use_increased_line_spacing: Option<bool>,
    /// Where to mail the document; `null` for no email.
    #[schema(required = true, nullable = true)]
    pub email_address: Option<String>,
}
