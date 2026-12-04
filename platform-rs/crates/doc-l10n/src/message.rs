//! One ICU MessageFormat message: its source text, parsed on first use, formatted for a locale.
//!
//! The engine is `formatjs_icu_messageformat` (the FormatJS team's Rust port: full ICU MessageFormat syntax, plural rules from ICU4X). It is used only here;
//! the rest of the platform sees [`Message`] and [`Arg`], so another engine is a change of this file.

use std::collections::HashMap;
use std::sync::OnceLock;

use formatjs_icu_messageformat::{IcuMessageFormat, Value};

use crate::error::L10nError;

/// A value for a placeholder. A number is for `plural` (and `#`); everything that is printed as it is (a name, a book, a count that is not
/// pluralised) goes in as text so that no locale's digit grouping touches it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arg<'a> {
    Str(&'a str),
    Int(i64),
}

impl<'a> From<&'a str> for Arg<'a> {
    fn from(s: &'a str) -> Arg<'a> {
        Arg::Str(s)
    }
}

impl<'a> From<&'a String> for Arg<'a> {
    fn from(s: &'a String) -> Arg<'a> {
        Arg::Str(s)
    }
}

impl From<i64> for Arg<'_> {
    fn from(n: i64) -> Self {
        Arg::Int(n)
    }
}

impl From<usize> for Arg<'_> {
    fn from(n: usize) -> Self {
        Arg::Int(i64::try_from(n).unwrap_or(i64::MAX))
    }
}

impl From<u32> for Arg<'_> {
    fn from(n: u32) -> Self {
        Arg::Int(i64::from(n))
    }
}

/// A message of a catalog.
pub struct Message {
    source: String,
    parsed: OnceLock<Result<IcuMessageFormat, String>>,
    /// The text of a message that takes no placeholder (`None`: it takes some, or it does not parse).
    plain: OnceLock<Option<String>>,
}

impl std::fmt::Debug for Message {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Message({:?})", self.source)
    }
}

impl Message {
    pub fn new(source: impl Into<String>) -> Message {
        Message { source: source.into(), parsed: OnceLock::new(), plain: OnceLock::new() }
    }

    /// The text as the catalog file has it (ICU syntax: quotes, braces and all).
    pub fn source(&self) -> &str {
        &self.source
    }

    fn engine(&self) -> Result<&IcuMessageFormat, L10nError> {
        match self.parsed.get_or_init(|| IcuMessageFormat::try_new(&self.source).map_err(|e| e.to_string())) {
            Ok(m) => Ok(m),
            Err(e) => Err(L10nError::Parse(e.clone())),
        }
    }

    /// Does the message parse?
    pub fn check(&self) -> Result<(), L10nError> {
        self.engine().map(|_| ())
    }

    /// The names of the placeholders the message uses, in order of appearance (no repeats).
    pub fn placeholders(&self) -> Result<Vec<String>, L10nError> {
        let mut names = Vec::new();
        collect(self.engine()?.get_ast(), &mut names);
        Ok(names)
    }

    /// Format for `locale` (a BCP 47 tag; it chooses the plural rules).
    pub fn format(&self, locale: &str, args: &[(&str, Arg<'_>)]) -> Result<String, L10nError> {
        let values: HashMap<String, Value> = args
            .iter()
            .map(|(k, v)| {
                let value = match v {
                    Arg::Str(s) => Value::from(*s),
                    Arg::Int(n) => Value::from(*n),
                };
                ((*k).to_string(), value)
            })
            .collect();
        self.engine()?.format_to_string(locale, &values).map_err(|e| L10nError::Format(e.to_string()))
    }

    /// The text of a message that takes no placeholder, with the ICU quoting resolved (`None` when it takes some).
    pub fn plain(&self) -> Option<&str> {
        self.plain.get_or_init(|| self.format("en", &[]).ok()).as_deref()
    }
}

fn collect(elements: &[formatjs_icu_messageformat::MessageFormatElement], names: &mut Vec<String>) {
    use formatjs_icu_messageformat::MessageFormatElement as E;
    let push = |n: &str, names: &mut Vec<String>| {
        if !names.iter().any(|x| x == n) {
            names.push(n.to_string());
        }
    };
    for e in elements {
        match e {
            E::Literal(_) | E::Pound(_) => {}
            E::Argument(a) => push(&a.value, names),
            E::Number(a) => push(&a.value, names),
            E::Date(a) => push(&a.value, names),
            E::Time(a) => push(&a.value, names),
            E::Select(s) => {
                push(&s.value, names);
                for o in s.options.values() {
                    collect(&o.value, names);
                }
            }
            E::Plural(p) => {
                push(&p.value, names);
                for o in p.options.values() {
                    collect(&o.value, names);
                }
            }
            E::Tag(t) => collect(&t.children, names),
        }
    }
}
