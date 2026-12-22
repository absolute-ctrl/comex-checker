//! Checks that read the invoice alone: arithmetic, and incoterm against freight
//! and insurance.

use rust_decimal::{Decimal, RoundingStrategy};

use super::{Finding, Severity};
use crate::model::{DocKind, DocView, Incoterm};

pub fn check(invoice: &DocView) -> Vec<Finding> {
    let mut findings = arithmetic(invoice);
    findings.extend(incoterm(invoice));
    findings
}

fn finding(check: &'static str, field: String, value: String, message: String) -> Finding {
    Finding {
        check,
        severity: Severity::Critical,
        field,
        values: vec![(DocKind::Invoice, value)],
        message,
    }
}

fn arithmetic(invoice: &DocView) -> Vec<Finding> {
    let mut findings = Vec::new();

    for (i, line) in invoice.lines.iter().enumerate() {
        let (Some(price), Some(total)) = (line.unit_price, line.line_total) else {
            continue;
        };
        let product = line.quantity * price;
        if total != product && total != cents(product) {
            findings.push(finding(
                "line_total",
                format!("total of line {}", i + 1),
                total.to_string(),
                format!("{} x {price} is {}, not {total}.", line.quantity, cents(product)),
            ));
        }
    }

    // `sum` over Options gives None as soon as one line has no total.
    let sum: Option<Decimal> = invoice.lines.iter().map(|l| l.line_total).sum();
    if let (Some(sum), Some(amount)) = (sum, invoice.totals.amount)
        && sum != amount
    {
        findings.push(finding(
            "invoice_total",
            "invoice total".into(),
            amount.to_string(),
            format!("The lines add up to {sum}, not {amount}."),
        ));
    }
    findings
}

/// A price with more than two decimals gives fractions of a cent, which no
/// invoice line can show.
fn cents(value: Decimal) -> Decimal {
    value.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
}

/// Whether an incoterm wants a cost shown on the invoice.
#[derive(Clone, Copy, PartialEq)]
enum Expect {
    Yes,
    No,
    Either,
}

/// (freight, insurance) for each incoterm.
fn expected(incoterm: Incoterm) -> (Expect, Expect) {
    use Incoterm::*;
    match incoterm {
        Exw | Fca | Fas | Fob => (Expect::No, Expect::No),
        Cfr | Cpt => (Expect::Yes, Expect::No),
        Cif | Cip => (Expect::Yes, Expect::Yes),
        // The seller carries the risk to destination and may or may not insure it.
        Dap | Dpu | Ddp => (Expect::Yes, Expect::Either),
    }
}

fn incoterm(invoice: &DocView) -> Vec<Finding> {
    // "0.00" on the invoice means there is no such cost.
    let stated = |cost: Option<Decimal>| cost.filter(|c| !c.is_zero());
    let costs = [("freight", stated(invoice.freight)), ("insurance", stated(invoice.insurance))];

    let Some(incoterm) = invoice.incoterm else {
        return costs
            .into_iter()
            .filter_map(|(name, cost)| {
                Some(finding(
                    "incoterm_missing",
                    "incoterm".into(),
                    format!("{name} {}", cost?),
                    format!("The invoice charges {name} but states no incoterm."),
                ))
            })
            .collect();
    };

    let (freight, insurance) = expected(incoterm);
    costs
        .into_iter()
        .zip([freight, insurance])
        .filter_map(|((name, cost), expect)| {
            let (value, message) = match (cost, expect) {
                (Some(cost), Expect::No) => {
                    (cost.to_string(), format!("{incoterm} must not show {name}."))
                }
                (None, Expect::Yes) => ("none".into(), format!("{incoterm} must show {name}.")),
                _ => return None,
            };
            Some(finding("incoterm_costs", format!("{name} under {incoterm}"), value, message))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::test_docs;
    use super::*;
    use rust_decimal_macros::dec;

    fn costs(
        incoterm: Option<Incoterm>,
        freight: Option<Decimal>,
        insurance: Option<Decimal>,
    ) -> Vec<String> {
        let doc = DocView { incoterm, freight, insurance, ..test_docs::invoice() };
        check(&doc).into_iter().map(|f| f.message).collect()
    }

    #[test]
    fn incoterm_against_freight_and_insurance() {
        use Incoterm::*;
        let (f, i) = (Some(dec!(350)), Some(dec!(40)));

        assert_eq!(costs(Some(Fob), None, None), [""; 0]);
        assert_eq!(costs(Some(Fob), Some(dec!(0.00)), None), [""; 0]);
        assert_eq!(
            costs(Some(Fob), f, i),
            ["FOB must not show freight.", "FOB must not show insurance."]
        );
        assert_eq!(costs(Some(Cfr), f, None), [""; 0]);
        assert_eq!(costs(Some(Cfr), None, None), ["CFR must show freight."]);
        assert_eq!(costs(Some(Cfr), f, i), ["CFR must not show insurance."]);
        assert_eq!(costs(Some(Cif), f, i), [""; 0]);
        assert_eq!(costs(Some(Cif), f, None), ["CIF must show insurance."]);
        assert_eq!(costs(Some(Dap), f, None), [""; 0]);
        assert_eq!(costs(Some(Dap), f, i), [""; 0]);
        assert_eq!(costs(None, f, None), ["The invoice charges freight but states no incoterm."]);
        assert_eq!(costs(None, None, None), [""; 0]);
    }

    #[test]
    fn wrong_line_total_and_wrong_invoice_total() {
        let mut doc = test_docs::invoice();
        doc.lines[0].line_total = Some(dec!(2220.01));
        let checks: Vec<_> = check(&doc).iter().map(|f| f.check).collect();
        assert_eq!(checks, ["line_total", "invoice_total"]);
    }

    #[test]
    fn fractions_of_a_cent_round_to_the_cent() {
        let mut doc = test_docs::invoice();
        doc.lines.truncate(1);
        doc.lines[0].quantity = dec!(7);
        doc.lines[0].unit_price = Some(dec!(18.505)); // 129.535
        doc.lines[0].line_total = Some(dec!(129.54));
        doc.totals.amount = Some(dec!(129.54));
        assert_eq!(check(&doc), []);
        doc.lines[0].line_total = Some(dec!(129.53));
        assert_eq!(check(&doc)[0].check, "line_total");
    }

    #[test]
    fn missing_prices_and_totals_are_skipped() {
        let mut doc = test_docs::invoice();
        doc.lines[0].unit_price = None;
        doc.lines[1].line_total = None;
        assert_eq!(check(&doc), []);
    }
}
