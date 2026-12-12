//! doc-stet: STET (the Spiritual Terms Evaluation Tool) as pure functions over data (no I/O, no clock, no `unsafe`).
//!
//! ```text
//! stet_<lang>.docx --doc-wordread--> SourceTable --source--> WordEntryDto[]  (+ findings: what Python drops silently)
//! WordEntryDto[] + resource types  --build::plan-->          which books to load (the shell loads them)
//! WordEntryDto[] + books (doc-verse) --build::build_entries--> WordEntry[]    (definition markdown, verse text, badges)
//! WordEntry[] + request + clock    --job::build_job-->       StetDocJob       (the data a writer consumes: strings of the source language)
//! request + flags                  --keys-->                 the cache key (DOC's in as_built)
//! ```
//!
//! [`Compat`] is the compatibility switch (`DOC_STET_MODE`, `DOC_STET_COMPAT`): `as_built()` reproduces DOC's Python exactly (the captain's call: STET as DOC has always
//! made it), `fixed()` repairs what the earlier reports registered, and single flags can be switched on top; the default set is [`Compat::product`]: the six text flags, the bridge text, [`Compat::bullet_styles`] and the four reading flags (S2 the occurrence badge, S5 the note marker, S7 the empty and header rows, S21 the heading words) on (the captain's calls, rounds 8, 9 and 101, and 2026-12-10); `as_built` is reachable only by naming it, for the comparison with Python. Where Python is silent (it logs, or drops without a word) the core reports a [`Finding`] in both modes.

pub mod build;
pub mod compat;
pub mod job;
pub mod keys;
pub mod markdown;
pub mod model;
pub mod pytext;
pub mod refs;
pub mod source;
pub mod strings;
#[allow(clippy::unreadable_literal)]
mod strings_gen;

pub use build::{build_entries, plan, resolve_resource_type, AcquisitionPlan, BuildError, BuildInput, BuildOutput, LoadedBook};
pub use compat::{Compat, CompatError, FLAG_NAMES};
pub use job::{build_job, build_job_named, build_job_with, empty_verse_columns, source_has_text, target_has_text, JobEntry, NowParts, RtlColumn, RtlLayout, StetDocJob, TargetNotes};
pub use keys::{python_key, stet_key, stet_key_with};
pub use model::{Finding, PassageEntry, PassageRefDto, Severity, StetRequest, VerseCell, WordEntry, WordEntryDto};
pub use refs::{RefContext, MAX_RANGE_EXPANSION};
pub use source::{read_source, reader_findings, ReadResult};
pub use strings::{bridge_legacy, document_notes, label_language, labels_for, languages as string_languages, strings_for, StetLabels, Strings, StringsError};
