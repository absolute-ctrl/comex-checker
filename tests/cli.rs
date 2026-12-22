//! Runs the real binary: exit codes, report text and history.

use std::path::PathBuf;

use assert_cmd::Command;
use predicates::prelude::*;
use predicates::str::{contains, is_empty};

fn comex_check() -> Command {
    Command::cargo_bin("comex-check").unwrap()
}

fn check(case: &str) -> Command {
    let mut command = comex_check();
    command.arg("check");
    for (flag, file) in
        [("--nfe", "nfe.xml"), ("--invoice", "invoice.json"), ("--packing", "packing.csv")]
    {
        command.args([flag, &format!("tests/fixtures/{case}/{file}")]);
    }
    command
}

/// A history path of its own for each test, removed if left from an earlier run.
fn temp_db(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_file(&path);
    path
}

#[test]
fn exit_0_when_everything_matches() {
    check("ok").assert().code(0).stdout("No mismatches.\n").stderr(is_empty());
}

#[test]
fn exit_1_on_a_mismatch_and_the_table_shows_it() {
    check("ncm_split").assert().code(1).stdout(
        contains("Critical (2)")
            .and(contains("quantity for NCM 6403.99.90"))
            .and(contains("2 critical, 0 advisory."))
            .and(contains("Advisory (").not()),
    );
}

#[test]
fn an_advisory_alone_also_exits_1() {
    check("weight_rounding").assert().code(1).stdout(contains("0 critical, 2 advisory."));
}

#[test]
fn exit_2_names_the_file_that_could_not_be_read() {
    let good = "tests/fixtures/ok/";
    let run = |nfe: &str| {
        comex_check()
            .args(["check", "--nfe", nfe])
            .args(["--invoice", &format!("{good}invoice.json")])
            .args(["--packing", &format!("{good}packing.csv")])
            .assert()
    };
    run("missing.xml").code(2).stdout(is_empty()).stderr(contains("missing.xml: could not read"));
    // A JSON file where the XML should be.
    run("tests/fixtures/ok/invoice.json").code(2).stderr(contains("invoice.json: invalid XML"));
}

#[test]
fn json_output_is_valid_json() {
    let output = check("freight_on_fob").args(["--format", "json"]).assert().code(1);
    let json: serde_json::Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
    assert_eq!(json["critical"], 1);
    assert_eq!(json["findings"][0]["check"], "incoterm_costs");
}

#[test]
fn saved_checks_show_up_in_history() {
    let db = temp_db("history.db");
    check("ok").arg("--save").arg("--db").arg(&db).assert().code(0);
    check("freight_on_fob").arg("--save").arg("--db").arg(&db).assert().code(1);

    let history = || {
        let mut command = comex_check();
        command.arg("history").arg("--db").arg(&db);
        command
    };
    history()
        .assert()
        .code(0)
        .stdout(contains("ok/invoice.json").and(contains("freight_on_fob/invoice.json")));
    history().arg("2").assert().code(0).stdout(contains("FOB must not show freight."));
    history().arg("9").assert().code(2).stderr(contains("no check 9"));
}

#[test]
fn history_without_a_file_does_not_create_one() {
    let db = temp_db("absent.db");
    comex_check().arg("history").arg("--db").arg(&db).assert().code(2);
    assert!(!db.exists());
}
