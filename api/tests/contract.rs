//! Offline contract tests use only the public client API.
use lotsofus_api::v1::{self, ApiError, Session};

/// Verify that only the intended account can preview and a closed archive prevents saving.
/// Return a fixed test error for setup or verification failures.
#[test]
fn private_invitation_contract() -> Result<(), &'static str> {
    let issuer = Session::register("Origin").map_err(|_| "issuer")?;
    let mut reader = Session::register("Recipient").map_err(|_| "reader")?;
    let code = issuer
        .create_private_invitation(&reader.contact_card())
        .map_err(|_| "issue")?;
    assert!(code.account_id == v1::hex(reader.account_id()));
    let id = reader
        .preview_private_invitation(&code.text)
        .map_err(|_| "preview")?;
    assert!(id == v1::hex(issuer.account_id()));
    assert!(matches!(
        issuer.preview_private_invitation(&code.text),
        Err(v1::MessageError::Card)
    ));
    assert!(matches!(
        reader.accept_private_invitation(&code.text, &id),
        Err(v1::MessageError::Closed)
    ));
    Ok(())
}

/// Check Unicode validation and error codes without inspecting internal engine types.
#[test]
fn rejects_bad_inputs() {
    assert_eq!(v1::VERSION, "1.24.0");
    assert_eq!(v1::preview(" 雨 ").name, "雨");
    assert!(!v1::preview(" ").too_long);
    assert!(v1::preview(&"😀".repeat(64)).too_long);
    assert!(matches!(
        Session::register(" "),
        Err(ApiError::InvalidNickname)
    ));
    for words in [String::new(), "abandon ".repeat(24), "x".repeat(1025)] {
        assert!(matches!(
            Session::restore(words),
            Err(ApiError::InvalidRecoveryPhrase)
        ));
    }
    assert!(matches!(
        v1::verified_nickname(&[]),
        Err(ApiError::InvalidBlock)
    ));
}

/// Register and recover without a transport, returning only secret-free API failures.
#[test]
fn session_owns_backup_and_renews_device() -> Result<(), ApiError> {
    let mut created = Session::register("  雨 Анна ")?;
    let words = created.reveal()?.replace(' ', " \t ");
    assert_eq!(words.split_whitespace().count(), 24);
    let journal = created.journal_id();
    let account = created.confirm()?;
    assert!(created.reveal().is_err());
    assert!(created.confirm().is_err());
    drop(created);
    let mut recovered = Session::restore(words)?;
    assert!(recovered.account_id() == account);
    assert!(recovered.journal_id() != journal);
    assert!(recovered.reveal().is_err());
    assert!(recovered.confirm().is_err());
    Ok(())
}
