//! One parser per document. Each takes the file's text and returns a `DocView`.

pub mod invoice;
pub mod nfe;
pub mod packing;

use std::path::Path;

use rust_decimal::Decimal;

use crate::error::{Error, Result};

/// Reads a UTF-8 file, dropping the byte order mark that Excel likes to add.
pub fn read_text(path: &Path) -> Result<String> {
    let text = std::fs::read_to_string(path)?;
    Ok(match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text,
    })
}

/// Parses a quantity, weight or amount exactly, with a dot as decimal separator.
/// Negative and absurdly large values are errors: no shipment has them, and the
/// upper limit keeps later sums and products inside what `Decimal` can hold.
fn decimal(field: &'static str, value: &str) -> Result<Decimal> {
    let limit = Decimal::from(1_000_000_000_000_i64);
    Decimal::from_str_exact(value.trim())
        .ok()
        .filter(|d| !d.is_sign_negative() && *d < limit)
        .ok_or_else(|| Error::InvalidNumber { field, value: value.to_owned() })
}

/// Accepts `64039990` or `6403.99.90` and returns the 8 digits.
fn ncm(value: &str) -> Result<String> {
    let digits = value.trim().replace('.', "");
    if digits.len() == 8 && digits.bytes().all(|b| b.is_ascii_digit()) {
        Ok(digits)
    } else {
        Err(Error::InvalidNcm(value.to_owned()))
    }
}

/// Trims a text field; blank counts as absent.
fn text(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn decimals_are_exact_and_reject_junk() {
        assert_eq!(decimal("x", " 0.001 ").unwrap(), dec!(0.001));
        for bad in ["", "1,5", "abc", "-1", "1e3", "9999999999999"] {
            assert!(decimal("x", bad).is_err(), "{bad} should be rejected");
        }
    }

    #[test]
    fn ncm_loses_its_dots_and_must_have_8_digits() {
        assert_eq!(ncm("6403.99.90").unwrap(), "64039990");
        assert!(ncm("640399").is_err());
        assert!(ncm("6403999X").is_err());
    }
}
