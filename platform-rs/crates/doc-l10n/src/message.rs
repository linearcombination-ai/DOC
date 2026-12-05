//! One ICU MessageFormat message: its source text, parsed on first use, formatted for a locale.
//!
//! The engine is `formatjs_icu_messageformat` (the FormatJS team's Rust port: full ICU MessageFormat syntax, plural rules from ICU4X). It is used only here;
//! the rest of the platform sees [`Message`] and [`Arg`], so another engine is a change of this file.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use formatjs_icu_messageformat::{DateTimeFormatOptions, DateTimeKind, DateTimeValue, DefaultFormatters, ExtendedNumberFormatOptions, Formatters, IcuMessageFormat, Locale, NumericValue, Options, PluralCategory, PluralType, Value};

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

/// The plural locale aliases: a gateway tag ICU4X has no cardinal or ordinal rule under, read as the tag the browser's `Intl.PluralRules` maps it to (CLDR's own aliases and
/// script-less fallback), so that Rust and the browser agree. `tests/plurals.rs` holds the equality over 0..=200 for the whole gateway set.
pub const PLURAL_ALIASES: [(&str, &str); 3] = [("arb", "ar"), ("tl", "fil"), ("ur-deva", "ur")];

/// The tags whose plural rule is written by hand ([`malagasy`]): ICU4X's compiled data has no rule for Malagasy (`mg`), so `plt` (Plateau Malagasy), which the browser maps to `mg`, and `mg` itself use it.
pub const HAND_WRITTEN_PLURALS: [&str; 2] = ["plt", "mg"];

/// The language, and the script when there is one, of a locale, lower-case: `ur-Deva-IN` is `ur-deva`, `tl-PH` is `tl`.
fn plural_key(locale: &Locale) -> String {
    let id = &locale.id;
    match id.script {
        Some(script) => format!("{}-{}", id.language, script).to_ascii_lowercase(),
        None => id.language.as_str().to_ascii_lowercase(),
    }
}

/// Malagasy cardinal plural rule, as CLDR 42 ships it in ICU (`mg`): `one: n = 0..1`, otherwise `other`. Same as the browser's (Node 18, ICU 74: `new Intl.PluralRules('mg')` says `one` for 0 and 1, `other`
/// for 2 and up; `n` is the absolute value and a fraction is not in the range). Verified against `Intl.PluralRules` for 0..=200 by `tests/plurals.rs`.
fn malagasy(value: NumericValue) -> PluralCategory {
    let n = value.as_f64().abs();
    if n == 0.0 || n == 1.0 {
        PluralCategory::One
    } else {
        PluralCategory::Other
    }
}

/// ICU4X's own formatters, with the plural rules of [`PLURAL_ALIASES`] and [`HAND_WRITTEN_PLURALS`] put in front of its compiled data. Numbers and dates are untouched.
struct GatewayFormatters(DefaultFormatters);

impl Formatters for GatewayFormatters {
    fn format_number(&self, locale: &Locale, value: NumericValue, options: &ExtendedNumberFormatOptions) -> formatjs_icu_messageformat::Result<String> {
        self.0.format_number(locale, value, options)
    }

    fn format_datetime(&self, locale: &Locale, value: DateTimeValue, kind: DateTimeKind, options: &DateTimeFormatOptions) -> formatjs_icu_messageformat::Result<String> {
        self.0.format_datetime(locale, value, kind, options)
    }

    fn plural_category(&self, locale: &Locale, value: NumericValue, plural_type: PluralType) -> formatjs_icu_messageformat::Result<PluralCategory> {
        let key = plural_key(locale);
        if plural_type == PluralType::Cardinal && HAND_WRITTEN_PLURALS.contains(&key.as_str()) {
            return Ok(malagasy(value));
        }
        if let Some((_, to)) = PLURAL_ALIASES.iter().find(|(from, _)| *from == key) {
            if let Ok(mapped) = to.parse::<Locale>() {
                return self.0.plural_category(&mapped, value, plural_type);
            }
        }
        self.0.plural_category(locale, value, plural_type)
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
        match self.parsed.get_or_init(|| IcuMessageFormat::try_new_with_options(&self.source, Options::with_formatters(Arc::new(GatewayFormatters(DefaultFormatters)))).map_err(|e| e.to_string())) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malagasy_one_is_the_integers_zero_and_one_only() {
        for (n, want) in [(0.0, PluralCategory::One), (1.0, PluralCategory::One), (-1.0, PluralCategory::One), (0.5, PluralCategory::Other), (1.5, PluralCategory::Other), (2.0, PluralCategory::Other), (100.0, PluralCategory::Other)] {
            assert_eq!(malagasy(NumericValue::Float(n)), want, "{n}");
        }
        assert_eq!(malagasy(NumericValue::Integer(1)), PluralCategory::One);
        assert_eq!(malagasy(NumericValue::Unsigned(2)), PluralCategory::Other);
    }

    #[test]
    fn the_plural_key_is_the_language_and_the_script() {
        let key = |t: &str| plural_key(&t.parse::<Locale>().unwrap());
        assert_eq!((key("ur-Deva-IN").as_str(), key("tl-PH").as_str(), key("ARB").as_str(), key("pt-BR").as_str()), ("ur-deva", "tl", "arb", "pt"));
    }
}
