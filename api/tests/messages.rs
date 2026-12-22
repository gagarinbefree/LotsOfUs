//! Public local messaging contracts with real LOT archives and temporary identities.
use lotsofus_api::v1::{MessageError as E, Session, hex, verify_card};

/// Verify pagination, read isolation, peer names, address book integrity and recovery.
/// Return only fixed classifications and setup failures.
#[test]
fn conversations_survive_recovery() -> Result<(), E> {
    let dir = tempfile::tempdir().map_err(|_| E::Unavailable)?;
    let mut a = Session::register("A").map_err(|_| E::Unavailable)?;
    let mut b = Session::register("雨").map_err(|_| E::Unavailable)?;
    let mut c = Session::register("C").map_err(|_| E::Unavailable)?;
    let words = a.reveal().map_err(|_| E::Unavailable)?.to_owned();
    for device in [&mut a, &mut b, &mut c] {
        device.confirm().map_err(|_| E::Unavailable)?;
    }
    let card = b.contact_card();
    let peer = hex(b.account_id());
    let owner = hex(a.account_id());
    assert_eq!(verify_card(&card)?, peer);
    for broken in ["", &"00".repeat(161), &"+1".repeat(161)] {
        assert_eq!(verify_card(broken), Err(E::Card));
    }
    assert!(matches!(a.conversations(), Err(E::Closed)));
    a.open_archive(dir.path()).map_err(|_| E::Unavailable)?;
    assert_eq!(a.add_contact(&card)?, peer);
    assert_eq!(a.add_contact(&card)?, peer);
    assert_eq!(a.conversations()?.len(), 1);
    assert!(a.read_message(&owner, "1")?.is_none());
    assert!(matches!(a.send_message(&card, " ", None), Err(E::Text)));
    assert!(matches!(
        a.send_message(&card, "x", Some(" ")),
        Err(E::Nickname)
    ));
    assert_eq!(a.draft(&peer)?.as_str(), "");
    a.set_draft(&peer, "  Пример 🌐 ")?;
    assert_eq!(a.set_draft(&peer, &"x".repeat(1025)), Err(E::Text));
    a.close_archive().map_err(|_| E::Unavailable)?;
    a.open_archive(dir.path()).map_err(|_| E::Unavailable)?;
    assert_eq!(a.draft(&peer)?.as_str(), "  Пример 🌐 ");
    let file = dir
        .path()
        .join(format!("drafts-v1-{}.local", hex(a.journal_id())));
    let raw = std::fs::read(&file).map_err(|_| E::Unavailable)?;
    assert!(
        !raw.windows("Пример".len())
            .any(|w| w == "Пример".as_bytes())
    );
    a.set_draft(&peer, "")?;
    assert_eq!(a.draft(&peer)?.as_str(), "");

    let first = a.send_message(&card, "one", None)?;
    let second = a.send_message(&card, "two", None)?;
    assert!(second.outgoing && second.number == "2");
    assert_eq!(a.list_messages(&peer, None, 1)?[0].cursor, second.cursor);
    let next = a.list_messages(&peer, Some(&second.cursor), 1)?;
    assert!(next.len() == 1 && next[0].text == "one");
    assert!(a.list_messages(&peer, Some(&first.cursor), 20)?.is_empty());
    assert_eq!(
        a.search_messages(&peer, "O", None, 1)?[0].cursor,
        second.cursor
    );
    assert_eq!(
        a.search_messages(&peer, "ON", Some(&second.cursor), 1)?[0].cursor,
        first.cursor
    );
    assert!(a.search_messages(&peer, " ", None, 20).is_err());
    assert!(a.search_messages(&owner, "one", None, 20)?.is_empty());
    assert!(a.search_messages(&peer, "absent", None, 20)?.is_empty());
    std::fs::write(&file, b"broken").map_err(|_| E::Unavailable)?;
    assert_eq!(a.set_draft(&peer, "new"), Err(E::Unavailable));

    assert!(a.list_messages(&owner, None, 1)?.is_empty());
    for bad in ["no", &"0".repeat(88)] {
        assert!(matches!(
            a.list_messages(&peer, Some(bad), 1),
            Err(E::Params)
        ));
    }
    assert!(a.list_messages(&peer, None, 51).is_err());
    assert!(a.read_message(&owner, "0").is_err());
    a.close_archive().map_err(|_| E::Unavailable)?;
    b.open_archive(dir.path()).map_err(|_| E::Unavailable)?;
    let msg = b
        .read_message(&first.journal_id, "1")?
        .ok_or(E::Unavailable)?;
    assert!(!msg.outgoing && msg.text == "one");
    assert!(b.conversations()?[0].card.is_none());
    assert_eq!(b.conversations()?[0].unread, Some(2));
    let seen = std::slice::from_ref(&second.cursor);
    assert_eq!(b.mark_read(&owner, &[]), Err(E::Params));
    assert_eq!(b.mark_read(&peer, seen), Err(E::Params));
    assert_eq!(
        b.mark_read(&owner, &[first.cursor.clone(), "bad".into()]),
        Err(E::Params)
    );
    b.mark_read(&owner, seen)?;
    b.mark_read(&owner, seen)?;
    b.close_archive().map_err(|_| E::Unavailable)?;
    b.open_archive(dir.path()).map_err(|_| E::Unavailable)?;
    assert_eq!(b.conversations()?[0].unread, Some(1));
    b.mark_read(&owner, std::slice::from_ref(&first.cursor))?;
    assert_eq!(b.conversations()?[0].unread, Some(0));

    b.send_message(&a.contact_card(), "reply", None)?;
    let path = dir
        .path()
        .join(format!("read-v1-{}.local", hex(b.journal_id())));
    std::fs::write(&path, b"broken").map_err(|_| E::Unavailable)?;
    assert_eq!(b.conversations()?[0].unread, None);
    assert_eq!(b.mark_read(&owner, seen), Err(E::Unavailable));
    assert_eq!(std::fs::read(path).map_err(|_| E::Unavailable)?, b"broken");

    b.close_archive().map_err(|_| E::Unavailable)?;
    c.open_archive(dir.path()).map_err(|_| E::Unavailable)?;
    assert!(c.conversations()?.is_empty());
    assert!(c.read_message(&first.journal_id, "1")?.is_none());
    drop(c);
    let mut restored = Session::restore(words).map_err(|_| E::Unavailable)?;
    restored
        .open_archive(dir.path())
        .map_err(|_| E::Unavailable)?;
    let threads = restored.conversations()?;
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].nickname.as_deref(), Some("雨"));
    assert_eq!(threads[0].card.as_deref(), Some(card.as_str()));
    assert_eq!(restored.list_messages(&peer, None, 20)?.len(), 3);
    assert!(matches!(
        restored.send_message(&card, "x", None),
        Err(E::Nickname)
    ));
    assert_eq!(restored.send_message(&card, "x", Some("A"))?.number, "1");
    let file = dir.path().join(format!("contacts-{owner}.cards"));
    std::fs::write(&file, b"broken").map_err(|_| E::Unavailable)?;
    assert!(restored.add_contact(&card).is_err());
    assert_eq!(std::fs::read(file).map_err(|_| E::Unavailable)?, b"broken");
    Ok(())
}

/// Check all stable classifications, including storage errors without OS-provided paths.
#[test]
fn public_error_codes() {
    for (error, code) in [
        (E::Params, "INVALID_PARAMS"),
        (E::Card, "INVALID_CARD"),
        (E::Closed, "ARCHIVE_CLOSED"),
        (E::Nickname, "INVALID_NICKNAME"),
        (E::Text, "INVALID_TEXT"),
        (E::Clock, "CLOCK_ERROR"),
        (E::Unsafe, "UNSAFE_JOURNAL"),
        (E::Unavailable, "ARCHIVE_UNAVAILABLE"),
    ] {
        assert_eq!(error.code(), code);
    }
}
