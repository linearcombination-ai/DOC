//! The source Word files of STET (`<STET_DIR>/stet_<ietf code>.docx`): which languages have one, and which of them have a fourth column. DOC's route opens every file on every
//! request; here a file is read once and again only when it changes (its modification time and size), as the Passages service does for its data.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::SystemTime;

use doc_wordread::read_stet;

#[derive(Debug, thiserror::Error)]
pub enum SourcesError {
    #[error("{0}: {1}")]
    Read(String, String),
    #[error("{0}: the document could not be read: {1}")]
    Docx(String, String),
}

/// One source file: the language code of its name and whether any row has a fourth cell with text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub ietf_code: String,
    pub has_fourth_column: bool,
}

pub struct Sources {
    dir: PathBuf,
    fourth: Mutex<HashMap<String, ((Option<SystemTime>, u64), bool)>>,
}

/// The language code of a file name: DOC's `name.split("stet_")[-1].removesuffix(".docx")` for a file that starts with `stet_` and ends with `.docx`.
pub fn ietf_code_of(file_name: &str) -> Option<String> {
    if !file_name.starts_with("stet_") || !file_name.ends_with(".docx") {
        return None;
    }
    let after = file_name.rfind("stet_").map_or(file_name, |i| &file_name[i + "stet_".len()..]);
    Some(after.strip_suffix(".docx").unwrap_or(after).to_string())
}

impl Sources {
    pub fn new(dir: PathBuf) -> Sources {
        Sources { dir, fourth: Mutex::new(HashMap::new()) }
    }

    /// The files of the directory in DOC's order of `scandir` (the directory's own; the caller's list order comes from the language list, so this order is not seen).
    /// `with_fourth_column` reads each file (cached by modification time) for the production filter.
    pub fn scan(&self, with_fourth_column: bool) -> Result<Vec<Source>, SourcesError> {
        let dir = self.dir.display().to_string();
        let rd = std::fs::read_dir(&self.dir).map_err(|e| SourcesError::Read(dir.clone(), e.to_string()))?;
        let mut out = Vec::new();
        for entry in rd {
            let entry = entry.map_err(|e| SourcesError::Read(dir.clone(), e.to_string()))?;
            let is_file = entry.file_type().map(|t| t.is_file() || (t.is_symlink() && entry.path().is_file())).unwrap_or(false);
            let name = entry.file_name().to_string_lossy().to_string();
            let Some(code) = ietf_code_of(&name).filter(|_| is_file) else { continue };
            let has_fourth_column = if with_fourth_column { self.fourth_column(&name, &entry.path())? } else { false };
            out.push(Source { ietf_code: code, has_fourth_column });
        }
        out.sort_by(|a, b| a.ietf_code.cmp(&b.ietf_code));
        Ok(out)
    }

    fn fourth_column(&self, name: &str, path: &std::path::Path) -> Result<bool, SourcesError> {
        let meta = std::fs::metadata(path).map_err(|e| SourcesError::Read(name.to_string(), e.to_string()))?;
        let stamp = (meta.modified().ok(), meta.len());
        if let Some((s, v)) = self.fourth.lock().map_err(|_| SourcesError::Read(name.to_string(), "the cache is poisoned".into()))?.get(name) {
            if *s == stamp {
                return Ok(*v);
            }
        }
        let bytes = std::fs::read(path).map_err(|e| SourcesError::Read(name.to_string(), e.to_string()))?;
        let table = read_stet(&bytes).map_err(|e| SourcesError::Docx(name.to_string(), e.to_string()))?;
        // DOC: for every table, every row, `len(row.cells) > 3 and row.cells[3].text`
        let has = table.value.tables.iter().flat_map(|t| t.rows.iter()).any(|r| r.cells.get(3).is_some_and(|c| !c.is_empty()));
        if let Ok(mut m) = self.fourth.lock() {
            m.insert(name.to_string(), (stamp, has));
        }
        Ok(has)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_code_is_what_follows_the_last_stet_underscore() {
        assert_eq!(ietf_code_of("stet_es-419.docx").as_deref(), Some("es-419"));
        assert_eq!(ietf_code_of("stet_stet_x.docx").as_deref(), Some("x"));
        assert_eq!(ietf_code_of("stet_en.doc"), None);
        assert_eq!(ietf_code_of("other_en.docx"), None);
        assert_eq!(ietf_code_of("README.org"), None);
    }
}
