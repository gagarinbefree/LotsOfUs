//! Exercise registration without printing recovery words or key material.
use lotsofus_bridge::api::enroll;
use lotsofus_core::Device;

/// Reject untrusted drafts at the native boundary or fail this test.
#[test]
fn rejects_invalid_names() {
    assert!(enroll(" \t".into()).is_none());
    assert!(enroll("😀".repeat(64)).is_none());
}

/// Verify a fresh account, restoration and one-way confirmation.
/// Return a fixed error on failure, never an actual word or secret.
#[test]
fn confirms_only_the_generated_account() -> Result<(), &'static str> {
    let mut session = enroll("  雨 Анна ".into()).ok_or("no enrollment")?;
    let words = session.reveal().ok_or("missing backup")?;
    assert_eq!(words.split_whitespace().count(), 24);
    assert!(session.reveal().as_ref() == Some(&words));
    let recovered = Device::recover(&words).map_err(|_| "invalid backup")?;
    let id = session.confirm().ok_or("no account")?;
    assert!(id == recovered.contact().id());
    assert!(session.reveal().is_none());
    assert!(session.confirm().is_none());
    let mut other = enroll("雨 Анна".into()).ok_or("no second enrollment")?;
    assert!(other.confirm().is_some_and(|second| second != id));
    Ok(())
}
