//! Typed errors. `Input` is the caller's (bad job JSON); `Render` is the writer's (the package could not be assembled).

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Input,
    Render,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocxError {
    pub kind: ErrorKind,
    pub message: String,
}

impl DocxError {
    pub fn input(message: impl fmt::Display) -> DocxError {
        DocxError { kind: ErrorKind::Input, message: message.to_string() }
    }
    pub fn render(message: impl fmt::Display) -> DocxError {
        DocxError { kind: ErrorKind::Render, message: message.to_string() }
    }
    pub fn kind_name(&self) -> &'static str {
        match self.kind {
            ErrorKind::Input => "input",
            ErrorKind::Render => "render",
        }
    }
}

impl fmt::Display for DocxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind_name(), self.message)
    }
}

impl std::error::Error for DocxError {}
