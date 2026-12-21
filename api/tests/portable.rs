//! Exercise disposable web sessions through the public API without a native key store.
use lotsofus_api::v1::{MessageError as E, PortableSession, hex};

/// Confirm consent, transfer in both directions and restore history without the first device.
/// Return a public diagnostic on failure. Never log any phrase, card or message.
#[test]
fn portable_round_trip() -> Result<(), &'static str> {
    let mut alice = PortableSession::register("  Alice  ")?;
    let mut bob = PortableSession::register("Bob")?;
    let backup = alice.reveal()?.to_owned();
    let original = alice.account_id();
    let journal = alice.journal_id();
    assert!(alice.send(&bob.card(), "x", None, 1).is_err());
    alice.confirm()?;
    bob.confirm()?;
    assert!(alice.reveal().is_err() && alice.confirm().is_err());
    assert_eq!(alice.verify(&bob.card(), false)?, bob.account_id());
    assert!(alice.conversations()?.is_empty());
    assert!(alice.verify("invalid", true).is_err());
    alice.verify(&bob.card(), true)?;
    assert_eq!(alice.conversations()?.len(), 1);
    assert_eq!(
        alice.send(&bob.card(), " ", None, 1).err(),
        Some(E::Text.code())
    );
    let first = alice.send(&bob.card(), "first", None, 10)?;
    let second = alice.send(&bob.card(), "next", None, 20)?;
    assert!(first.outgoing && first.nickname == "Alice" && second.number == "2");
    let file = alice.export(&journal, "1")?;
    let later = alice.export(&journal, "2")?;
    assert!(alice.export(&journal, "0").is_err());
    assert!(alice.export(&journal, "3").is_err());
    assert_eq!(bob.import(&later)?, 1);
    assert_eq!(bob.import(&file)?, 1);
    assert_eq!(bob.import(&file)?, 0);
    let incoming = bob.read(&journal, "1")?.ok_or("missing first")?;
    assert!(!incoming.outgoing && incoming.text == "first");
    let page = bob.list(&original, Some(&second.cursor), 1)?;
    assert!(page.len() == 1 && page[0].number == "1");
    assert!(bob.list(&original, None, 0).is_err());
    assert!(bob.list(&original, Some("bad"), 1).is_err());
    let reply = bob.send(&alice.card(), "return", None, 25)?;
    let answer = bob.export(&reply.journal_id, &reply.number)?;
    drop(alice);
    let mut restored = PortableSession::restore(backup)?;
    assert!(restored.account_id() == original && restored.journal_id() != journal);
    assert_eq!(restored.import(&answer)?, 1);
    assert_eq!(restored.import(&file)?, 1);
    let rows = restored.list(&bob.account_id(), None, 20)?;
    assert!(rows.len() == 2 && !rows[0].outgoing && rows[1].outgoing);
    assert_eq!(
        restored.send(&bob.card(), "more", None, 26).err(),
        Some(E::Nickname.code())
    );
    restored.send(&bob.card(), "more", Some("Alice"), 26)?;
    assert!(restored.send(&bob.card(), "past", None, 25).is_err());
    assert!(restored.send(&bob.card(), "more", Some(" "), 26).is_err());
    assert!(PortableSession::register("").is_err());
    assert!(PortableSession::restore(String::new()).is_err());
    Ok(())
}

