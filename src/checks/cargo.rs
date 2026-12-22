//! Weights and number of packages.

use rust_decimal::{Decimal, RoundingStrategy};

use super::{Finding, Severity, differ, present, shown};
use crate::model::DocView;

pub fn check(nfe: &DocView, invoice: &DocView, packing: &DocView) -> Vec<Finding> {
    let docs = [nfe, invoice, packing];
    let mut findings = Vec::new();
    findings.extend(weight("net_weight", "net weight", &docs, |d| d.totals.net_kg));
    findings.extend(weight("gross_weight", "gross weight", &docs, |d| d.totals.gross_kg));

    let packages = present(&docs, |d| d.totals.packages);
    if differ(&packages) {
        findings.push(Finding {
            check: "packages",
            severity: Severity::Critical,
            field: "packages".into(),
            values: shown(&packages),
            message: "The number of packages differs.".into(),
        });
    }
    findings
}

fn weight(
    check: &'static str,
    label: &str,
    docs: &[&DocView],
    get: impl Fn(&DocView) -> Option<Decimal>,
) -> Option<Finding> {
    let weights = present(docs, get);
    if !differ(&weights) {
        return None;
    }
    let whole: Vec<_> = weights.iter().map(|(kind, kg)| (*kind, whole_kg(*kg))).collect();
    let (severity, message) = if differ(&whole) {
        (Severity::Critical, format!("The {label} differs."))
    } else {
        (Severity::Advisory, format!("The {label} matches only when rounded to whole kg."))
    };
    Some(Finding {
        check,
        severity,
        field: format!("{label} (kg)"),
        values: shown(&weights),
        message,
    })
}

/// Rounds half up, as people do on paper. `Decimal::round` would turn 132.5 into 132.
fn whole_kg(kg: Decimal) -> Decimal {
    kg.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
}

#[cfg(test)]
mod tests {
    use super::super::test_docs::{invoice, nfe, packing};
    use super::*;
    use rust_decimal_macros::dec;

    fn with_net(invoice_net: Option<Decimal>) -> Vec<(&'static str, Severity)> {
        let mut invoice = invoice();
        invoice.totals.net_kg = invoice_net;
        check(&nfe(), &invoice, &packing()).iter().map(|f| (f.check, f.severity)).collect()
    }

    #[test]
    fn net_weight() {
        // The other two documents say 132.400.
        assert_eq!(with_net(Some(dec!(132.4))), []);
        assert_eq!(with_net(Some(dec!(132.401))), [("net_weight", Severity::Advisory)]);
        assert_eq!(with_net(Some(dec!(132))), [("net_weight", Severity::Advisory)]);
        assert_eq!(with_net(Some(dec!(133))), [("net_weight", Severity::Critical)]);
        assert_eq!(with_net(None), []);
    }

    #[test]
    fn half_a_kilo_rounds_up() {
        assert_eq!(whole_kg(dec!(132.5)), dec!(133));
        assert_eq!(whole_kg(dec!(132.499)), dec!(132));
    }

    #[test]
    fn gross_weight_and_packages() {
        let mut packing = packing();
        packing.totals.gross_kg = Some(dec!(170));
        packing.totals.packages = Some(14);
        let checks: Vec<_> =
            check(&nfe(), &invoice(), &packing).iter().map(|f| (f.check, f.severity)).collect();
        assert_eq!(
            checks,
            [("gross_weight", Severity::Critical), ("packages", Severity::Critical)]
        );
    }

    #[test]
    fn missing_packages_are_skipped() {
        let mut nfe = nfe();
        nfe.totals.packages = None;
        assert_eq!(check(&nfe, &invoice(), &packing()), []);
    }
}
