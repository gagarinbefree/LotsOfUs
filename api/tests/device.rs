//! Exercise only public account operations with disposable credential names.
use lotsofus_api::v1::{Session, StorageError};

/// Return a distinct test slot for this process without using any production credential.
fn slot() -> String {
    format!("test-{}", std::process::id())
}

/// Pending backups cannot be stored even on unsupported platforms.
#[test]
fn rejects_unconfirmed_device() -> Result<(), StorageError> {
    let device = Session::register("Morgan").map_err(|_| StorageError::StorageUnavailable)?;
    assert_eq!(device.remember(&slot()), Err(StorageError::BackupPending));
    assert!(device.reveal().is_ok());
    Ok(())
}

/// Reject invalid names before opening the operating system store.
#[test]
fn rejects_invalid_slots() {
    for name in ["", "a/b", "one.two", &"a".repeat(49)] {
        assert!(matches!(
            Session::resume(name),
            Err(StorageError::InvalidSlot)
        ));
    }
}

/// Never fall back to an unprotected file when the platform is unavailable.
#[cfg(not(any(windows, target_os = "android")))]
#[test]
fn no_plaintext_fallback() -> Result<(), StorageError> {
    let mut device = Session::register("Casey").map_err(|_| StorageError::StorageUnavailable)?;
    device
        .confirm()
        .map_err(|_| StorageError::StorageUnavailable)?;
    assert!(matches!(
        Session::resume(&slot()),
        Err(StorageError::StorageUnavailable)
    ));
    assert_eq!(
        device.remember(&slot()),
        Err(StorageError::StorageUnavailable)
    );
    assert_eq!(
        device.forget(&slot()),
        Err(StorageError::StorageUnavailable)
    );
    Ok(())
}

/// Reopen the protected device, refuse replacement, then remove only that device.
#[cfg(windows)]
#[test]
fn windows_remember_resume_forget() -> Result<(), StorageError> {
    let slot = slot();
    assert!(Session::resume(&slot)?.is_none());
    let mut created = Session::register("雨").map_err(|_| StorageError::StorageUnavailable)?;
    let restored = Session::restore(
        created
            .reveal()
            .map_err(|_| StorageError::StorageUnavailable)?
            .to_owned(),
    )
    .map_err(|_| StorageError::StorageUnavailable)?;
    let account = created
        .confirm()
        .map_err(|_| StorageError::StorageUnavailable)?;
    let journal = created.journal_id();
    created.remember(&slot)?;
    created.remember(&slot)?;
    drop(created);
    let reopened = Session::resume(&slot)?.ok_or(StorageError::StorageUnavailable)?;
    assert!(reopened.account_id() == account && reopened.journal_id() == journal);
    assert!(reopened.reveal().is_err());
    assert_eq!(restored.remember(&slot), Err(StorageError::DeviceConflict));
    assert_eq!(restored.forget(&slot), Err(StorageError::DeviceConflict));
    reopened.forget(&slot)?;
    assert!(Session::resume(&slot)?.is_none());
    restored.remember(&slot)?;
    restored.forget(&slot)?;
    Ok(())
}
