//! The native end-to-end suite (item 4 of the captain's second round).
//!
//! DOC's own backend tests (`tests/e2e/doc`, pytest) are data in `e2e-native/catalogue.json`, written by the pytest plugin
//! `e2e/record_catalogue.py`: per test its requests, the check it makes, and whether pytest skips it. This crate runs that data in parallel against
//! a stack's API and file server, and reports in junit the way pytest does, so the CI job `e2e-native` can compare the pass/skip table with DOC's own.
//! The few tests whose body is more than "request, wait, check" have hand-written counterparts in `custom`. `all66` is the one slow test
//! of the captain's item 1.
pub mod all66;
pub mod api;
pub mod catalogue;
pub mod checks;
pub mod custom;
pub mod report;
pub mod runner;
