//! The request body of `POST /stet/documents_docx`, validated the way DOC's pydantic model does (`StetDocumentRequest`, pydantic 2): `lang0_code` and `lang1_code` are
//! required strings, `use_increased_line_spacing` is a lax boolean that defaults to `false`, `email_address` is required (it may be `null`) and must look like an address.
//! A failure is a list of [`Problem`]s, which the route answers as DOC's app does for any `RequestValidationError`:
//! `422 {"status_code": 10422, "message": <the errors>, "data": null}`. The wording of `message` follows FastAPI's error dicts; it is built for a reader, not matched
//! byte for byte (the status code and the envelope are what a client reads).

use doc_stet::StetRequest;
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
    pub request: StetRequest,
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

/// The 422 `message` of a list of problems (FastAPI's `RequestValidationError` text).
pub fn message(problems: &[Problem]) -> String {
    format!("[{}]", problems.iter().map(Problem::text).collect::<Vec<_>>().join(", "))
}

fn at(key: &str) -> Vec<Loc> {
    vec![Loc::Key("body".to_string()), Loc::Key(key.to_string())]
}

fn missing(key: &str, input: &Value) -> Problem {
    Problem { kind: "missing", loc: at(key), msg: "Field required".into(), input: input.clone() }
}

fn string(obj: &serde_json::Map<String, Value>, key: &str, whole: &Value, out: &mut Vec<Problem>) -> Option<String> {
    match obj.get(key) {
        None => {
            out.push(missing(key, whole));
            None
        }
        Some(Value::String(s)) => Some(s.clone()),
        Some(other) => {
            out.push(Problem { kind: "string_type", loc: at(key), msg: "Input should be a valid string".into(), input: other.clone() });
            None
        }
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

/// Validate the parsed JSON body.
pub fn validate(body: &Value) -> Result<Validated, Vec<Problem>> {
    let Some(obj) = body.as_object() else {
        return Err(vec![Problem { kind: "model_attributes_type", loc: vec![Loc::Key("body".to_string())], msg: "Input should be a valid dictionary or object to extract fields from".into(), input: body.clone() }]);
    };
    let mut out: Vec<Problem> = Vec::new();
    let lang0_code = string(obj, "lang0_code", body, &mut out);
    let lang1_code = string(obj, "lang1_code", body, &mut out);
    let spacing = match obj.get("use_increased_line_spacing") {
        None => Some(false),
        Some(v) => match lax_bool(v) {
            Some(b) => Some(b),
            None => {
                out.push(Problem { kind: "bool_parsing", loc: at("use_increased_line_spacing"), msg: "Input should be a valid boolean, unable to interpret input".into(), input: v.clone() });
                None
            }
        },
    };
    let email = match obj.get("email_address") {
        None => {
            out.push(missing("email_address", body));
            None
        }
        Some(Value::Null) => Some(None),
        Some(Value::String(s)) if plausible_email(s) => Some(Some(s.clone())),
        Some(Value::String(s)) => {
            out.push(Problem { kind: "value_error", loc: at("email_address"), msg: format!("value is not a valid email address: {}", if s.contains('@') { "The email address is not valid." } else { "An email address must have an @-sign." }), input: Value::String(s.clone()) });
            None
        }
        Some(other) => {
            out.push(Problem { kind: "string_type", loc: at("email_address"), msg: "Input should be a valid string".into(), input: other.clone() });
            None
        }
    };
    match (lang0_code, lang1_code, spacing, email) {
        (Some(lang0_code), Some(lang1_code), Some(use_increased_line_spacing), Some(email)) if out.is_empty() => Ok(Validated { request: StetRequest { lang0_code, lang1_code, use_increased_line_spacing }, email }),
        _ => Err(out),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_good_body_is_a_request_and_the_spacing_defaults_to_false() {
        let v = validate(&json!({"lang0_code": "en", "lang1_code": "es-419", "email_address": null})).unwrap();
        assert_eq!((v.request.lang0_code.as_str(), v.request.lang1_code.as_str(), v.request.use_increased_line_spacing, v.email), ("en", "es-419", false, None));
        let v = validate(&json!({"lang0_code": "en", "lang1_code": "fr", "use_increased_line_spacing": "yes", "email_address": "a@b.org"})).unwrap();
        assert!(v.request.use_increased_line_spacing && v.email.as_deref() == Some("a@b.org"));
    }

    #[test]
    fn what_pydantic_refuses_is_refused_with_its_type_and_location() {
        let p = validate(&json!({"lang1_code": 3, "use_increased_line_spacing": "maybe", "email_address": "nope"})).unwrap_err();
        let kinds: Vec<(&str, String)> = p.iter().map(|p| (p.kind, p.loc_text())).collect();
        assert_eq!(kinds, vec![("missing", "('body', 'lang0_code')".to_string()), ("string_type", "('body', 'lang1_code')".to_string()), ("bool_parsing", "('body', 'use_increased_line_spacing')".to_string()), ("value_error", "('body', 'email_address')".to_string())]);
        assert!(message(&p).starts_with("[{'type': 'missing', 'loc': ('body', 'lang0_code'), 'msg': 'Field required'"));
        // the address has no default: absent is an error, null is fine
        assert_eq!(validate(&json!({"lang0_code": "en", "lang1_code": "fr"})).unwrap_err()[0].kind, "missing");
        assert_eq!(validate(&json!([])).unwrap_err()[0].kind, "model_attributes_type");
    }
}
