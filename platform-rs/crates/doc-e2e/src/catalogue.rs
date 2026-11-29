//! The catalogue: what `record_catalogue.py` wrote.
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Clone, Deserialize)]
pub struct Call {
    pub op: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub json: Value,
    #[serde(default)]
    pub rid: String,
    #[serde(default)]
    pub check: String,
    #[serde(default)]
    pub suffix: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    pub id: String,
    #[serde(default)]
    pub markers: Vec<String>,
    pub skip: Option<String>,
    #[serde(default)]
    pub calls: Vec<Call>,
    pub custom: Option<String>,
}

impl Entry {
    /// `tests/e2e/doc/test_api.py::test_x[p]` -> (`tests.e2e.doc.test_api`, `test_x[p]`): pytest's junit classname and name.
    pub fn junit_names(&self) -> (String, String) {
        let (file, name) = self.id.split_once("::").unwrap_or((self.id.as_str(), ""));
        let module = file.strip_suffix(".py").unwrap_or(file).replace('/', ".");
        (module, name.to_string())
    }
}

pub fn parse(text: &str) -> Result<Vec<Entry>, String> {
    serde_json::from_str(text).map_err(|e| format!("catalogue: {e}"))
}

pub fn load(path: &str) -> Result<Vec<Entry>, String> {
    parse(&std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?)
}
