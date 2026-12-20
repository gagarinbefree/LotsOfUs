//! Local policy changes must never alter another replica.
use lotsofus_api::v1::{HistoryError as E, Session};

/// Check strict parsing, explicit cleanup, saved preferences and worker shutdown
/// on failure. Return only constant diagnostics, never a private path.
#[test]
fn local_history() -> Result<(), E> {
    let dir = tempfile::tempdir().map_err(|_| E::Unavailable)?;
    let mut device = Session::register("A").map_err(|_| E::Unavailable)?;
    device.confirm().map_err(|_| E::Unavailable)?;
    assert_eq!(device.history(), Err(E::Closed));
    assert_eq!(device.maintain_history(), Err(E::Closed));
    device
        .open_archive(dir.path())
        .map_err(|_| E::Unavailable)?;
    assert_eq!(device.history()?, "all");
    assert_eq!(device.maintain_history()?.removed, 0);
    for value in ["0", "01", "4294967296", "", "+7"] {
        assert_eq!(device.set_history(value), Err(E::InvalidDays));
    }
    device
        .import_block(include_bytes!("../../interop/sample.bin"))
        .map_err(|_| E::Unavailable)?;
    let report = device.set_history("1")?;
    assert_eq!((report.removed, report.preserved), (1, 0));
    device.close_archive().map_err(|_| E::Unavailable)?;
    device
        .open_archive(dir.path())
        .map_err(|_| E::Unavailable)?;
    assert_eq!(device.history()?, "1");
    assert_eq!(device.maintain_history()?.removed, 0);
    assert_eq!(device.set_history("all")?.days, "all");
    let broken = tempfile::tempdir().map_err(|_| E::Unavailable)?;
    device.close_archive().map_err(|_| E::Unavailable)?;
    device
        .open_archive(broken.path())
        .map_err(|_| E::Unavailable)?;
    device.start_network(None).map_err(|_| E::Unavailable)?;
    std::fs::create_dir(broken.path().join("history-days")).map_err(|_| E::Unavailable)?;
    assert_eq!(device.set_history("7"), Err(E::Unavailable));
    assert_eq!(device.history(), Err(E::Closed));
    Ok(())
}
