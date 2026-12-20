//! Exercise public archive ownership without accessing private API fields.
use lotsofus_api::v1::{ArchiveFailure, Session};

/// A pending registration must not acquire a directory. Verify exclusive attachment and release.
#[test]
fn archive_lifetime() -> Result<(), &'static str> {
    let dir = tempfile::tempdir().map_err(|_| "temp")?;
    let root = dir.path().join("archive");
    let mut first = Session::register("A").map_err(|_| "register")?;
    let mut other = Session::register("B").map_err(|_| "register")?;
    assert!(matches!(
        first.open_archive(&root),
        Err(ArchiveFailure::BackupPending)
    ));
    assert!(!root.exists());
    first.confirm().map_err(|_| "backup")?;
    other.confirm().map_err(|_| "backup")?;
    assert!(matches!(
        first.archive_status(),
        Err(ArchiveFailure::NotOpen)
    ));
    let report = first.open_archive(&root).map_err(|_| "open")?;
    assert_eq!(report.indexed, 0);
    assert!(report.tip.is_none());
    assert!(matches!(
        first.open_archive(&root),
        Err(ArchiveFailure::AlreadyOpen)
    ));
    assert!(matches!(
        other.open_archive(&root),
        Err(ArchiveFailure::Busy)
    ));
    assert!(matches!(
        first.import_block(&[0]),
        Err(ArchiveFailure::InvalidBlock)
    ));
    assert!(first.read_block([0; 32], 1).map_err(|_| "read")?.is_none());
    first.close_archive().map_err(|_| "close")?;
    assert!(first.close_archive().is_err());
    other.open_archive(&root).map_err(|_| "reopen")?;
    drop(other);
    first.open_archive(&root).map_err(|_| "lock release")?;
    drop(first);
    Ok(())
}
