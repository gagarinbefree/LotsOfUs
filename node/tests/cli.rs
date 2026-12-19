//! Command-line behavior across separate processes.
use std::process::Command;

/// Read the version without opening an archive.
/// Return success after the assertions or propagate a process I/O error.
#[test]
fn reports_version_without_opening_a_network_connection() -> std::io::Result<()> {
    let result = Command::new(env!("CARGO_BIN_EXE_lotsofus-node"))
        .arg("--version")
        .output()?;
    assert!(result.status.success());
    assert_eq!(
        String::from_utf8_lossy(&result.stdout).trim(),
        concat!("lotsofus-node ", env!("CARGO_PKG_VERSION"))
    );
    Ok(())
}

/// Keep the in-memory smoke test independent of persistent state.
/// Return success after the assertions or propagate a process I/O error.
#[test]
fn exercises_the_archive_without_writing_files() -> std::io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_lotsofus-node"))
        .arg("--self-test")
        .output()?;
    assert!(output.status.success());
    assert_eq!(output.stdout, b"memory archive: ok\n");
    Ok(())
}

/// Return a failure status for unsupported arguments.
/// Return success after the assertions or propagate a process I/O error.
#[test]
fn rejects_unknown_options() -> std::io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_lotsofus-node"))
        .arg("--unknown")
        .output()?;
    assert!(!output.status.success());
    Ok(())
}

/// Avoid disclosing secret material in diagnostic output.
/// Return success after the assertions or propagate a process I/O error.
#[test]
fn recovery_check_does_not_log_secrets() -> std::io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_lotsofus-node"))
        .arg("--recovery-check")
        .output()?;
    assert!(output.status.success());
    assert!(output.stdout == b"offline recovery: ok\n");
    assert!(output.stderr.is_empty());
    Ok(())
}

/// List the same offline commands on implicit and explicit help.
/// Return success after the assertions or propagate a process I/O error.
#[test]
fn no_arguments_and_help_describe_offline_commands() -> std::io::Result<()> {
    for args in [vec![], vec!["--help"]] {
        let result = Command::new(env!("CARGO_BIN_EXE_lotsofus-node"))
            .args(args)
            .output()?;
        assert!(result.status.success());
        assert!(String::from_utf8_lossy(&result.stdout).contains("--recovery-check"));
    }
    Ok(())
}

/// Exercise three separate processes to prove persistent storage and idempotent imports.
/// Return success after the assertions or propagate a process I/O error.
#[test]
fn offline_archive_commands() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    let block = dir.path().join("input.bin");
    let (mut device, _) = lotsofus_core::Device::register("test").map_err(std::io::Error::other)?;
    let bytes = device
        .send(&device.contact(), 1, b"example")
        .map_err(std::io::Error::other)?;
    std::fs::write(&block, bytes)?;
    for expected in ["stored", "duplicate"] {
        let result = Command::new(env!("CARGO_BIN_EXE_lotsofus-node"))
            .arg("--import-block")
            .arg(dir.path())
            .arg(&block)
            .output()?;
        assert!(result.status.success());
        assert_eq!(String::from_utf8_lossy(&result.stdout).trim(), expected);
    }
    let result = Command::new(env!("CARGO_BIN_EXE_lotsofus-node"))
        .arg("--archive-check")
        .arg(dir.path())
        .output()?;
    assert!(result.status.success());
    assert!(String::from_utf8_lossy(&result.stdout).contains("indexed=1"));
    std::fs::write(&block, b"bad data")?;
    let result = Command::new(env!("CARGO_BIN_EXE_lotsofus-node"))
        .arg("--import-block")
        .arg(dir.path())
        .arg(&block)
        .output()?;
    assert!(!result.status.success());
    Ok(())
}
