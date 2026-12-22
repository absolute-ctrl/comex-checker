//! Runs the library on whole shipments: each fixture gives exactly its planted findings.

use std::path::Path;

use comex_check::checks::{Severity, run_all, skipped};
use comex_check::cnpj;
use comex_check::model::DocView;
use comex_check::parse;

fn load(case: &str) -> [DocView; 3] {
    let dir = Path::new("tests/fixtures").join(case);
    let read = |file: &str| parse::read_text(&dir.join(file)).unwrap();
    [
        parse::nfe::parse(&read("nfe.xml")).unwrap(),
        parse::invoice::parse(&read("invoice.json")).unwrap(),
        parse::packing::parse(&read("packing.csv")).unwrap(),
    ]
}

fn assert_findings(case: &str, expected: &[(Severity, &str, &str)]) {
    let [nfe, invoice, packing] = load(case);
    let findings = run_all(&nfe, &invoice, &packing);
    let found: Vec<_> = findings.iter().map(|f| (f.severity, f.check, f.field.as_str())).collect();
    assert_eq!(found, expected, "fixture {case}");
}

#[test]
fn ok_matches_and_compares_every_field() {
    assert_findings("ok", &[]);
    let [nfe, invoice, packing] = load("ok");
    assert_eq!(skipped(&nfe, &invoice, &packing), []);
}

#[test]
fn ncm_split() {
    assert_findings(
        "ncm_split",
        &[
            (Severity::Critical, "ncm_quantity", "quantity for NCM 6402.99.90"),
            (Severity::Critical, "ncm_quantity", "quantity for NCM 6403.99.90"),
        ],
    );
}

#[test]
fn weight_rounding() {
    assert_findings(
        "weight_rounding",
        &[
            (Severity::Advisory, "net_weight", "net weight (kg)"),
            (Severity::Advisory, "gross_weight", "gross weight (kg)"),
        ],
    );
}

#[test]
fn freight_on_fob() {
    assert_findings(
        "freight_on_fob",
        &[(Severity::Critical, "incoterm_costs", "freight under FOB")],
    );
}

#[test]
fn fixture_cnpj_has_valid_check_digits() {
    let [nfe, ..] = load("ok");
    assert!(cnpj::is_valid(&nfe.exporter.unwrap().tax_id.unwrap()));
}
