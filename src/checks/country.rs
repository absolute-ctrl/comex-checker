//! Country names in two languages.
//!
//! The NF-e names the country in Portuguese and the invoice in English, so a
//! plain text comparison would flag almost every correct shipment. This table
//! pairs the names up. A country missing from it is compared as written, which
//! can raise a false alarm but never hides a real difference.

/// Uppercase spellings of the same country, one country per row.
const COUNTRIES: &[&[&str]] = &[
    &["ALEMANHA", "GERMANY"],
    &["AFRICA DO SUL", "ÁFRICA DO SUL", "SOUTH AFRICA"],
    &["ARABIA SAUDITA", "ARÁBIA SAUDITA", "SAUDI ARABIA"],
    &["ARGENTINA"],
    &["AUSTRALIA", "AUSTRÁLIA"],
    &["BELGICA", "BÉLGICA", "BELGIUM"],
    &["BOLIVIA", "BOLÍVIA", "BOLIVIA, ESTADO PLURINACIONAL DA"],
    &["CANADA", "CANADÁ"],
    &["CHILE"],
    &["CHINA", "CHINA, REPUBLICA POPULAR", "CHINA, REPÚBLICA POPULAR"],
    &["COLOMBIA", "COLÔMBIA"],
    &["COSTA RICA"],
    &["EMIRADOS ARABES UNIDOS", "EMIRADOS ÁRABES UNIDOS", "UNITED ARAB EMIRATES", "UAE"],
    &["EQUADOR", "ECUADOR"],
    &["ESPANHA", "SPAIN"],
    &[
        "ESTADOS UNIDOS",
        "ESTADOS UNIDOS DA AMERICA",
        "ESTADOS UNIDOS DA AMÉRICA",
        "UNITED STATES",
        "UNITED STATES OF AMERICA",
        "USA",
    ],
    &["FRANCA", "FRANÇA", "FRANCE"],
    &["GUATEMALA"],
    &["INDIA", "ÍNDIA"],
    &["ISRAEL"],
    &["ITALIA", "ITÁLIA", "ITALY"],
    &["JAPAO", "JAPÃO", "JAPAN"],
    &["MEXICO", "MÉXICO"],
    &[
        "PAISES BAIXOS",
        "PAÍSES BAIXOS",
        "PAISES BAIXOS (HOLANDA)",
        "NETHERLANDS",
        "THE NETHERLANDS",
    ],
    &["PANAMA", "PANAMÁ"],
    &["PARAGUAI", "PARAGUAY"],
    &["PERU"],
    &["POLONIA", "POLÔNIA", "POLAND"],
    &["PORTUGAL"],
    &["REINO UNIDO", "UNITED KINGDOM", "UK"],
    &["REPUBLICA DOMINICANA", "REPÚBLICA DOMINICANA", "DOMINICAN REPUBLIC"],
    &["URUGUAI", "URUGUAY"],
];

/// True if both names mean the same country.
pub fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_uppercase(), b.to_uppercase());
    a == b || COUNTRIES.iter().any(|row| row.contains(&a.as_str()) && row.contains(&b.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_portuguese_with_english() {
        assert!(same("REINO UNIDO", "United Kingdom"));
        assert!(same("Itália", "Italy"));
        assert!(!same("REINO UNIDO", "United States"));
    }

    #[test]
    fn unlisted_countries_are_compared_as_written() {
        assert!(same("FIJI", "Fiji"));
        assert!(!same("NORUEGA", "Norway"));
    }
}
