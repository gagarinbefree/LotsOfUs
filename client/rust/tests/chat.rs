//! Check the typed client contract without importing implementation types.
use lotsofus_bridge::api::enroll;

/// Send through the public adapter, then read the same signed text by address and by page.
/// Return only fixed errors. Never print recovery data or message contents on failure.
#[test]
fn typed_chat() -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|_| "temp")?;
    let mut a = enroll("A".into()).ok_or("register")?;
    let b = enroll("B".into()).ok_or("peer")?;
    a.confirm().ok_or("backup")?;
    a.open_archive(dir.path().to_str().ok_or("path")?.into())?;
    let card = b.contact_card();
    let id = a.verify_card(card.clone(), true)?;
    let sent = a.send_message(card, "test".into(), None)?;
    assert_eq!(sent.number, "1");
    assert!(sent.outgoing);
    assert_eq!(a.conversations()?.len(), 1);
    let read = a
        .read_message(sent.journal_id, sent.number)?
        .ok_or("missing")?;
    assert!(read.text == "test");
    assert_eq!(a.list_messages(id.clone(), None, 1)?.len(), 1);
    assert!(a.list_messages(id, Some(read.cursor), 1)?.is_empty());
    a.close_archive()?;
    Ok(())
}
