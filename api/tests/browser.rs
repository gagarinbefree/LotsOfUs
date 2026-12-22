//! Exercise the browser transport independently of its Dart caller.
#![cfg(feature = "browser")]
use lotsofus_api::browser::{BrowserSession, preview, verified_nickname, version};
use serde_json::Value;

/// Parse a public JSON result in `raw`. Return a fixed error without logging its content.
fn fields(raw: &str) -> Result<Value, String> {
    serde_json::from_str(raw).map_err(|_| "invalid DTO".to_string())
}

/// Require explicit confirmation, canonical fields and per-handle disposal.
/// Return a public diagnostic if any operation on the disposable identities fails.
#[test]
fn web_bindings() -> Result<(), String> {
    assert_eq!(version(), "1.10.0");
    assert_eq!(fields(&preview(" Ana "))?["name"], "Ana");
    assert_eq!(fields(&preview(&"a".repeat(256)))?["tooLong"], true);
    assert!(verified_nickname(&[]).is_err());
    let mut sender = BrowserSession::register("Ana")?;
    let mut reader = BrowserSession::register("Bei")?;
    let words = sender.reveal()?;
    assert!(sender.conversations().is_err());
    assert_eq!(sender.confirm()?, sender.account_id());
    reader.confirm()?;
    assert!(sender.reveal().is_err());
    assert_eq!(sender.verify(&reader.card(), true)?, reader.account_id());
    assert_eq!(fields(&sender.conversations()?)?[0]["card"], reader.card());
    let sent = fields(&sender.send(&reader.card(), "sample", None, 100)?)?;
    assert_eq!(sent["accountId"], reader.account_id());
    let id = sender.journal_id();
    assert_eq!(sent["journalId"], id);
    let bytes = sender.export_lot(&id, "1")?;
    assert_eq!(verified_nickname(&bytes[8..])?, "Ana");
    assert!(reader.import_lot(&bytes[1..]).is_err());
    assert!(fields(&reader.read(&id, "1")?)?.is_null());
    assert_eq!(reader.import_lot(&bytes)?, 1);
    let incoming = fields(&reader.read(&id, "1")?)?;
    assert_eq!(incoming["outgoing"], false);
    assert!(incoming["text"] == "sample");
    let rows = fields(&reader.list(&sender.account_id(), None, 5)?)?;
    assert!(rows[0] == incoming);
    let account = sender.account_id();
    drop(sender);
    let restored = BrowserSession::restore(words)?;
    assert_eq!(restored.account_id(), account);
    assert_ne!(restored.journal_id(), id);
    Ok(())
}
