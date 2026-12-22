//! The command line: reads arguments, calls the library, sets the exit code.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use comex_check::history::History;
use comex_check::model::DocView;
use comex_check::report::Report;
use comex_check::{checks, error, parse};

/// Cross-check the NF-e, Commercial Invoice and Packing List of an export shipment.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Compare the three documents of one shipment.
    ///
    /// Exits with 0 if everything matches, 1 if there is any finding, 2 on error.
    Check {
        /// NF-e, XML
        #[arg(long, value_name = "FILE")]
        nfe: PathBuf,
        /// Commercial Invoice, JSON
        #[arg(long, value_name = "FILE")]
        invoice: PathBuf,
        /// Packing List, CSV
        #[arg(long, value_name = "FILE")]
        packing: PathBuf,
        #[arg(long, value_enum, default_value_t = Format::Table)]
        format: Format,
        /// Store the result in the history file
        #[arg(long)]
        save: bool,
        /// History file
        #[arg(long, value_name = "FILE", default_value = DEFAULT_DB)]
        db: PathBuf,
    },
    /// List saved checks, or show the findings of one of them.
    History {
        /// Number of the check to show
        id: Option<i64>,
        /// History file
        #[arg(long, value_name = "FILE", default_value = DEFAULT_DB)]
        db: PathBuf,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Table,
    Json,
}

const DEFAULT_DB: &str = "comex-check.db";

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(e) => {
            // {:#} prints the whole chain: "file: invalid JSON: expected ..."
            eprintln!("error: {e:#}");
            ExitCode::from(2)
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode> {
    let mut out = io::stdout().lock();
    match cli.command {
        Command::Check { nfe, invoice, packing, format, save, db } => {
            let nfe_doc = load(&nfe, parse::nfe::parse)?;
            let invoice_doc = load(&invoice, parse::invoice::parse)?;
            let packing_doc = load(&packing, parse::packing::parse)?;

            let report = Report {
                findings: checks::run_all(&nfe_doc, &invoice_doc, &packing_doc),
                skipped: checks::skipped(&nfe_doc, &invoice_doc, &packing_doc),
            };
            match format {
                Format::Table => writeln!(out, "{report}")?,
                Format::Json => writeln!(out, "{:#}", report.to_json())?,
            }

            if save {
                let id = History::open(&db)
                    .and_then(|mut h| h.save(&nfe, &invoice, &packing, &report.findings))
                    .with_context(|| db.display().to_string())?;
                // On stderr, so it never mixes with the JSON.
                eprintln!("Saved as check {id} in {}", db.display());
            }

            Ok(if report.findings.is_empty() { ExitCode::SUCCESS } else { ExitCode::from(1) })
        }
        Command::History { id, db } => {
            // Opening would create an empty file, so look first.
            if !db.exists() {
                bail!("{}: no saved checks here, run `check --save` first", db.display());
            }
            let history = History::open(&db).with_context(|| db.display().to_string())?;
            match id {
                Some(id) => {
                    let Some(findings) = history.findings(id)? else {
                        bail!("there is no check {id} in {}", db.display());
                    };
                    if findings.is_empty() {
                        writeln!(out, "No mismatches.")?;
                    }
                    for f in findings {
                        writeln!(out, "{}  {}: {}", f.severity, f.field, f.message)?;
                    }
                }
                None => {
                    writeln!(
                        out,
                        "{:>5}  {:<19}  {:>8}  {:>8}  Invoice",
                        "Check", "When (UTC)", "Critical", "Advisory"
                    )?;
                    for r in history.runs()? {
                        writeln!(
                            out,
                            "{:>5}  {:<19}  {:>8}  {:>8}  {}",
                            r.id, r.checked_at, r.critical, r.advisory, r.invoice_file
                        )?;
                    }
                }
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// Reads and parses one file, naming the file in any error.
fn load(path: &Path, parse: fn(&str) -> error::Result<DocView>) -> Result<DocView> {
    parse::read_text(path).and_then(|text| parse(&text)).with_context(|| path.display().to_string())
}
