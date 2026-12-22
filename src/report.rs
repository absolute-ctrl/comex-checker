//! Prints the findings as a terminal table or as JSON.

use std::fmt;

use comfy_table::{ContentArrangement, Table, presets::UTF8_FULL_CONDENSED};
use serde_json::{Value, json};

use crate::checks::{Finding, Severity, Skipped};
use crate::model::DocKind;

pub struct Report {
    pub findings: Vec<Finding>,
    pub skipped: Vec<Skipped>,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Severity::Critical => "Critical",
            Severity::Advisory => "Advisory",
        })
    }
}

impl Report {
    pub fn count(&self, severity: Severity) -> usize {
        self.findings.iter().filter(|f| f.severity == severity).count()
    }

    pub fn to_json(&self) -> Value {
        let findings: Vec<Value> = self
            .findings
            .iter()
            .map(|f| {
                json!({
                    "check": f.check,
                    "severity": f.severity.to_string().to_lowercase(),
                    "field": f.field,
                    "values": f.values.iter()
                        .map(|(kind, value)| json!({ "document": key(*kind), "value": value }))
                        .collect::<Vec<_>>(),
                    "message": f.message,
                })
            })
            .collect();
        let skipped: Vec<Value> = self
            .skipped
            .iter()
            .map(|s| {
                let missing: Vec<_> = s.missing_from.iter().map(|k| key(*k)).collect();
                json!({ "field": s.field, "missing_from": missing })
            })
            .collect();
        json!({
            "critical": self.count(Severity::Critical),
            "advisory": self.count(Severity::Advisory),
            "findings": findings,
            "not_compared": skipped,
        })
    }
}

fn key(kind: DocKind) -> &'static str {
    match kind {
        DocKind::Nfe => "nfe",
        DocKind::Invoice => "invoice",
        DocKind::PackingList => "packing_list",
    }
}

/// The terminal report: one table per severity, then what was not compared.
impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for severity in [Severity::Critical, Severity::Advisory] {
            let count = self.count(severity);
            if count == 0 {
                continue;
            }
            writeln!(f, "{severity} ({count})")?;
            let findings = self.findings.iter().filter(|f| f.severity == severity);
            writeln!(f, "{}\n", table(findings))?;
        }

        if !self.skipped.is_empty() {
            writeln!(f, "Not compared")?;
            for s in &self.skipped {
                let missing: Vec<_> = s.missing_from.iter().map(|k| k.to_string()).collect();
                writeln!(f, "  {}: not stated on {}", s.field, missing.join(", "))?;
            }
            writeln!(f)?;
        }

        match (self.findings.len(), self.skipped.is_empty()) {
            (0, true) => write!(f, "No mismatches."),
            (0, false) => write!(f, "No mismatches in the fields that could be compared."),
            _ => write!(
                f,
                "{} critical, {} advisory.",
                self.count(Severity::Critical),
                self.count(Severity::Advisory)
            ),
        }
    }
}

fn table<'a>(findings: impl Iterator<Item = &'a Finding>) -> Table {
    let mut table = Table::new();
    table
        .load_style(UTF8_FULL_CONDENSED)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_header(["Field", "NF-e", "Invoice", "Packing List", "What is wrong"]);
    for finding in findings {
        let cell = |kind: DocKind| {
            finding.values.iter().find(|(k, _)| *k == kind).map_or("—", |(_, v)| v.as_str())
        };
        table.add_row([
            finding.field.as_str(),
            cell(DocKind::Nfe),
            cell(DocKind::Invoice),
            cell(DocKind::PackingList),
            finding.message.as_str(),
        ]);
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report() -> Report {
        Report {
            findings: vec![Finding {
                check: "packages",
                severity: Severity::Critical,
                field: "packages".into(),
                values: vec![(DocKind::Nfe, "15".into()), (DocKind::Invoice, "14".into())],
                message: "The number of packages differs.".into(),
            }],
            skipped: vec![Skipped {
                field: "port of loading",
                missing_from: vec![DocKind::Invoice],
            }],
        }
    }

    #[test]
    fn terminal_report() {
        let text = report().to_string();
        assert!(text.starts_with("Critical (1)\n"));
        assert!(!text.contains("Advisory ("));
        assert!(text.contains("port of loading: not stated on Invoice"));
        assert!(text.ends_with("1 critical, 0 advisory."));
    }

    #[test]
    fn a_clean_report_says_when_something_was_not_compared() {
        let mut report = report();
        report.findings.clear();
        assert!(report.to_string().ends_with("in the fields that could be compared."));
        report.skipped.clear();
        assert_eq!(report.to_string(), "No mismatches.");
    }

    #[test]
    fn json_report() {
        let json = report().to_json();
        assert_eq!(json["critical"], 1);
        assert_eq!(json["findings"][0]["severity"], "critical");
        assert_eq!(json["findings"][0]["values"][1]["document"], "invoice");
        assert_eq!(json["not_compared"][0]["missing_from"][0], "invoice");
    }
}
