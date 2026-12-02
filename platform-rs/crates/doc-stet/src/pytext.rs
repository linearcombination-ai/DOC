//! Python string semantics where DOC's STET reference parsing depends on them (`int()`, `str.strip()`). A copy of the part of `doc-passages`' `pytext` STET
//! needs: the two apps must not depend on each other (`ci/check_deps.py`), and the helper is small and fixed by Python's own rules.

use unicode_general_category::{get_general_category, GeneralCategory as G};

pub use doc_lookup::pytext::{is_py_space, py_strip};

/// `str.split()` with no argument.
pub fn py_split_whitespace(s: &str) -> Vec<&str> {
    s.split(is_py_space).filter(|p| !p.is_empty()).collect()
}

/// Python 3 `re` `\w` for `str` patterns: `str.isalnum()` or `_`.
pub fn is_py_word(c: char) -> bool {
    c == '_'
        || matches!(
            get_general_category(c),
            G::UppercaseLetter | G::LowercaseLetter | G::TitlecaseLetter | G::ModifierLetter | G::OtherLetter | G::DecimalNumber | G::LetterNumber | G::OtherNumber
        )
}

/// Unicode decimal digit (`Nd`), what Python's `\d` and `int()` accept.
pub fn is_decimal_digit(c: char) -> bool {
    get_general_category(c) == G::DecimalNumber
}

/// Python `str.isdigit()` for one character: decimal digits plus the superscript, subscript and circled digits.
pub fn is_py_digit(c: char) -> bool {
    is_decimal_digit(c) || matches!(c, '\u{b2}' | '\u{b3}' | '\u{b9}' | '\u{2070}' | '\u{2074}'..='\u{2079}' | '\u{2080}'..='\u{2089}' | '\u{2460}'..='\u{2468}' | '\u{2776}'..='\u{277e}')
}

/// The value of a Unicode decimal digit (`unicodedata.decimal`): digits come in contiguous runs of ten.
fn decimal_value(c: char) -> Option<u32> {
    if !is_decimal_digit(c) {
        return None;
    }
    let mut start = c as u32;
    while let Some(prev) = start.checked_sub(1).and_then(char::from_u32) {
        if is_decimal_digit(prev) {
            start -= 1;
        } else {
            break;
        }
    }
    Some(((c as u32) - start) % 10)
}

/// Python `int(text)` on a `str`: surrounding whitespace, optional sign, Unicode decimal digits, single underscores between digits. `None` is
/// `ValueError`. A magnitude beyond `i128` is `None` (Python has arbitrary precision; no real input comes near).
pub fn py_int(text: &str) -> Option<i128> {
    let t = py_strip(text);
    let (neg, digits) = match t.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    if digits.is_empty() || digits.starts_with('_') || digits.ends_with('_') || digits.contains("__") {
        return None;
    }
    let mut value: i128 = 0;
    for c in digits.chars() {
        if c == '_' {
            continue;
        }
        value = value.checked_mul(10)?.checked_add(i128::from(decimal_value(c)?))?;
    }
    Some(if neg { -value } else { value })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn py_int_cases() {
        assert_eq!(py_int(" 12 "), Some(12));
        assert_eq!(py_int("+5"), Some(5));
        assert_eq!(py_int("-5"), Some(-5));
        assert_eq!(py_int("1_0"), Some(10));
        assert_eq!(py_int("1__0"), None);
        assert_eq!(py_int("_1"), None);
        assert_eq!(py_int(""), None);
        assert_eq!(py_int("3-x"), None);
        assert_eq!(py_int("٣"), Some(3));
        assert_eq!(py_int("0x10"), None);
    }

    #[test]
    fn split_and_strip_match_python() {
        assert_eq!(py_strip("\u{1c}a\u{a0} "), "a");
        assert_eq!(py_split_whitespace(" a\u{1d}b  c "), vec!["a", "b", "c"]);
    }
}
