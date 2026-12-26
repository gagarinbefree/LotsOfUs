//! Public CLI acceptance tests for convergence and reproducible failures.
use std::process::{Command, Output};

/// Capture only the simulator's synthetic counters and event identifiers.
/// Launch the simulator with options `args` and return its captured output or an I/O error.
fn run(args: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_lotsofus-simulator"))
        .args(args)
        .output()
}

/// Compare full traces, including virtual times, for two independent executions.
/// Return success after the assertions or propagate a process I/O error.
#[test]
fn same_seed_replays_the_same_events() -> std::io::Result<()> {
    let args = ["--nodes", "10", "--seed", "42", "--loss", "20", "--trace"];
    let left = run(&args)?;
    assert!(
        left.status.success(),
        "{}",
        String::from_utf8_lossy(&left.stderr)
    );
    let right = run(&args)?;
    assert!(right.status.success());
    assert_eq!(left.stdout, right.stdout);
    let output = String::from_utf8_lossy(&left.stdout);
    for marker in [
        "nodes=10 seed=42 loss=20",
        "event=offline",
        "event=midnight",
        "invitation=checked copies=2 unrelated=refused inventory=unchanged",
        "event=heal",
        "event=lost",
        "event=duplicate",
        "event=reordered",
        "copies=66 missing=0 unexpected=0",
        "result=converged",
    ] {
        assert!(output.contains(marker), "missing {marker}");
    }
    Ok(())
}

/// A permanent partition must yield an error and diagnostic counts rather than false success.
/// Return success after the assertions or propagate a process I/O error.
#[test]
fn permanent_partition_is_detected() -> std::io::Result<()> {
    let result = run(&[
        "--nodes",
        "10",
        "--seed",
        "42",
        "--loss",
        "0",
        "--keep-partition",
    ])?;
    let report = String::from_utf8_lossy(&result.stdout);
    assert_eq!(result.status.code(), Some(1));
    assert!(report.contains("result=diverged"));
    assert!(!report.contains("missing=0 unexpected=0"));
    Ok(())
}

/// No remote records can arrive if every single packet is lost.
/// Return success after the assertions or propagate a process I/O error.
#[test]
fn complete_loss_exhausts_the_budget() -> std::io::Result<()> {
    let result = run(&["--rounds", "2", "--loss", "100"])?;
    let report = String::from_utf8_lossy(&result.stdout);
    assert_eq!(result.status.code(), Some(1));
    assert!(report.contains("round=2 copies=8 missing=58 unexpected=0"));
    assert!(report.contains("result=diverged"));
    Ok(())
}

/// Reject invalid or unbounded workloads before opening temporary archives.
/// Return success after the assertions or propagate a process I/O error.
#[test]
fn invalid_options_fail_fast() -> std::io::Result<()> {
    for args in [
        vec!["--nodes", "0"],
        vec!["--nodes", "1001"],
        vec!["--loss", "101"],
        vec!["--rounds", "0"],
        vec!["--rounds", "65"],
        vec!["--seed"],
        vec!["--other"],
    ] {
        assert_eq!(run(&args)?.status.code(), Some(2));
    }
    Ok(())
}
