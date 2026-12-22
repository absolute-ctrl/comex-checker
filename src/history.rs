//! Past checks, kept in a local SQLite file.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};

use crate::checks::Finding;
use crate::error::Result;

const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS runs (
        id           INTEGER PRIMARY KEY,
        checked_at   TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,  -- UTC
        nfe_file     TEXT NOT NULL,
        invoice_file TEXT NOT NULL,
        packing_file TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS findings (
        id       INTEGER PRIMARY KEY,
        run_id   INTEGER NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
        check_id TEXT NOT NULL,
        severity TEXT NOT NULL CHECK (severity IN ('Critical', 'Advisory')),
        field    TEXT NOT NULL,
        message  TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS findings_by_run ON findings(run_id);
";

#[derive(Debug, PartialEq)]
pub struct Run {
    pub id: i64,
    pub checked_at: String,
    pub invoice_file: String,
    pub critical: u32,
    pub advisory: u32,
}

#[derive(Debug, PartialEq)]
pub struct SavedFinding {
    pub severity: String,
    pub field: String,
    pub message: String,
}

pub struct History {
    db: Connection,
}

impl History {
    /// Opens the history file, creating it on first use.
    pub fn open(path: &Path) -> Result<Self> {
        Self::with(Connection::open(path)?)
    }

    fn with(db: Connection) -> Result<Self> {
        db.execute_batch(SCHEMA)?;
        Ok(History { db })
    }

    /// Stores a run and its findings, all or nothing. Returns the run's id.
    pub fn save(
        &mut self,
        nfe: &Path,
        invoice: &Path,
        packing: &Path,
        findings: &[Finding],
    ) -> Result<i64> {
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT INTO runs (nfe_file, invoice_file, packing_file) VALUES (?1, ?2, ?3)",
            [nfe, invoice, packing].map(|p| p.display().to_string()),
        )?;
        let run_id = tx.last_insert_rowid();
        for f in findings {
            tx.execute(
                "INSERT INTO findings (run_id, check_id, severity, field, message)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![run_id, f.check, f.severity.to_string(), f.field, f.message],
            )?;
        }
        tx.commit()?;
        Ok(run_id)
    }

    /// Every saved run, newest first.
    pub fn runs(&self) -> Result<Vec<Run>> {
        // LEFT JOIN keeps the runs that had no findings.
        let mut statement = self.db.prepare(
            "SELECT r.id, r.checked_at, r.invoice_file,
                    COUNT(CASE WHEN f.severity = 'Critical' THEN 1 END),
                    COUNT(CASE WHEN f.severity = 'Advisory' THEN 1 END)
             FROM runs r
             LEFT JOIN findings f ON f.run_id = r.id
             GROUP BY r.id
             ORDER BY r.id DESC",
        )?;
        let runs = statement.query_map([], |row| {
            Ok(Run {
                id: row.get(0)?,
                checked_at: row.get(1)?,
                invoice_file: row.get(2)?,
                critical: row.get(3)?,
                advisory: row.get(4)?,
            })
        })?;
        Ok(runs.collect::<rusqlite::Result<_>>()?)
    }

    /// The findings of one run, or `None` if there is no such run.
    pub fn findings(&self, run_id: i64) -> Result<Option<Vec<SavedFinding>>> {
        let found = self
            .db
            .query_row("SELECT 1 FROM runs WHERE id = ?1", [run_id], |_| Ok(()))
            .optional()?;
        if found.is_none() {
            return Ok(None);
        }
        let mut statement = self.db.prepare(
            "SELECT severity, field, message FROM findings WHERE run_id = ?1 ORDER BY id",
        )?;
        let findings = statement.query_map([run_id], |row| {
            Ok(SavedFinding { severity: row.get(0)?, field: row.get(1)?, message: row.get(2)? })
        })?;
        Ok(Some(findings.collect::<rusqlite::Result<_>>()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Severity;

    fn finding(severity: Severity) -> Finding {
        Finding {
            check: "packages",
            severity,
            field: "packages".into(),
            values: vec![],
            message: "The number of packages differs.".into(),
        }
    }

    #[test]
    fn saves_and_lists_runs_newest_first() {
        let mut history = History::with(Connection::open_in_memory().unwrap()).unwrap();
        let [nfe, invoice, packing] = ["n.xml", "i.json", "p.csv"].map(Path::new);
        let clean = history.save(nfe, invoice, packing, &[]).unwrap();
        let failed = history
            .save(
                nfe,
                invoice,
                packing,
                &[
                    finding(Severity::Critical),
                    finding(Severity::Critical),
                    finding(Severity::Advisory),
                ],
            )
            .unwrap();

        let runs = history.runs().unwrap();
        let summary: Vec<_> = runs.iter().map(|r| (r.id, r.critical, r.advisory)).collect();
        assert_eq!(summary, [(failed, 2, 1), (clean, 0, 0)]);
        assert_eq!(runs[0].invoice_file, "i.json");

        assert_eq!(history.findings(failed).unwrap().unwrap().len(), 3);
        assert_eq!(history.findings(clean).unwrap(), Some(vec![]));
        assert_eq!(history.findings(99).unwrap(), None);
    }
}
