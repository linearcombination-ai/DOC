//! The request body of `POST /passages/document_docx`, validated the way DOC's pydantic model does (`PassagesDocumentRequest`, pydantic 2): every field is
//! required, a nullable one may be `null`, numbers and booleans are coerced the way pydantic's default (lax) mode does, the email address must look like one.
//! A failure is a list of [`Problem`]s, which the route answers as DOC's app does for any `RequestValidationError`:
//! `422 {"status_code": 10422, "message": <the errors>, "data": null}`.
//!
//! The wording of `message` follows FastAPI's error dicts (`{'type': 'missing', 'loc': ('body', 'lang0_code'), 'msg': 'Field required', 'input': {...}}`); it is
//! built for a reader, not matched byte for byte (the status code and the envelope are what a client reads).

use doc_passages::model::{BibleReference, BibleReferenceWithAvailability, PassagesRequest};
use serde_json::Value;

/// One validation error: pydantic's `type`, the location, the message, and the offending input.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub kind: &'static str,
    pub loc: Vec<Loc>,
    pub msg: String,
    pub input: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Loc {
    Key(String),
    Index(usize),
}

/// A validated request: the model, and the address the document is to be mailed to (not part of the model or of the cache key).
#[derive(Clone, Debug)]
pub struct Validated {
    pub request: PassagesRequest,
    pub email: Option<String>,
}

fn py_str(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::new();
    out.push(quote);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// Python's `repr` of a JSON value (what FastAPI prints for an error's `input`).
pub fn py_repr(v: &Value) -> String {
    match v {
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => py_str(s),
        Value::Array(a) => format!("[{}]", a.iter().map(py_repr).collect::<Vec<_>>().join(", ")),
        Value::Object(o) => format!("{{{}}}", o.iter().map(|(k, v)| format!("{}: {}", py_str(k), py_repr(v))).collect::<Vec<_>>().join(", ")),
    }
}

impl Problem {
    fn loc_text(&self) -> String {
        let items: Vec<String> = self
            .loc
            .iter()
            .map(|l| match l {
                Loc::Key(k) => py_str(k),
                Loc::Index(i) => i.to_string(),
            })
            .collect();
        match items.len() {
            1 => format!("({},)", items[0]),
            _ => format!("({})", items.join(", ")),
        }
    }

    /// FastAPI's error dict as Python prints it.
    pub fn text(&self) -> String {
        format!("{{'type': {}, 'loc': {}, 'msg': {}, 'input': {}}}", py_str(self.kind), self.loc_text(), py_str(&self.msg), py_repr(&self.input))
    }
}

/// The 422 `message` of a list of problems (FastAPI's `RequestValidationError` text, newlines folded as the app's handler does).
pub fn message(problems: &[Problem]) -> String {
    format!("[{}]", problems.iter().map(Problem::text).collect::<Vec<_>>().join(", "))
}

fn at(base: &[Loc], key: &str) -> Vec<Loc> {
    let mut v = base.to_vec();
    v.push(Loc::Key(key.to_string()));
    v
}

fn missing(loc: Vec<Loc>, input: &Value) -> Problem {
    Problem { kind: "missing", loc, msg: "Field required".into(), input: input.clone() }
}

fn string(obj: &serde_json::Map<String, Value>, key: &str, loc: &[Loc], whole: &Value, out: &mut Vec<Problem>) -> Option<String> {
    match obj.get(key) {
        None => {
            out.push(missing(at(loc, key), whole));
            None
        }
        Some(Value::String(s)) => Some(s.clone()),
        Some(other) => {
            out.push(Problem { kind: "string_type", loc: at(loc, key), msg: "Input should be a valid string".into(), input: other.clone() });
            None
        }
    }
}

fn nullable_string(obj: &serde_json::Map<String, Value>, key: &str, loc: &[Loc], whole: &Value, out: &mut Vec<Problem>) -> Option<Option<String>> {
    match obj.get(key) {
        None => {
            out.push(missing(at(loc, key), whole));
            None
        }
        Some(Value::Null) => Some(None),
        Some(Value::String(s)) => Some(Some(s.clone())),
        Some(other) => {
            out.push(Problem { kind: "string_type", loc: at(loc, key), msg: "Input should be a valid string".into(), input: other.clone() });
            None
        }
    }
}

/// pydantic's lax `int`: an integer, a float with no fractional part, or a string of digits.
fn lax_int(v: &Value) -> Result<i64, (&'static str, &'static str)> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().filter(|f| f.fract() == 0.0 && f.abs() < 9.0e15).map(|f| f as i64)).ok_or(("int_from_float", "Input should be a valid integer, got a number with a fractional part")),
        Value::String(s) => s.trim().parse::<i64>().map_err(|_| ("int_parsing", "Input should be a valid integer, unable to parse string as an integer")),
        _ => Err(("int_type", "Input should be a valid integer")),
    }
}

