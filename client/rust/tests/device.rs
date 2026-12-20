//! Test credential lifecycle through the typed adapter only.
use lotsofus_bridge::api::{enroll, resume_device};

/// Reject malformed slot names and pending backups without accessing user credentials.
#[test]
fn rejects_unsafe_requests() -> Result<(), &'static str> {
    let device = enroll("test".to_owned()).ok_or("register")?;
    assert!(resume_device("../".to_owned()).is_err());
    assert!(!device.remember_device("pending".to_owned()));
    Ok(())
}

/// Verify a round trip through a disposable protected Windows credential.
#[test]
#[cfg(windows)]
fn keeps_journal_on_restart() -> Result<(), &'static str> {
    let slot = format!("bridge-test-{}", std::process::id());
    let mut device = enroll("test".to_owned()).ok_or("register")?;
    let id = device.confirm().ok_or("confirm")?;
    let journal = device.journal_id();
    assert!(device.remember_device(slot.clone()));
    drop(device);
    let reopened = resume_device(slot.clone())
        .map_err(|_| "resume")?
        .ok_or("absent")?;
    assert!(reopened.account_id() == id && reopened.journal_id() == journal);
    assert!(reopened.reveal().is_none());
    assert!(reopened.forget_device(slot.clone()));
    assert!(matches!(resume_device(slot), Ok(None)));
    Ok(())
}