/// Verify the published LOT vector and reject tampering atomically, including a bad trailing frame.
/// Return only fixed errors. The test phrase belongs to the public interoperability fixture.
#[test]
fn segment_consistency() -> Result<(), &'static str> {
    let mut fixture = PortableSession::restore("abandon ".repeat(23) + "art")?;
    let mut outsider = PortableSession::register("unrelated")?;
    outsider.confirm()?;
    let vectors: serde_json::Value =
        serde_json::from_str(include_str!("../../interop/vectors.json"))
            .map_err(|_| "invalid vectors")?;
    let encoded = vectors["lotSegmentHex"].as_str().ok_or("missing vector")?;
    let file = (0..encoded.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&encoded[i..i + 2], 16))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "invalid hex")?;
    let block = &file[8..];
    assert_eq!(outsider.import(&file)?, 1);
    assert!(outsider.conversations()?.is_empty());
    let mut broken = file.clone();
    broken.extend_from_slice(&file[4..]);
    let end = broken.len() - 1;
    broken[end] ^= 1;
    assert!(fixture.import(&broken).is_err());
    assert!(fixture.import(&file[..file.len() - 1]).is_err());
    assert!(fixture.import(b"LOT\x02").is_err());
    assert!(fixture.import(&vec![0; 8 * 1024 * 1024 + 1]).is_err());
    assert!(fixture.conversations()?.is_empty());
    assert_eq!(fixture.import(&file)?, 1);
    let peer = fixture.conversations()?.pop().ok_or("missing thread")?;
    let item = fixture
        .list(&peer.account_id, None, 1)?
        .pop()
        .ok_or("missing fixture")?;
    assert_eq!(item.journal_id, hex(&block[1..33]));
    assert_eq!(fixture.export(&item.journal_id, &item.number)?, file);
    Ok(())
}

/// Exchange files with a real, isolated native archive using only public entry points.
/// Return fixed diagnostics on setup or verification failures and remove all test data on exit.
#[test]
fn native_exchange() -> Result<(), &'static str> {
    use lotsofus_api::v1::{ImportResult, Session};
    let root = tempfile::tempdir().map_err(|_| "temporary directory")?;
    let mut native = Session::register("Desktop").map_err(|_| "register")?;
    native.confirm().map_err(|_| "confirm")?;
    native.open_archive(root.path()).map_err(|_| "open")?;
    let mut web = PortableSession::register("Web")?;
    web.confirm()?;
    let outgoing = native
        .send_message(&web.card(), "from desktop", None)
        .map_err(E::code)?;
    native.close_archive().map_err(|_| "close")?;
    let path = std::fs::read_dir(root.path().join("history"))
        .map_err(|_| "history")?
        .next()
        .ok_or("segment")?
        .map_err(|_| "entry")?
        .path();
    let file = std::fs::read(path).map_err(|_| "file")?;
    assert_eq!(web.import(&file)?, 1);
    let received = web.read(&outgoing.journal_id, "1")?.ok_or("missing")?;
    assert!(received.text == "from desktop" && !received.outgoing);
    let reply = web.send(&native.contact_card(), "from web", None, received.timestamp)?;
    let bytes = web.export(&reply.journal_id, "1")?;
    native.open_archive(root.path()).map_err(|_| "reopen")?;
    assert_eq!(
        native.import_block(&bytes[8..]).map_err(|_| "import")?,
        ImportResult::Stored
    );
    let read = native
        .read_message(&reply.journal_id, "1")
        .map_err(E::code)?
        .ok_or("reply")?;
    assert!(read.text == "from web" && read.nickname == "Web" && !read.outgoing);
    Ok(())
}

/// Reject multiple UTC dates in one segment and leave other participants' records private.
/// Return a fixed error on setup failure and discard all temporary sessions.
#[test]
fn segment_days_and_privacy() -> Result<(), &'static str> {
    let mut writer = PortableSession::register("Writer")?;
    let mut recipient = PortableSession::register("Reader")?;
    let mut replica = PortableSession::register("Replica")?;
    for user in [&mut writer, &mut recipient, &mut replica] {
        assert!(user.import(b"LOT\x01").is_err());
        user.confirm()?;
    }
    let journal = writer.journal_id();
    for time in [10, 11, 86400] {
        writer.send(&recipient.card(), "text", None, time)?;
    }
    let mut mixed = writer.export(&journal, "1")?;
    mixed.extend_from_slice(&writer.export(&journal, "2")?[4..]);
    let size = mixed.len();
    mixed.extend_from_slice(&writer.export(&journal, "3")?[4..]);
    assert!(recipient.import(&mixed).is_err());
    assert!(recipient.conversations()?.is_empty());
    assert_eq!(recipient.import(&mixed[..size])?, 2);
    assert_eq!(replica.import(&mixed[..size])?, 2);
    assert!(replica.export(&journal, "1").is_err());
    assert!(recipient.read(&journal, "01").is_err());
    Ok(())
}
