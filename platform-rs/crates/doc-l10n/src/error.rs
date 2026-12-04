/// What can go wrong reading a catalog or formatting a message. Nothing here panics: the callers that must produce a document use [`crate::text`] and
/// [`crate::fmt`], which answer with the message id when the catalog (a build-time fact the tests hold) is wrong.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum L10nError {
    #[error("catalog file is not a flat JSON object of strings: {0}")]
    Shape(String),
    #[error("message does not parse: {0}")]
    Parse(String),
    #[error("message cannot be formatted: {0}")]
    Format(String),
    #[error("no message `{0}`")]
    Unknown(String),
}
