//! The SMT-LIB literals and symbols that spell constraint terms.

use crate::value::{BigInt, Decimal};

// ========================================================================
// Constants
// ========================================================================

/// The last character SMT-LIB 2.6 strings can hold.
const MAX_STRING_CHAR: u32 = 0x2FFFF;
const DECIMAL_POINT: char = '.';

// ========================================================================
// Literals
// ========================================================================

pub(super) fn int_literal(value: &BigInt) -> String {
    if *value < BigInt::ZERO {
        format!("(- {})", -value)
    } else {
        value.to_string()
    }
}

/// `value` as a decimal numeral, which SMT-LIB reads as a Real.
pub(super) fn real_literal(value: &Decimal) -> String {
    let mantissa = value.mantissa();
    let digits = if *mantissa < BigInt::ZERO {
        (-mantissa).to_string()
    } else {
        mantissa.to_string()
    };
    let numeral = match usize::try_from(-value.exponent()) {
        Ok(scale) if scale > 0 => {
            let digits = format!("{digits:0>width$}", width = scale + 1);
            let (whole, fraction) = digits.split_at(digits.len() - scale);
            format!("{whole}{DECIMAL_POINT}{fraction}")
        }
        _ => {
            let zeros = "0".repeat(usize::try_from(value.exponent()).unwrap_or_default());
            format!("{digits}{zeros}{DECIMAL_POINT}0")
        }
    };
    if *mantissa < BigInt::ZERO {
        format!("(- {numeral})")
    } else {
        numeral
    }
}

/// `text` as an SMT-LIB string literal, or why it cannot be one.
pub(super) fn string_literal(text: &str) -> Result<String, String> {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\"\""),
            ' '..='~' if c != '\\' => out.push(c),
            c if u32::from(c) <= MAX_STRING_CHAR => {
                out.push_str(&format!("\\u{{{:x}}}", u32::from(c)));
            }
            c => {
                return Err(format!(
                    "`{}` is beyond the characters a prover's strings hold",
                    c.escape_unicode()
                ));
            }
        }
    }
    out.push('"');
    Ok(out)
}

/// `name` as a quoted SMT-LIB symbol, `|PORT|`, or why it cannot be one.
pub(super) fn symbol(name: &str) -> Result<String, String> {
    if name.contains(['|', '\\']) {
        return Err(format!("`{name}` cannot name a value for a prover"));
    }
    Ok(format!("|{name}|"))
}

// ========================================================================
// Tests
// ========================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_real_literal_keeps_every_digit() {
        let cases = [
            ("1.25", "1.25"),
            ("-0.005", "(- 0.005)"),
            ("12e3", "12000.0"),
        ];
        for (written, expected) in cases {
            let decimal: Decimal = written.parse().unwrap();
            assert_eq!(real_literal(&decimal), expected, "{written}");
        }
    }

    #[test]
    fn test_string_literal_escapes_quotes_backslashes_and_non_ascii() {
        assert_eq!(
            string_literal("a\"b\\c é").unwrap(),
            "\"a\"\"b\\u{5c}c \\u{e9}\""
        );
    }
}
