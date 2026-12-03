//! The jobs of the core experiment's 11 documents, built by the Rust core from Python's own parsed entries, book lists, resource types and verse maps.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "../../../doc-stet/tests/support/mod.rs"]
pub mod support;

use std::collections::HashMap;

use doc_stet::{build_entries, build_job, plan, BuildInput, BuildOutput, Compat, NowParts, StetDocJob, StetRequest, WordEntryDto};
use doc_verse::BookVerses;
use serde_json::Value;
use support::{fixture, loaded, pairs, typed_books};

pub fn now(clock: &str) -> NowParts {
    let (d, t) = clock.split_once('T').unwrap();
    let dp: Vec<u32> = d.split('-').map(|x| x.parse().unwrap()).collect();
    let tp: Vec<u32> = t.split(':').map(|x| x.parse().unwrap()).collect();
    NowParts { year: dp[0] as i32, month: dp[1], day: dp[2], hour: tp[0], minute: tp[1], second: tp[2] }
}

pub struct Oracle {
    pub oracle: Value,
    pub books: HashMap<(String, String, String), BookVerses>,
}

impl Oracle {
    pub fn load() -> Oracle {
        Oracle { oracle: fixture("stet_oracle.json.gz"), books: typed_books() }
    }

    pub fn names(&self) -> Vec<String> {
        self.oracle["docs"].as_object().unwrap().keys().cloned().collect()
    }

    pub fn doc(&self, name: &str) -> &Value {
        &self.oracle["docs"][name]
    }

    /// The core's output for one oracle document under a flag set.
    pub fn build(&self, name: &str, compat: &Compat) -> (StetRequest, BuildOutput) {
        let doc = self.doc(name);
        let req: StetRequest = serde_json::from_value(doc["request"].clone()).unwrap();
        let dtos_value = match doc["dtos_in_f1"].as_str() {
            Some(l) => &self.oracle["f1"][l]["dtos"],
            None => &doc["dtos"],
        };
        let dtos: Vec<WordEntryDto> = serde_json::from_value(dtos_value.clone()).unwrap();
        let types = |l: &str| -> Vec<String> { doc["resource_types"][l]["types"].as_array().unwrap().iter().map(|t| t[0].as_str().unwrap().to_string()).collect() };
        let p = plan(&req.lang0_code, &req.lang1_code, &types(&req.lang0_code), &types(&req.lang1_code), &pairs(&doc["lang0_book_codes_and_names"]));
        let built = build_entries(
            &BuildInput { lang0: &req.lang0_code, lang1: &req.lang1_code, lang0_type: &p.lang0_type, lang1_type: &p.lang1_type, dtos: &dtos, source_books: &loaded(doc, "lang0", &self.books), target_books: &loaded(doc, "lang1", &self.books) },
            compat,
        )
        .unwrap();
        (req, built)
    }

    /// The job of one oracle document, with the clock the oracle recorded.
    pub fn job(&self, name: &str, compat: &Compat) -> StetDocJob {
        let (req, built) = self.build(name, compat);
        build_job(&req, built, &now(self.doc(name)["clock"].as_str().unwrap()), compat).unwrap()
    }
}
