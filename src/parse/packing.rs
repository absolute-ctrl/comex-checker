//! Packing List, CSV with one row per carton.

use rust_decimal::Decimal;
use serde::Deserialize;

use super::{decimal, ncm, text};
use crate::cnpj;
use crate::error::{Error, Result};
use crate::model::{DocKind, DocView, Line, Party, Totals};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    #[serde(rename = "carton")]
    _carton: String,
    ncm: String,
    pairs: String,
    net_kg: String,
    gross_kg: String,
    // Optional columns. The first row that fills them in counts.
    exporter_name: Option<String>,
    exporter_tax_id: Option<String>,
}

pub fn parse(csv_text: &str) -> Result<DocView> {
    let mut reader =
        csv::ReaderBuilder::new().trim(csv::Trim::All).from_reader(csv_text.as_bytes());

    let mut lines = Vec::new();
    let mut packages = 0;
    let mut net_kg = Decimal::ZERO;
    let mut gross_kg = Decimal::ZERO;
    let mut exporter = None;

    for row in reader.deserialize() {
        let row: Row = row?;
        packages += 1;
        net_kg += decimal("net_kg", &row.net_kg)?;
        gross_kg += decimal("gross_kg", &row.gross_kg)?;
        lines.push(Line {
            ncm: ncm(&row.ncm)?,
            unit: None,
            quantity: decimal("pairs", &row.pairs)?,
            unit_price: None,
            line_total: None,
        });
        if exporter.is_none() {
            exporter = row.exporter_name.as_deref().and_then(text).map(|name| Party {
                name,
                tax_id: row
                    .exporter_tax_id
                    .as_deref()
                    .and_then(text)
                    .map(|id| cnpj::normalize(&id)),
                country: None,
            });
        }
    }

    if lines.is_empty() {
        return Err(Error::NoLines);
    }

    Ok(DocView {
        kind: DocKind::PackingList,
        exporter,
        importer: None,
        lines,
        totals: Totals {
            net_kg: Some(net_kg),
            gross_kg: Some(gross_kg),
            packages: Some(packages),
            amount: None,
        },
        port_of_loading: None,
        incoterm: None,
        freight: None,
        insurance: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn sums_the_cartons() {
        let doc = parse(
            "carton,ncm,pairs,net_kg,gross_kg\n\
             1,64039990,12,9.600,11.840\n\
             2,64039990,10,8.001,9.900\n",
        )
        .unwrap();
        assert_eq!(doc.totals.packages, Some(2));
        assert_eq!(doc.totals.net_kg, Some(dec!(17.601)));
        assert_eq!(doc.totals.gross_kg, Some(dec!(21.740)));
        assert_eq!(doc.lines[1].quantity, dec!(10));
        assert_eq!(doc.exporter, None);
    }

    #[test]
    fn reads_the_exporter_columns_when_present() {
        let doc = parse(
            "carton,ncm,pairs,net_kg,gross_kg,exporter_name,exporter_tax_id\n\
             1,64039990,12,9.600,11.840,CALCADOS EXEMPLO LTDA,99.999.999/0001-91\n",
        )
        .unwrap();
        let exporter = doc.exporter.unwrap();
        assert_eq!(exporter.name, "CALCADOS EXEMPLO LTDA");
        assert_eq!(exporter.tax_id.as_deref(), Some("99999999000191"));
    }

    #[test]
    fn rejects_bad_input() {
        let header = "carton,ncm,pairs,net_kg,gross_kg\n";
        assert!(matches!(parse(header), Err(Error::NoLines)));
        assert!(matches!(parse("carton,ncm\n1,64039990\n"), Err(Error::Csv(_))));
        assert!(matches!(
            parse(&format!("{header}1,64039990,twelve,9.6,11.8\n")),
            Err(Error::InvalidNumber { field: "pairs", .. })
        ));
    }
}
