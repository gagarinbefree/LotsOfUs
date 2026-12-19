//! Shared archive contract and restart scenarios using disposable test directories.
use lotsofus_core::{Archive, ArchiveError, Device, DiskArchive, Insert, MemoryArchive};
use std::fs;
use tempfile::tempdir;

/// Exercise out-of-order arrival, a retry, range boundaries and independent journals.
/// Exercise the supplied `archive` and return success if the storage contract holds or propagate its error.
fn contract(archive: &mut dyn Archive) -> Result<(), ArchiveError> {
    let (mut a, _) = Device::register("Анна")?;
    let (mut b, _) = Device::register("Bob")?;
    let first = a.send(&b.contact(), 1, b"one")?;
    let second = a.send(&b.contact(), 2, b"two")?;
    let third = a.send(&b.contact(), 3, b"three")?;
    let reply = b.send(&a.contact(), 4, b"reply")?;
    assert_eq!(archive.store(&third)?, Insert::Stored);
    assert_eq!(archive.store(&first)?, Insert::Stored);
    assert!(archive.range(a.journal(), 2..=2, 10)?.is_empty());
    assert_eq!(archive.store(&third)?, Insert::Duplicate);
    assert_eq!(archive.store(&second)?, Insert::Stored);
    assert_eq!(archive.store(&reply)?, Insert::Stored);
    assert_eq!(archive.range(b.journal(), 1..=u64::MAX, 1)?, [reply]);
    assert_eq!(archive.range(a.journal(), 1..=3, 2)?, [third, second]);
    assert_eq!(archive.range(a.journal(), 1..=1, 10)?, [first]);
    assert!(archive.range(a.journal(), 1..=3, 0)?.is_empty());
    assert!(archive.store(b"not signed").is_err());
    Ok(())
}

/// Require identical results in memory and on disk.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn shared_storage_contract() -> Result<(), ArchiveError> {
    contract(&mut MemoryArchive::default())?;
    let dir = tempdir()?;
    contract(&mut DiskArchive::open(dir.path())?)
}

/// Simulate power loss after a complete frame reaches LOT, before the index is updated.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn recovers_unindexed_frame_and_preserves_a_torn_tail() -> Result<(), ArchiveError> {
    let dir = tempdir()?;
    let (mut author, words) = Device::register("A")?;
    let peer = author.contact();
    let journal = author.journal();
    let first = author.send(&peer, 1, b"first synthetic text")?;
    let second = author.send(&peer, 2, b"second")?;
    let third = author.send(&peer, 3, b"third")?;
    let mut store = DiskArchive::open(dir.path())?;
    assert!(DiskArchive::open(dir.path()).is_err());
    store.store(&first)?;
    drop(store);
    let path = dir.path().join("history/1970-01-01.0001.lot");
    let mut bytes = fs::read(&path)?;
    assert_eq!(&bytes[..4], b"LOT\x01");
    assert_eq!(&bytes[8..], first);
    bytes.extend((second.len() as u32).to_be_bytes());
    bytes.extend(&second);
    bytes.extend((third.len() as u32).to_be_bytes());
    bytes.extend(&third[..20]);
    fs::write(&path, &bytes)?;
    let mut store = DiskArchive::open(dir.path())?;
    assert_eq!(store.report().incomplete, 1);
    assert_eq!(store.report().indexed, 2);
    assert_eq!(store.store(&second)?, Insert::Duplicate);
    assert_eq!(store.store(&third)?, Insert::Stored);
    assert_eq!(fs::read(&path)?, bytes);
    assert!(dir.path().join("history/1970-01-01.0002.lot").exists());
    drop((store, author));
    let recovered = Device::recover(words.expose())?;
    let store = DiskArchive::open(dir.path())?;
    let rows = store.range(journal, 1..=3, 10)?;
    assert_eq!(rows, [third, second, first]);
    assert!(recovered.open(&rows[2])?.as_slice() == b"first synthetic text");
    Ok(())
}

