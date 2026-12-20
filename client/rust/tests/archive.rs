//! Exercise the public archive adapter without importing engine code.
use lotsofus_bridge::api::enroll;

/// Check pending backup rejection, empty status, invalid reads and close semantics.
/// Return fixed failures only. Never open the production application directory.
#[test]
fn archive_access() -> Result<(), &'static str> {
    let dir = tempfile::tempdir().map_err(|_| "temporary directory")?;
    let root = dir.path().to_str().ok_or("path")?.to_owned();
    let mut device = enroll("Robin".into()).ok_or("register")?;
    assert!(device.open_archive(root.clone()).is_err());
    device.confirm().ok_or("confirm")?;
    let view = device.open_archive(root).map_err(|_| "open")?;
    assert_eq!(view.chain, "empty");
    assert_eq!(view.indexed, "0");
    assert!(view.tip_number.is_none());
    assert!(device.archive_status().is_ok());
    assert!(
        device
            .read_block(vec![0; 32], "1".into())
            .map_err(|_| "absent")?
            .is_none()
    );
    assert!(device.read_block(vec![], "1".into()).is_err());
    assert!(device.import_block(vec![0; 10]).is_err());
    device.close_archive().map_err(|_| "close")?;
    assert!(device.archive_status().is_err());
    Ok(())
}