fn int(obj: &serde_json::Map<String, Value>, key: &str, loc: &[Loc], whole: &Value, out: &mut Vec<Problem>) -> Option<i64> {
    match obj.get(key) {
        None => {
            out.push(missing(at(loc, key), whole));
            None
        }
        Some(v) => match lax_int(v) {
            Ok(n) => Some(n),
            Err((kind, msg)) => {
                out.push(Problem { kind, loc: at(loc, key), msg: msg.into(), input: v.clone() });
                None
            }
        },
    }
}

fn nullable_int(obj: &serde_json::Map<String, Value>, key: &str, loc: &[Loc], whole: &Value, out: &mut Vec<Problem>) -> Option<Option<i64>> {
    match obj.get(key) {
        None => {
            out.push(missing(at(loc, key), whole));
            None
        }
        Some(Value::Null) => Some(None),
        Some(v) => match lax_int(v) {
            Ok(n) => Some(Some(n)),
            Err((kind, msg)) => {
                out.push(Problem { kind, loc: at(loc, key), msg: msg.into(), input: v.clone() });
                None
            }
        },
    }
}

/// pydantic's lax `bool`: a boolean, 0 or 1, or one of the usual words.
fn lax_bool(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => match n.as_i64() {
            Some(0) => Some(false),
            Some(1) => Some(true),
            _ => None,
        },
        Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "0" | "off" | "f" | "false" | "n" | "no" => Some(false),
            "1" | "on" | "t" | "true" | "y" | "yes" => Some(true),
            _ => None,
        },
        _ => None,
    }
}

/// What `email-validator` (pydantic's `EmailStr`) accepts, in the part that matters here: one `@`, a local part and a dotted domain with no space or control
/// character. (Not the whole RFC grammar: the address is only ever used to send mail.)
pub fn plausible_email(s: &str) -> bool {
    let Some((local, domain)) = s.rsplit_once('@') else { return false };
    let ok_char = |c: char| !c.is_whitespace() && !c.is_control() && c != '<' && c != '>' && c != ',' && c != ';' && c != '(' && c != ')';
    !local.is_empty()
        && local.len() <= 64
        && local.chars().all(ok_char)
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..")
        && domain.contains('.')
        && !domain.starts_with(['.', '-'])
        && !domain.ends_with(['.', '-'])
        && !domain.contains("..")
        && domain.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '-')
        && domain.len() <= 253
}

fn reference(v: &Value, base: &[Loc], out: &mut Vec<Problem>) -> Option<BibleReference> {
    let Some(obj) = v.as_object() else {
        out.push(Problem { kind: "model_attributes_type", loc: base.to_vec(), msg: "Input should be a valid dictionary or object to extract fields from".into(), input: v.clone() });
        return None;
    };
    let before = out.len();
    let lang_code = nullable_string(obj, "lang_code", base, v, out);
    let book_code = string(obj, "book_code", base, v, out);
    let book_name = string(obj, "book_name", base, v, out);
    let start_chapter = int(obj, "start_chapter", base, v, out);
    let start_chapter_verse_ref = string(obj, "start_chapter_verse_ref", base, v, out);
    let end_chapter = nullable_int(obj, "end_chapter", base, v, out);
    let end_chapter_verse_ref = nullable_string(obj, "end_chapter_verse_ref", base, v, out);
    if out.len() != before {
        return None;
    }
    Some(BibleReference { lang_code: lang_code?, book_code: book_code?, book_name: book_name?, start_chapter: start_chapter?, start_chapter_verse_ref: start_chapter_verse_ref?, end_chapter: end_chapter?, end_chapter_verse_ref: end_chapter_verse_ref? })
}