/// Rebuild from different UTC dates while leaving unrelated application data intact.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn only_segments_persist_and_the_day_is_taken_from_the_record() -> Result<(), ArchiveError> {
    let dir = tempdir()?;
    let root = dir.path();
    let (mut author, _) = Device::register("A")?;
    let peer = author.contact();
    let first = author.send(&peer, 86399, b"x")?;
    let second = author.send(&peer, 86400, b"y")?;
    let mut store = DiskArchive::open(root)?;
    store.store(&second)?;
    store.store(&first)?;
    drop(store);
    assert!(root.join("history/1970-01-02.0001.lot").exists());
    let catalog = root.join("catalog.sqlite");
    assert!(!catalog.exists(), "an archive must not create a disk index");
    fs::write(root.join("contacts.private"), b"synthetic")?;
    assert!(fs::read_dir(root)?.all(|e| e.is_ok_and(|f| matches!(
        f.file_name().to_str(),
        Some("history" | "contacts.private" | ".lot-archive.lock")
    ))));
    let store = DiskArchive::open(root)?;
    assert_eq!(store.report().indexed, 2);
    drop(store);
    fs::write(&catalog, b"broken catalog")?;
    let store = DiskArchive::open(root)?;
    assert_eq!(store.range(author.journal(), 1..=2, 2)?, [second, first]);
    assert_eq!(fs::read(root.join("contacts.private"))?, b"synthetic");
    assert_eq!(fs::read(&catalog)?, b"broken catalog");
    Ok(())
}

/// Detect changed bytes during reads and skip the damaged entry on the next scan.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn corrupt_record_does_not_hide_the_next_complete_record() -> Result<(), ArchiveError> {
    let dir = tempdir()?;
    let (mut author, _) = Device::register("A")?;
    let peer = author.contact();
    let first = author.send(&peer, 1, b"x")?;
    let second = author.send(&peer, 2, b"y")?;
    let mut store = DiskArchive::open(dir.path())?;
    store.store(&first)?;
    store.store(&second)?;
    let path = dir.path().join("history/1970-01-01.0001.lot");
    let mut bytes = fs::read(&path)?;
    bytes[10] ^= 1;
    fs::write(&path, &bytes)?;
    assert!(store.range(author.journal(), 1..=1, 1).is_err());
    drop(store);
    let store = DiskArchive::open(dir.path())?;
    assert_eq!(store.report().rejected, 1);
    assert_eq!(store.range(author.journal(), 1..=2, 10)?, [second]);
    drop(store);
    fs::write(&path, b"LOT\x02")?;
    assert!(DiskArchive::open(dir.path()).is_err());
    assert_eq!(fs::read(path)?, b"LOT\x02");
    Ok(())
}

/// A failed write must never leave a stale in-memory index available to another insert.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn append_failure_requires_reopening() -> Result<(), ArchiveError> {
    let dir = tempdir()?;
    let (mut device, _) = Device::register("A")?;
    let peer = device.contact();
    let first = device.send(&peer, 1, b"x")?;
    let second = device.send(&peer, 2, b"y")?;
    let mut store = DiskArchive::open(dir.path())?;
    store.store(&first)?;
    let path = dir.path().join("history/1970-01-01.0001.lot");
    use std::io::Write;
    fs::OpenOptions::new()
        .append(true)
        .open(path)?
        .write_all(&[0])?;
    assert!(store.store(&second).is_err());
    assert!(matches!(store.store(&second), Err(ArchiveError::Reopen)));
    assert!(matches!(
        store.range(device.journal(), 1..=2, 2),
        Err(ArchiveError::Reopen)
    ));
    drop(store);
    let mut fresh = DiskArchive::open(dir.path())?;
    assert_eq!(fresh.store(&second)?, Insert::Stored);
    Ok(())
}

