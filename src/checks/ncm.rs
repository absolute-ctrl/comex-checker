//! NCM list, quantity per NCM and commercial unit per NCM.

use std::collections::{BTreeMap, BTreeSet};

use rust_decimal::Decimal;

use super::{Finding, Severity, differ, present, shown};
use crate::model::DocView;

pub fn check(nfe: &DocView, invoice: &DocView, packing: &DocView) -> Vec<Finding> {
    let docs = [nfe, invoice, packing];
    let quantities = docs.map(|d| (d.kind, quantity_per_ncm(d)));
    let all_ncms: BTreeSet<&str> =
        quantities.iter().flat_map(|(_, sums)| sums.keys().copied()).collect();

    let mut findings = Vec::new();
    for ncm in all_ncms {
        let label = dotted(ncm);

        let listed = quantities.each_ref().map(|(kind, sums)| (*kind, sums.contains_key(ncm)));
        if differ(&listed) {
            let missing: Vec<String> =
                listed.iter().filter(|(_, found)| !found).map(|(k, _)| k.to_string()).collect();
            findings.push(Finding {
                check: "ncm_list",
                severity: Severity::Critical,
                field: format!("NCM {label}"),
                values: listed
                    .map(|(kind, found)| (kind, if found { "listed" } else { "missing" }.into()))
                    .to_vec(),
                message: format!("NCM {label} is missing from: {}.", missing.join(", ")),
            });
        }

        // Documents that lack the NCM were reported above; compare the others.
        let sums: Vec<_> = quantities
            .iter()
            .filter_map(|(kind, sums)| sums.get(ncm).map(|sum| (*kind, *sum)))
            .collect();
        if differ(&sums) {
            findings.push(Finding {
                check: "ncm_quantity",
                severity: Severity::Critical,
                field: format!("quantity for NCM {label}"),
                values: shown(&sums.iter().map(|(k, q)| (*k, q.normalize())).collect::<Vec<_>>()),
                message: format!("The quantity for NCM {label} differs."),
            });
        }

        let units = present(&[nfe, invoice], |d| units_for(d, ncm));
        if differ(&units) {
            findings.push(Finding {
                check: "unit",
                severity: Severity::Critical,
                field: format!("unit for NCM {label}"),
                values: shown(&units),
                message: format!("The commercial unit for NCM {label} differs."),
            });
        }
    }
    findings
}

fn quantity_per_ncm(doc: &DocView) -> BTreeMap<&str, Decimal> {
    let mut sums = BTreeMap::new();
    for line in &doc.lines {
        *sums.entry(line.ncm.as_str()).or_default() += line.quantity;
    }
    sums
}

/// The distinct units used for an NCM, e.g. "PR" or "PR, UN".
/// `None` if the NCM isn't there or one of its lines has no unit.
fn units_for(doc: &DocView, ncm: &str) -> Option<String> {
    let units: Option<BTreeSet<&str>> =
        doc.lines.iter().filter(|l| l.ncm == ncm).map(|l| l.unit.as_deref()).collect();
    units.filter(|u| !u.is_empty()).map(|u| u.into_iter().collect::<Vec<_>>().join(", "))
}

/// `64039990` as `6403.99.90`.
fn dotted(ncm: &str) -> String {
    match (ncm.get(..4), ncm.get(4..6), ncm.get(6..)) {
        (Some(a), Some(b), Some(c)) => format!("{a}.{b}.{c}"),
        _ => ncm.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_docs::{invoice, nfe, packing};
    use super::*;
    use crate::model::DocKind;
    use rust_decimal_macros::dec;

    #[test]
    fn matching_totals_do_not_hide_a_wrong_split() {
        let mut invoice = invoice();
        invoice.lines[0].quantity = dec!(108);
        invoice.lines[1].quantity = dec!(72); // still 180 pairs in total
        let findings = check(&nfe(), &invoice, &packing());
        let fields: Vec<_> = findings.iter().map(|f| f.field.as_str()).collect();
        assert_eq!(fields, ["quantity for NCM 6402.99.90", "quantity for NCM 6403.99.90"]);
        assert!(findings.iter().all(|f| f.severity == Severity::Critical));
    }

    #[test]
    fn one_pair_is_a_finding() {
        let mut packing = packing();
        packing.lines[0].quantity = dec!(59);
        let findings = check(&nfe(), &invoice(), &packing);
        assert_eq!(findings.len(), 1);
        assert_eq!(
            findings[0].values,
            [
                (DocKind::Nfe, "120".into()),
                (DocKind::Invoice, "120".into()),
                (DocKind::PackingList, "119".into()),
            ]
        );
    }

    #[test]
    fn a_dropped_ncm_is_reported_once() {
        let mut packing = packing();
        packing.lines.pop();
        let findings = check(&nfe(), &invoice(), &packing);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].check, "ncm_list");
        assert_eq!(findings[0].message, "NCM 6402.99.90 is missing from: Packing List.");
    }

    #[test]
    fn pairs_are_never_converted_to_units() {
        let mut invoice = invoice();
        invoice.lines[0].unit = Some("UN".into());
        let findings = check(&nfe(), &invoice, &packing());
        assert_eq!(findings.len(), 1);
        assert_eq!((findings[0].check, findings[0].severity), ("unit", Severity::Critical));
    }

    #[test]
    fn a_missing_unit_is_skipped() {
        let mut invoice = invoice();
        invoice.lines[0].unit = None;
        assert_eq!(check(&nfe(), &invoice, &packing()), []);
    }
}
