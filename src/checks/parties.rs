//! Exporter, importer and port of loading.

use super::{Finding, Severity, country, differ, present, shown};
use crate::model::DocView;

pub fn check(nfe: &DocView, invoice: &DocView, packing: &DocView) -> Vec<Finding> {
    let mut findings = Vec::new();

    let names = present(&[nfe, invoice, packing], |d| d.exporter.as_ref().map(|p| p.name.as_str()));
    if differ(&names) {
        let folded: Vec<_> = names.iter().map(|(kind, name)| (*kind, fold(name))).collect();
        let (severity, message) = if differ(&folded) {
            (Severity::Critical, "The exporter's name differs.")
        } else {
            (Severity::Advisory, "The exporter's name differs in case or spacing only.")
        };
        findings.push(Finding {
            check: "exporter_name",
            severity,
            field: "exporter name".into(),
            values: shown(&names),
            message: message.into(),
        });
    }

    let tax_ids =
        present(&[nfe, invoice, packing], |d| d.exporter.as_ref().and_then(|p| p.tax_id.as_ref()));
    if differ(&tax_ids) {
        findings.push(Finding {
            check: "exporter_cnpj",
            severity: Severity::Critical,
            field: "exporter CNPJ".into(),
            values: shown(&tax_ids),
            message: "The exporter's CNPJ differs.".into(),
        });
    }

    let names = present(&[nfe, invoice], |d| d.importer.as_ref().map(|p| p.name.as_str()));
    if differ(&names) {
        findings.push(Finding {
            check: "importer_name",
            severity: Severity::Critical,
            field: "importer name".into(),
            values: shown(&names),
            message: "The importer's name differs.".into(),
        });
    }

    let countries =
        present(&[nfe, invoice], |d| d.importer.as_ref().and_then(|p| p.country.as_deref()));
    if let [(_, a), (_, b)] = countries[..]
        && !country::same(a, b)
    {
        findings.push(Finding {
            check: "importer_country",
            severity: Severity::Critical,
            field: "importer country".into(),
            values: shown(&countries),
            message: "The importer's country differs.".into(),
        });
    }

    let ports = present(&[nfe, invoice], |d| d.port_of_loading.as_deref());
    if differ(&ports) {
        findings.push(Finding {
            check: "port_of_loading",
            severity: Severity::Advisory,
            field: "port of loading".into(),
            values: shown(&ports),
            message: "The port of loading differs.".into(),
        });
    }

    findings
}

/// Uppercases and collapses runs of spaces, to spot case or spacing differences.
fn fold(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::super::test_docs::{invoice, nfe, packing};
    use super::*;
    use crate::model::Party;

    /// Runs the check with one change to the invoice; returns (check, severity) pairs.
    fn with_invoice(change: impl Fn(&mut DocView)) -> Vec<(&'static str, Severity)> {
        let mut invoice = invoice();
        change(&mut invoice);
        check(&nfe(), &invoice, &packing()).iter().map(|f| (f.check, f.severity)).collect()
    }

    #[test]
    fn exporter_name() {
        let rename = |name: &'static str| {
            with_invoice(move |d| d.exporter.as_mut().unwrap().name = name.into())
        };
        assert_eq!(rename("CALCADOS SAMPLE LTDA"), [("exporter_name", Severity::Critical)]);
        assert_eq!(rename("Calcados  Exemplo Ltda"), [("exporter_name", Severity::Advisory)]);
    }

    #[test]
    fn exporter_cnpj() {
        let found =
            with_invoice(|d| d.exporter.as_mut().unwrap().tax_id = Some("99999999000272".into()));
        assert_eq!(found, [("exporter_cnpj", Severity::Critical)]);
    }

    #[test]
    fn exporter_on_the_packing_list_is_compared_when_present() {
        let mut packing = packing();
        packing.exporter =
            Some(Party { name: "OUTRO EXEMPLO SA".into(), tax_id: None, country: None });
        let findings = check(&nfe(), &invoice(), &packing);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].values.len(), 3);
    }

    #[test]
    fn importer_name_and_country() {
        assert_eq!(
            with_invoice(|d| d.importer.as_mut().unwrap().name = "SAMPLE SHOES INC".into()),
            [("importer_name", Severity::Critical)]
        );
        assert_eq!(
            with_invoice(|d| d.importer.as_mut().unwrap().country = Some("Canada".into())),
            [("importer_country", Severity::Critical)]
        );
    }

    #[test]
    fn port_of_loading() {
        assert_eq!(
            with_invoice(|d| d.port_of_loading = Some("SANTOS".into())),
            [("port_of_loading", Severity::Advisory)]
        );
    }

    #[test]
    fn missing_fields_are_skipped() {
        let found = with_invoice(|d| {
            d.exporter = None;
            d.importer = None;
            d.port_of_loading = None;
        });
        assert_eq!(found, []);
    }
}