/// Refuse noncanonical filenames and directories before consuming any frames.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn rejects_ambiguous_names_and_oversized_segments() -> Result<(), ArchiveError> {
    let dir = tempdir()?;
    let history = dir.path().join("history");
    fs::create_dir(&history)?;
    for name in [
        "bad.lot",
        "1970-01-01.1.lot",
        "1970-01-01.0000.lot",
        "1970-02-31.0001.lot",
        "1970-1-01.0001.lot",
    ] {
        let path = history.join(name);
        fs::write(&path, b"LOT\x01")?;
        assert!(
            matches!(DiskArchive::open(dir.path()), Err(ArchiveError::Corrupt)),
            "{name}"
        );
        fs::remove_file(path)?;
    }
    let file = history.join("1970-01-01.0001.lot");
    fs::create_dir(&file)?;
    assert!(matches!(
        DiskArchive::open(dir.path()),
        Err(ArchiveError::Corrupt)
    ));
    fs::remove_dir(&file)?;
    fs::File::create(file)?.set_len(8 * 1024 * 1024 + 1)?;
    assert!(matches!(
        DiskArchive::open(dir.path()),
        Err(ArchiveError::Corrupt)
    ));
    Ok(())
}

/// Report incomplete headers, damaged framing, misplaced blocks and duplicates separately.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn replay_counts_only_one_copy_and_seals_damaged_segments() -> Result<(), ArchiveError> {
    let dir = tempdir()?;
    let history = dir.path().join("history");
    let (mut author, _) = Device::register("A")?;
    let peer = author.contact();
    let first = author.send(&peer, 1, b"x")?;
    let second = author.send(&peer, 2, b"y")?;
    DiskArchive::open(dir.path())?.store(&first)?;
    let source = history.join("1970-01-01.0001.lot");
    fs::copy(&source, history.join("1970-01-01.0002.lot"))?;
    fs::copy(&source, history.join("1970-01-02.0001.lot"))?;
    fs::write(history.join("unrelated.txt"), b"ignored")?;
    fs::write(history.join("1970-01-01.0003.lot"), b"LO")?;
    fs::write(
        history.join("1970-01-01.0004.lot"),
        b"LOT\x01\xff\xff\xff\xff",
    )?;
    let mut store = DiskArchive::open(dir.path())?;
    let report = store.report();
    assert_eq!(
        (
            report.indexed,
            report.duplicates,
            report.incomplete,
            report.rejected
        ),
        (1, 1, 1, 2)
    );
    store.store(&second)?;
    assert!(history.join("1970-01-01.0005.lot").exists());
    let start = 2;
    assert!(store.range(author.journal(), start..=1, 1)?.is_empty());
    let mut bytes = fs::read(&source)?;
    bytes[7] ^= 1;
    fs::write(&source, bytes)?;
    assert!(matches!(
        store.range(author.journal(), 1..=1, 1),
        Err(ArchiveError::Corrupt)
    ));
    Ok(())
}

/// Fill a clean segment with framed copies and ensure the next append starts a new part.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn rolls_over_before_crossing_eight_mib() -> Result<(), ArchiveError> {
    let dir = tempdir()?;
    let (mut author, _) = Device::register("A")?;
    let peer = author.contact();
    let first = author.send(&peer, 1, &vec![0; 65_037])?;
    let second = author.send(&peer, 2, b"y")?;
    DiskArchive::open(dir.path())?.store(&first)?;
    let path = dir.path().join("history/1970-01-01.0001.lot");
    let mut bytes = fs::read(&path)?;
    let frame = bytes[4..].to_vec();
    for _ in 1..128 {
        bytes.extend_from_slice(&frame);
    }
    assert_eq!(bytes.len(), 8 * 1024 * 1024 - 124);
    fs::write(&path, &bytes)?;
    let mut store = DiskArchive::open(dir.path())?;
    assert_eq!(store.report().duplicates, 127);
    assert_eq!(store.store(&second)?, Insert::Stored);
    assert_eq!(fs::read(path)?, bytes);
    assert_eq!(
        &fs::read(dir.path().join("history/1970-01-01.0002.lot"))?[8..],
        second
    );
    Ok(())
}
