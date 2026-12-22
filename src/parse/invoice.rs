//! Commercial Invoice, JSON.

use serde::Deserialize;

use super::{decimal, ncm, text};
use crate::cnpj;
use crate::error::{Error, Result};
use crate::model::{DocKind, DocView, Incoterm, Line, Party, Totals};

// These structs mirror the file. Numbers stay `String` here, so serde rejects a
// bare JSON number and nothing passes through floating point. Unknown fields are
// errors because a typo such as "frieght" would otherwise hide a value.

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawInvoice {
    #[serde(rename = "number")]
    _number: Option<String>,
    #[serde(rename = "date")]
    _date: Option<String>,
    #[serde(rename = "currency")]
    _currency: Option<String>,
    exporter: Option<RawExporter>,
    buyer: Option<RawBuyer>,
    incoterm: Option<String>,
    port_of_loading: Option<String>,
    freight: Option<String>,
    insurance: Option<String>,
    lines: Vec<RawLine>,
    #[serde(default)]
    totals: RawTotals,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawExporter {
    name: String,
    tax_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBuyer {
    name: String,
    country: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLine {
    ncm: String,
    #[serde(rename = "description")]
    _description: Option<String>,
    unit: Option<String>,
    quantity: String,
    unit_price: Option<String>,
    line_total: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTotals {
    amount: Option<String>,
    net_kg: Option<String>,
    gross_kg: Option<String>,
    /// A count, not a measure, so a plain JSON integer is safe.
    packages: Option<u32>,
}

pub fn parse(json: &str) -> Result<DocView> {
    let raw: RawInvoice = serde_json::from_str(json)?;
    if raw.lines.is_empty() {
        return Err(Error::NoLines);
    }

    let incoterm = match raw.incoterm.as_deref().and_then(text) {
        Some(code) => Some(Incoterm::from_code(&code).ok_or(Error::InvalidIncoterm(code))?),
        None => None,
    };

    Ok(DocView {
        kind: DocKind::Invoice,
        exporter: raw.exporter.map(|e| Party {
            name: e.name.trim().to_owned(),
            tax_id: e.tax_id.as_deref().and_then(text).map(|id| cnpj::normalize(&id)),
            country: None,
        }),
        importer: raw.buyer.map(|b| Party {
            name: b.name.trim().to_owned(),
            tax_id: None,
            country: b.country.as_deref().and_then(text),
        }),
        lines: raw.lines.iter().map(line).collect::<Result<_>>()?,
        totals: Totals {
            net_kg: optional("totals.net_kg", &raw.totals.net_kg)?,
            gross_kg: optional("totals.gross_kg", &raw.totals.gross_kg)?,
            packages: raw.totals.packages,
            amount: optional("totals.amount", &raw.totals.amount)?,
        },
        port_of_loading: raw.port_of_loading.as_deref().and_then(text),
        incoterm,
        freight: optional("freight", &raw.freight)?,
        insurance: optional("insurance", &raw.insurance)?,
    })
}

fn line(raw: &RawLine) -> Result<Line> {
    Ok(Line {
        ncm: ncm(&raw.ncm)?,
        unit: raw.unit.as_deref().and_then(text),
        quantity: decimal("quantity", &raw.quantity)?,
        unit_price: optional("unit_price", &raw.unit_price)?,
        line_total: optional("line_total", &raw.line_total)?,
    })
}

fn optional(field: &'static str, value: &Option<String>) -> Result<Option<rust_decimal::Decimal>> {
    value.as_deref().map(|v| decimal(field, v)).transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    const LINE: &str = r#"{"ncm":"6403.99.90","unit":"PR","quantity":"12","unit_price":"18.50","line_total":"222.00"}"#;

    fn invoice(extra: &str) -> Result<DocView> {
        parse(&format!(r#"{{"lines":[{LINE}]{extra}}}"#))
    }

    #[test]
    fn fills_the_doc_view() {
        let doc = invoice(
            r#","exporter":{"name":"CALCADOS EXEMPLO LTDA","tax_id":"99.999.999/0001-91"},
               "incoterm":"CFR","freight":"350.00","insurance":null,
               "totals":{"net_kg":"9.650","packages":1}"#,
        )
        .unwrap();
        assert_eq!(doc.kind, DocKind::Invoice);
        assert_eq!(doc.exporter.unwrap().tax_id.as_deref(), Some("99999999000191"));
        assert_eq!(doc.lines[0].ncm, "64039990");
        assert_eq!(doc.lines[0].unit_price, Some(dec!(18.50)));
        assert_eq!(doc.incoterm, Some(Incoterm::Cfr));
        assert_eq!(doc.freight, Some(dec!(350)));
        assert_eq!(doc.insurance, None);
        assert_eq!(doc.totals.net_kg, Some(dec!(9.65)));
        assert_eq!(doc.totals.gross_kg, None);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(matches!(parse("{"), Err(Error::Json(_))));
        assert!(matches!(parse(r#"{"lines":[]}"#), Err(Error::NoLines)));
        assert!(matches!(invoice(r#","incoterm":"FOX""#), Err(Error::InvalidIncoterm(_))));
        // A bare number could already have lost precision.
        assert!(matches!(invoice(r#","freight":350.10"#), Err(Error::Json(_))));
        // A typo must not silently drop the field.
        assert!(matches!(invoice(r#","frieght":"350.10""#), Err(Error::Json(_))));
    }
}
