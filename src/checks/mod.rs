//! The checks. Each one compares `DocView`s and returns findings; none of them
//! touches a file. The rules are written down in `docs/checks.md`.

mod cargo;
mod country;
mod invoice;
mod ncm;
mod parties;

use crate::model::{DocKind, DocView};

/// Declared most severe first, so sorting puts Critical on top.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Critical,
    Advisory,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    /// Stable identifier, e.g. "ncm_quantity".
    pub check: &'static str,
    pub severity: Severity,
    /// E.g. "quantity for NCM 6403.99.90".
    pub field: String,
    /// What each document says. Documents that don't carry the field are left out.
    pub values: Vec<(DocKind, String)>,
    pub message: String,
}

/// A comparison that could not be made because a document lacks the field.
#[derive(Debug, Clone, PartialEq)]
pub struct Skipped {
    pub field: &'static str,
    pub missing_from: Vec<DocKind>,
}

/// Runs every check and returns the findings, most severe first.
pub fn run_all(nfe: &DocView, invoice: &DocView, packing: &DocView) -> Vec<Finding> {
    let mut findings = parties::check(nfe, invoice, packing);
    findings.extend(ncm::check(nfe, invoice, packing));
    findings.extend(cargo::check(nfe, invoice, packing));
    findings.extend(invoice::check(invoice));
    // The sort is stable: within a severity, the order above is kept.
    findings.sort_by_key(|f| f.severity);
    findings
}

/// Lists the fields a check skipped, so "no mismatches" never hides a blank.
pub fn skipped(nfe: &DocView, invoice: &DocView, packing: &DocView) -> Vec<Skipped> {
    type Carries = fn(&DocView) -> bool;
    let all = [nfe, invoice, packing];
    let two = [nfe, invoice];
    let one = [invoice];
    let fields: [(&'static str, &[&DocView], Carries); 11] = [
        ("exporter name", &two, |d| d.exporter.is_some()),
        ("exporter CNPJ", &two, |d| d.exporter.as_ref().is_some_and(|p| p.tax_id.is_some())),
        ("importer name", &two, |d| d.importer.is_some()),
        ("importer country", &two, |d| d.importer.as_ref().is_some_and(|p| p.country.is_some())),
        ("commercial unit", &two, |d| d.lines.iter().all(|l| l.unit.is_some())),
        ("net weight", &all, |d| d.totals.net_kg.is_some()),
        ("gross weight", &all, |d| d.totals.gross_kg.is_some()),
        ("packages", &all, |d| d.totals.packages.is_some()),
        ("port of loading", &two, |d| d.port_of_loading.is_some()),
        ("invoice prices and totals", &one, |d| {
            d.totals.amount.is_some()
                && d.lines.iter().all(|l| l.unit_price.is_some() && l.line_total.is_some())
        }),
        ("incoterm", &one, |d| d.incoterm.is_some()),
    ];
    fields
        .into_iter()
        .map(|(field, docs, carries)| Skipped {
            field,
            missing_from: docs.iter().filter(|d| !carries(d)).map(|d| d.kind).collect(),
        })
        .filter(|s| !s.missing_from.is_empty())
        .collect()
}

/// Collects a field from the documents that carry it.
fn present<'a, T>(
    docs: &[&'a DocView],
    get: impl Fn(&'a DocView) -> Option<T>,
) -> Vec<(DocKind, T)> {
    docs.iter().filter_map(|d| get(d).map(|value| (d.kind, value))).collect()
}

/// True if any two values differ. Fewer than two values never differ.
fn differ<T: PartialEq>(values: &[(DocKind, T)]) -> bool {
    values.windows(2).any(|pair| pair[0].1 != pair[1].1)
}

/// Turns the collected values into the text a finding shows.
fn shown<T: ToString>(values: &[(DocKind, T)]) -> Vec<(DocKind, String)> {
    values.iter().map(|(kind, value)| (*kind, value.to_string())).collect()
}

/// Hand-built documents that match everywhere. Each test breaks one field.
#[cfg(test)]
mod test_docs {
    use super::*;
    use crate::model::{Incoterm, Line, Party, Totals};
    use rust_decimal::Decimal;
    use rust_decimal_macros::dec;

    fn line(ncm: &str, unit: Option<&str>, quantity: Decimal) -> Line {
        Line {
            ncm: ncm.into(),
            unit: unit.map(Into::into),
            quantity,
            unit_price: None,
            line_total: None,
        }
    }

    pub fn nfe() -> DocView {
        DocView {
            kind: DocKind::Nfe,
            exporter: Some(Party {
                name: "CALCADOS EXEMPLO LTDA".into(),
                tax_id: Some("99999999000191".into()),
                country: None,
            }),
            importer: Some(Party {
                name: "SAMPLE FOOTWEAR IMPORTS LLC".into(),
                tax_id: None,
                country: Some("ESTADOS UNIDOS".into()),
            }),
            lines: vec![
                line("64039990", Some("PR"), dec!(120)),
                line("64029990", Some("PR"), dec!(60)),
            ],
            totals: Totals {
                net_kg: Some(dec!(132.400)),
                gross_kg: Some(dec!(164.150)),
                packages: Some(15),
                amount: None,
            },
            port_of_loading: Some("RIO GRANDE".into()),
            incoterm: None,
            freight: None,
            insurance: None,
        }
    }

    pub fn invoice() -> DocView {
        let mut doc = nfe();
        doc.kind = DocKind::Invoice;
        doc.importer.as_mut().unwrap().country = Some("United States".into());
        doc.lines[0].unit_price = Some(dec!(18.50));
        doc.lines[0].line_total = Some(dec!(2220.00));
        doc.lines[1].unit_price = Some(dec!(11.25));
        doc.lines[1].line_total = Some(dec!(675.00));
        doc.totals.amount = Some(dec!(2895.00));
        doc.incoterm = Some(Incoterm::Fob);
        doc
    }

    pub fn packing() -> DocView {
        DocView {
            kind: DocKind::PackingList,
            exporter: None,
            importer: None,
            lines: vec![
                line("64039990", None, dec!(60)),
                line("64039990", None, dec!(60)),
                line("64029990", None, dec!(60)),
            ],
            port_of_loading: None,
            ..nfe()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_docs::{invoice, nfe, packing};
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn matching_documents_give_no_findings() {
        assert_eq!(run_all(&nfe(), &invoice(), &packing()), []);
        assert_eq!(skipped(&nfe(), &invoice(), &packing()), []);
    }

    #[test]
    fn critical_findings_come_first() {
        let mut invoice = invoice();
        invoice.exporter.as_mut().unwrap().name = "Calcados Exemplo Ltda".into(); // Advisory
        invoice.freight = Some(dec!(350)); // Critical
        let findings = run_all(&nfe(), &invoice, &packing());
        let severities: Vec<_> = findings.iter().map(|f| f.severity).collect();
        assert_eq!(severities, [Severity::Critical, Severity::Advisory]);
    }

    #[test]
    fn a_missing_field_is_skipped_and_reported_as_such() {
        let mut nfe = nfe();
        nfe.totals.net_kg = None;
        assert_eq!(run_all(&nfe, &invoice(), &packing()), []);
        assert_eq!(
            skipped(&nfe, &invoice(), &packing()),
            [Skipped { field: "net weight", missing_from: vec![DocKind::Nfe] }]
        );
    }
}
