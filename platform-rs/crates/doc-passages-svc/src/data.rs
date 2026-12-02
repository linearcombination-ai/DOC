//! The bundled data the fast routes read: the five Reviewer's Guide survey documents (`<dir>/en_rg/*.docx`) and the exhaustive verse list
//! (`<dir>/Spiritual_Terms_Evaluation_Exhaustive_Verse_List.txt`). Each is parsed once and again only when its file changes (its modification time), as DOC's
//! `survey_parse_cache` does: a request after the first one costs the book-name lookup and the JSON, nothing else.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use doc_passages::model::BibleReference;
use doc_passages::rg::rg_references;

/// DOC's `SURVEY_FILES`: survey key to file name within `en_rg`.
pub const SURVEY_FILES: [(&str, &str); 5] = [
    ("nt", "en_rg_nt_survey.docx"),
    ("ot_rg1", "en_ot_survey_rg1_gen_deu.docx"),
    ("ot_rg2", "en_ot_survey_rg2_jos_est.docx"),
    ("ot_rg3", "en_ot_survey_rg3_job_sng.docx"),
    ("ot_rg4", "en_ot_survey_rg4_isa_mal.docx"),
];

pub const VERSE_LIST_FILE: &str = "Spiritual_Terms_Evaluation_Exhaustive_Verse_List.txt";

#[derive(Debug, thiserror::Error)]
pub enum DataError {
    #[error("{0}: {1}")]
    Read(String, String),
    #[error("{0}: the document could not be read: {1}")]
    Docx(String, String),
    /// DOC's parser raised (the Python exception class).
    #[error("{0}: the parser raised {1}")]
    Parse(String, &'static str),
}

struct Cached<T> {
    modified: Option<SystemTime>,
    value: T,
}

pub struct Data {
    dir: PathBuf,
    surveys: Mutex<HashMap<&'static str, Cached<Arc<Vec<BibleReference>>>>>,
    verse_list: Mutex<Option<Cached<Arc<String>>>>,
}

impl Data {
    pub fn new(dir: PathBuf) -> Data {
        Data { dir, surveys: Mutex::new(HashMap::new()), verse_list: Mutex::new(None) }
    }

    pub fn dir(&self) -> &std::path::Path {
        &self.dir
    }

    fn modified(path: &std::path::Path) -> Option<SystemTime> {
        std::fs::metadata(path).ok().and_then(|m| m.modified().ok())
    }

    /// The references of a survey, English, as the guide lists them (before localisation). Blocking: call from `spawn_blocking`.
    pub fn survey(&self, key: &'static str) -> Result<Arc<Vec<BibleReference>>, DataError> {
        let file = SURVEY_FILES.iter().find(|(k, _)| *k == key).map(|(_, f)| *f).unwrap_or("");
        let path = self.dir.join("en_rg").join(file);
        let modified = Self::modified(&path);
        if let Ok(map) = self.surveys.lock() {
            if let Some(c) = map.get(key).filter(|c| c.modified == modified && modified.is_some()) {
                return Ok(c.value.clone());
            }
        }
        let bytes = std::fs::read(&path).map_err(|e| DataError::Read(path.display().to_string(), e.to_string()))?;
        let read = doc_wordread::read_rg(&bytes).map_err(|e| DataError::Docx(file.to_string(), e.to_string()))?;
        for f in &read.findings {
            tracing::warn!(file, finding = ?f, "the Reviewer's Guide has a structure the reader did not recognise");
        }
        let refs = rg_references(&read.value.paragraphs).map_err(|e| DataError::Parse(file.to_string(), e.0))?;
        let value = Arc::new(refs);
        if let Ok(mut map) = self.surveys.lock() {
            map.insert(key, Cached { modified, value: value.clone() });
        }
        Ok(value)
    }

    /// The text of the exhaustive verse list.
    pub fn verse_list_text(&self) -> Result<Arc<String>, DataError> {
        let path = self.dir.join(VERSE_LIST_FILE);
        let modified = Self::modified(&path);
        if let Ok(slot) = self.verse_list.lock() {
            if let Some(c) = slot.as_ref().filter(|c| c.modified == modified && modified.is_some()) {
                return Ok(c.value.clone());
            }
        }
        let text = std::fs::read_to_string(&path).map_err(|e| DataError::Read(path.display().to_string(), e.to_string()))?;
        let value = Arc::new(text);
        if let Ok(mut slot) = self.verse_list.lock() {
            *slot = Some(Cached { modified, value: value.clone() });
        }
        Ok(value)
    }
}
