//! Prove continuity across recovery without logging words or key material.
use lotsofus_bridge::api::{enroll, restore_account};

/// Recover twice using a disposable phrase and return only fixed errors on failure.
#[test]
fn restores_identity_but_never_reuses_a_journal() -> Result<(), &'static str> {
    let mut created = enroll("夏".into()).ok_or("registration")?;
    let words = created.reveal().ok_or("backup")?;
    let original = created.journal_id();
    let account = created.confirm().ok_or("confirmation")?;
    drop(created);

    let spaced = format!("  {}\n", words.replace(' ', "\t  \n"));
    let mut restored = restore_account(spaced).ok_or("whitespace")?;
    assert!(restored.account_id() == account);
    assert!(restored.journal_id() != original);
    assert!(restored.reveal().is_none());
    assert!(restored.confirm().is_none());
    let another = restore_account(words).ok_or("recovery")?;
    assert!(another.account_id() == account);
    assert!(another.journal_id() != restored.journal_id());
    assert_eq!(another.journal_id().len(), 32);
    Ok(())
}

/// Reject empty, incomplete, unrecognized, invalid-checksum and oversized inputs.
#[test]
fn invalid_input_cannot_create_a_new_identity() {
    for input in [
        String::new(),
        "abandon ".repeat(23),
        "unknownword ".repeat(24),
        "abandon ".repeat(24),
        "abandon ".repeat(25),
        "a".repeat(1025),
    ] {
        assert!(restore_account(input).is_none());
    }
}
