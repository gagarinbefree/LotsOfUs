//! Durable local text and private, newest-first participant history.
use lotsofus_core::{Archive, ChainState, Device, DiskArchive, TextError};

/// Check encrypted storage, reverse recovery and account isolation. Return fixture failures.
#[test]
fn offline_round_trip() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let (mut me, words) = Device::register("A")?;
    let (mut peer, _) = Device::register("B")?;
    let (stranger, _) = Device::register("C")?;
    let mut disk = DiskArchive::open(dir.path())?;
    for text in ["", "  ", &"e".repeat(1025)] {
        assert!(matches!(
            me.append_text(&mut disk, &peer.contact(), 10, text, None),
            Err(TextError::InvalidText)
        ));
    }
    let one = me.append_text(&mut disk, &peer.contact(), 10, "synthetic text", None)?;
    assert_eq!(one.0, 1);
    assert!(matches!(
        me.append_text(&mut disk, &peer.contact(), 9, "test", None),
        Err(TextError::Clock)
    ));
    assert_eq!(me.journal_tip(), Some(one));
    let bytes = disk.range(me.journal(), 1..=1, 1)?.remove(0);
    assert!(!bytes.windows(14).any(|s| s == b"synthetic text"));
    assert!(peer.open(&bytes)?.as_slice() == b"synthetic text");
    assert!(stranger.open(&bytes).is_err());
    peer.append_text(&mut disk, &me.contact(), 11, "reply", None)?;
    drop(disk);
    let mut disk = DiskArchive::open(dir.path())?;
    let mut restored = Device::recover(words.expose())?;
    assert_eq!(me.recover_append(&mut disk)?, ChainState::Verified);
    assert_eq!(
        me.append_text(&mut disk, &peer.contact(), 12, "again", None)?
            .0,
        2
    );
    assert!(matches!(
        restored.append_text(&mut disk, &peer.contact(), 13, "hello", None),
        Err(TextError::Nickname)
    ));
    assert_eq!(
        restored
            .append_text(&mut disk, &peer.contact(), 13, "hello", Some(" 雨 "))?
            .0,
        1
    );
    assert!(restored.open(&bytes)?.as_slice() == b"synthetic text");
    let keys = disk.messages_for(me.contact().id(), 11);
    assert_eq!(keys.len(), 3);
    assert_eq!(keys[0].0, 13);
    assert!(disk.messages_for(stranger.contact().id(), 0).is_empty());
    restored.append_text(&mut disk, &stranger.contact(), 14, "other", None)?;
    let owner = me.contact().id();
    assert_eq!(disk.messages_with(owner, peer.contact().id(), 11), keys);
    assert_eq!(disk.messages_with(peer.contact().id(), owner, 11), keys);
    assert_eq!(
        disk.messages_with(owner, stranger.contact().id(), 11).len(),
        1
    );
    assert_eq!(disk.messages_for(owner, 11).len(), 4);
    assert!(disk.messages_with(owner, owner, 0).is_empty());
    assert!(
        disk.messages_with(owner, stranger.contact().id(), 15)
            .is_empty()
    );

    let blank = tempfile::tempdir()?;
    let mut empty = DiskArchive::open(blank.path())?;
    assert!(matches!(
        me.append_text(&mut empty, &peer.contact(), 14, "test", None),
        Err(TextError::UnsafeJournal)
    ));
    assert_eq!(empty.report().indexed, 0);
    Ok(())
}

/// Resume after a failed append without re-signing or reserving a second position.
/// Return test errors while preserving the original directory on disk until teardown.
#[test]
fn retry_after_io_failure() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let (mut me, _) = Device::register("A")?;
    let mut disk = DiskArchive::open(dir.path())?;
    let segment = dir.path().join("history/1970-01-01.0001.lot");
    std::fs::create_dir(&segment)?;
    assert!(matches!(
        me.append_text(&mut disk, &me.contact(), 10, "test", None),
        Err(TextError::Unavailable)
    ));
    assert!(matches!(
        me.append_text(&mut disk, &me.contact(), 11, "other", None),
        Err(TextError::UnsafeJournal)
    ));
    assert!(me.journal_tip().is_none());
    drop(disk);
    std::fs::remove_dir(&segment)?;
    let mut disk = DiskArchive::open(dir.path())?;
    assert_eq!(me.recover_append(&mut disk)?, ChainState::Verified);
    assert_eq!(disk.report().indexed, 1);
    let bytes = disk.range(me.journal(), 1..=1, 1)?.remove(0);
    assert!(me.open(&bytes)?.as_slice() == b"test");
    Ok(())
}

/// Reject another writer holding an obsolete protected checkpoint, even on a separate root.
/// Return setup failures after checking that no competing record became visible.
#[cfg(windows)]
#[test]
fn stale_writer_cannot_append() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let slot = format!("send-test-{}", std::process::id());
    let (mut owner, _) = Device::register("A")?;
    owner.remember(&slot).map_err(|_| "save")?;
    let mut stale = Device::resume(&slot)
        .map_err(|_| "resume")?
        .ok_or("missing")?;
    let mut disk = DiskArchive::open(dir.path())?;
    let mut other = DiskArchive::open(&dir.path().join("other"))?;
    owner.append_text(&mut disk, &owner.contact(), 10, "test", None)?;
    let attempt = stale.append_text(&mut other, &stale.contact(), 11, "fork", None);
    let mut restart = Device::resume(&slot).map_err(|_| "read")?.ok_or("absent")?;
    let second = restart.append_text(&mut disk, &restart.contact(), 12, "next", None);
    owner.forget(&slot).map_err(|_| "cleanup")?;
    assert_eq!(attempt, Err(TextError::Unavailable));
    assert_eq!(other.report().indexed, 0);
    assert_eq!(second?.0, 2);
    Ok(())
}
