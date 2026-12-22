//! The shared model: every parser returns a [`DocView`], every check reads it.

use std::fmt;

use rust_decimal::Decimal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocKind {
    Nfe,
    Invoice,
    PackingList,
}

impl fmt::Display for DocKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            DocKind::Nfe => "NF-e",
            DocKind::Invoice => "Invoice",
            DocKind::PackingList => "Packing List",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Incoterm {
    Exw,
    Fca,
    Fas,
    Fob,
    Cfr,
    Cpt,
    Cif,
    Cip,
    Dap,
    Dpu,
    Ddp,
}

impl Incoterm {
    /// Reads a three-letter code. Anything else, such as "FOB Rio Grande", is `None`.
    pub fn from_code(code: &str) -> Option<Self> {
        Some(match code.trim().to_ascii_uppercase().as_str() {
            "EXW" => Incoterm::Exw,
            "FCA" => Incoterm::Fca,
            "FAS" => Incoterm::Fas,
            "FOB" => Incoterm::Fob,
            "CFR" => Incoterm::Cfr,
            "CPT" => Incoterm::Cpt,
            "CIF" => Incoterm::Cif,
            "CIP" => Incoterm::Cip,
            "DAP" => Incoterm::Dap,
            "DPU" => Incoterm::Dpu,
            "DDP" => Incoterm::Ddp,
            _ => return None,
        })
    }
}

impl fmt::Display for Incoterm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The variant names are the codes, only in a different case.
        f.write_str(&format!("{self:?}").to_uppercase())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Party {
    pub name: String,
    /// Letters and digits only, no punctuation.
    pub tax_id: Option<String>,
    pub country: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// 8 digits, no dots.
    pub ncm: String,
    /// "PR", "UN"...
    pub unit: Option<String>,
    pub quantity: Decimal,
    /// Invoice only.
    pub unit_price: Option<Decimal>,
    /// Invoice only.
    pub line_total: Option<Decimal>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Totals {
    pub net_kg: Option<Decimal>,
    pub gross_kg: Option<Decimal>,
    pub packages: Option<u32>,
    pub amount: Option<Decimal>,
}

/// What every parser returns. A field the document doesn't carry is `None`.
#[derive(Debug, Clone, PartialEq)]
pub struct DocView {
    pub kind: DocKind,
    pub exporter: Option<Party>,
    pub importer: Option<Party>,
    pub lines: Vec<Line>,
    pub totals: Totals,
    pub port_of_loading: Option<String>,
    pub incoterm: Option<Incoterm>,
    pub freight: Option<Decimal>,
    pub insurance: Option<Decimal>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incoterm_codes_round_trip() {
        assert_eq!(Incoterm::from_code(" fob "), Some(Incoterm::Fob));
        assert_eq!(Incoterm::Fob.to_string(), "FOB");
        assert_eq!(Incoterm::from_code("FOB Rio Grande"), None);
    }
}