fn with_availability(v: &Value, base: &[Loc], out: &mut Vec<Problem>) -> Option<BibleReferenceWithAvailability> {
    let Some(obj) = v.as_object() else {
        out.push(Problem { kind: "model_attributes_type", loc: base.to_vec(), msg: "Input should be a valid dictionary or object to extract fields from".into(), input: v.clone() });
        return None;
    };
    let before = out.len();
    let reference = match obj.get("reference") {
        None => {
            out.push(missing(at(base, "reference"), v));
            None
        }
        Some(r) => self::reference(r, &at(base, "reference"), out),
    };
    let is_available = match obj.get("is_available") {
        None => {
            out.push(missing(at(base, "is_available"), v));
            None
        }
        Some(b) => match lax_bool(b) {
            Some(b) => Some(b),
            None => {
                out.push(Problem { kind: "bool_parsing", loc: at(base, "is_available"), msg: "Input should be a valid boolean, unable to interpret input".into(), input: b.clone() });
                None
            }
        },
    };
    if out.len() != before {
        return None;
    }
    Some(BibleReferenceWithAvailability { reference: reference?, is_available: is_available? })
}

/// Validate the parsed JSON body.
pub fn validate(body: &Value) -> Result<Validated, Vec<Problem>> {
    let base = vec![Loc::Key("body".to_string())];
    let Some(obj) = body.as_object() else {
        return Err(vec![Problem { kind: "model_attributes_type", loc: base, msg: "Input should be a valid dictionary or object to extract fields from".into(), input: body.clone() }]);
    };
    let mut out: Vec<Problem> = Vec::new();
    let lang0_code = string(obj, "lang0_code", &base, body, &mut out);
    let lang0_name = string(obj, "lang0_name", &base, body, &mut out);
    let lang1_code = nullable_string(obj, "lang1_code", &base, body, &mut out);
    let lang1_name = nullable_string(obj, "lang1_name", &base, body, &mut out);
    let refs_loc = at(&base, "bible_references");
    let bible_references = match obj.get("bible_references") {
        None => {
            out.push(missing(refs_loc, body));
            None
        }
        Some(Value::Array(items)) => {
            let mut list: Vec<BibleReferenceWithAvailability> = Vec::with_capacity(items.len());
            let mut ok = true;
            for (i, item) in items.iter().enumerate() {
                let mut loc = refs_loc.clone();
                loc.push(Loc::Index(i));
                match with_availability(item, &loc, &mut out) {
                    Some(r) => list.push(r),
                    None => ok = false,
                }
            }
            ok.then_some(list)
        }
        Some(other) => {
            out.push(Problem { kind: "list_type", loc: refs_loc, msg: "Input should be a valid list".into(), input: other.clone() });
            None
        }
    };
    let email = match obj.get("email_address") {
        None => {
            out.push(missing(at(&base, "email_address"), body));
            None
        }
        Some(Value::Null) => Some(None),
        Some(Value::String(s)) if plausible_email(s) => Some(Some(s.clone())),
        Some(Value::String(s)) => {
            out.push(Problem { kind: "value_error", loc: at(&base, "email_address"), msg: format!("value is not a valid email address: {}", if s.contains('@') { "The email address is not valid." } else { "An email address must have an @-sign." }), input: Value::String(s.clone()) });
            None
        }
        Some(other) => {
            out.push(Problem { kind: "string_type", loc: at(&base, "email_address"), msg: "Input should be a valid string".into(), input: other.clone() });
            None
        }
    };
    if !out.is_empty() {
        return Err(out);
    }
    match (lang0_code, lang0_name, lang1_code, lang1_name, bible_references, email) {
        (Some(lang0_code), Some(lang0_name), Some(lang1_code), Some(lang1_name), Some(bible_references), Some(email)) => {
            Ok(Validated { request: PassagesRequest { lang0_code, lang0_name, lang1_code, lang1_name, bible_references }, email })
        }
        _ => Err(out),
    }
}
