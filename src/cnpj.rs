//! CNPJ check digits (modulo 11).
//!
//! Since July 2026 the first 12 characters of a new CNPJ may be letters as well
//! as digits. A character is worth its ASCII code minus 48, so digits keep the
//! value they always had and one algorithm covers both formats.

/// Strips punctuation and uppercases: `99.999.999/0001-91` becomes `99999999000191`.
pub fn normalize(cnpj: &str) -> String {
    cnpj.chars()
        .filter(|c| !matches!(c, '.' | '/' | '-') && !c.is_whitespace())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Computes the two check digits for the first 12 characters of a CNPJ.
/// Returns `None` unless there are exactly 12 letters or digits.
pub fn check_digits(base: &str) -> Option<String> {
    let base = normalize(base);
    if base.len() != 12 || !base.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    let mut values: Vec<u32> = base.bytes().map(|b| u32::from(b - b'0')).collect();
    let first = check_digit(&values);
    values.push(first);
    let second = check_digit(&values);
    Some(format!("{first}{second}"))
}

/// True if the CNPJ, with or without punctuation, ends in the right check digits.
pub fn is_valid(cnpj: &str) -> bool {
    let cnpj = normalize(cnpj);
    match cnpj.split_at_checked(12) {
        Some((base, digits)) => check_digits(base).as_deref() == Some(digits),
        None => false,
    }
}

/// Weights run 2, 3, ... 9 from the right, then start again at 2.
fn check_digit(values: &[u32]) -> u32 {
    let sum: u32 = values.iter().rev().zip((2..=9).cycle()).map(|(v, w)| v * w).sum();
    match sum % 11 {
        0 | 1 => 0,
        rest => 11 - rest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_digits_for_a_numeric_cnpj() {
        assert_eq!(check_digits("999999990001").as_deref(), Some("91"));
    }

    #[test]
    fn computes_digits_for_an_alphanumeric_cnpj() {
        // The example Receita Federal published with the new format.
        assert_eq!(check_digits("12ABC34501DE").as_deref(), Some("35"));
    }

    #[test]
    fn accepts_punctuation_and_rejects_a_wrong_digit() {
        assert!(is_valid("99.999.999/0001-91"));
        assert!(!is_valid("99.999.999/0001-92"));
        assert!(!is_valid("99.999.999/0001-9"));
    }

    #[test]
    fn rejects_malformed_input_without_panicking() {
        assert_eq!(check_digits("123"), None);
        assert_eq!(check_digits("99999999000ç"), None);
        assert!(!is_valid(""));
        assert!(!is_valid("9999999900çç91"));
    }
}
