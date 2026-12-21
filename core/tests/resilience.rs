//! Exercise failed local commits and recovery without touching real user archives.
use lotsofus_core::{
    Archive, ArchiveError, Device, DiskArchive, Insert, Retention,
    sync::{Replica, SyncError},
};
use std::fs;
use tempfile::tempdir;

/// The first two parts of the UTC day used by synthetic records.
const FIRST: &str = "history/1970-01-01.0001.lot";
/// A fresh segment for records following a sealed first part.
const SECOND: &str = "history/1970-01-01.0002.lot";

/// Return success if a same-size edit stops an unrelated device's write
/// without changing the suspect file. Propagate fixture or storage errors.
#[test]
fn same_length_corruption_stops_append() -> Result<(), ArchiveError> {
    let dir = tempdir()?;
    let (mut owner, _) = Device::register("A")?;
    let (mut peer, _) = Device::register("B")?;
    let mut disk = DiskArchive::open(dir.path())?;
    disk.store(&owner.send(&peer.contact(), 1, b"a")?)?;
    let path = dir.path().join(FIRST);
    let mut changed = fs::read(&path)?;
    changed[15] ^= 1;
    fs::write(&path, &changed)?;
    let next = peer.send(&owner.contact(), 2, b"b")?;
    assert!(matches!(disk.store(&next), Err(ArchiveError::Corrupt)));
    assert_eq!(fs::read(&path)?, changed);
    assert_eq!(disk.report().indexed, 1);
    assert!(matches!(disk.store(&next), Err(ArchiveError::Reopen)));
    Ok(())
}

/// Return success if a rejected record seals the part while later valid records
/// remain readable. Propagate test setup and recovery errors.
#[test]
fn damaged_signature_seals_the_replayed_part() -> Result<(), ArchiveError> {
    let dir = tempdir()?;
    let (mut owner, _) = Device::register("A")?;
    let (mut peer, _) = Device::register("B")?;
    let path = dir.path().join(FIRST);
    let mut disk = DiskArchive::open(dir.path())?;
    disk.store(&owner.send(&peer.contact(), 1, b"a")?)?;
    let valid = peer.send(&owner.contact(), 2, b"b")?;
    disk.store(&valid)?;
    drop(disk);
    let mut changed = fs::read(&path)?;
    changed[15] ^= 1;
    fs::write(&path, &changed)?;
    let mut disk = DiskArchive::open(dir.path())?;
    assert_eq!(disk.report().rejected, 1);
    let next = peer.send(&owner.contact(), 3, b"c")?;
    assert_eq!(disk.store(&next)?, Insert::Stored);
    assert!(dir.path().join(SECOND).exists());
    assert_eq!(fs::read(&path)?, changed);
    drop(disk);
    let reopened = DiskArchive::open(dir.path())?;
    assert_eq!(reopened.range(peer.journal(), 1..=2, 2)?, [next, valid]);
    Ok(())
}

/// Return success when a changed version byte invalidates a previously indexed
/// read. Propagate fixture errors without opening an unsupported format for writing.
#[test]
fn changed_header_invalidates_cached_reads() -> Result<(), ArchiveError> {
    let dir = tempdir()?;
    let (mut owner, _) = Device::register("A")?;
    let mut disk = DiskArchive::open(dir.path())?;
    disk.store(&owner.send(&owner.contact(), 1, b"a")?)?;
    let path = dir.path().join(FIRST);
    let mut changed = fs::read(&path)?;
    changed[3] = 2;
    fs::write(path, changed)?;
    assert!(matches!(
        disk.range(owner.journal(), 1..=1, 1),
        Err(ArchiveError::Corrupt)
    ));
    Ok(())
}

/// Return success when an uncertain commit blocks serving stale inventory and
/// persisting a destructive policy. Propagate fixture and archive errors.
#[test]
fn uncertain_write_blocks_inventory_and_policy_changes() -> Result<(), ArchiveError> {
    let dir = tempdir()?;
    let (mut owner, _) = Device::register("A")?;
    let mut replica = Replica::new(DiskArchive::open(dir.path())?);
    replica.import(&owner.send(&owner.contact(), 1, b"a")?)?;
    let path = dir.path().join(FIRST);
    let original = fs::read(&path)?;
    fs::write(&path, [original.as_slice(), &[0]].concat())?;
    assert!(
        replica
            .import(&owner.send(&owner.contact(), 2, b"b")?)
            .is_err()
    );
    assert!(matches!(
        replica.answer(&[0]),
        Err(SyncError::Archive(ArchiveError::Reopen))
    ));
    assert!(matches!(
        replica.set_history("1".parse()?, 86400),
        Err(ArchiveError::Reopen)
    ));
    drop(replica);
    assert!(!dir.path().join("history-days").exists());
    let disk = DiskArchive::open(dir.path())?;
    assert_eq!(disk.history_setting()?, Retention::All);
    assert_eq!(disk.report().incomplete, 1);
    Ok(())
}

/// Keep temporary replacement space bounded while reading larger legacy parts.
/// Return setup errors or verify that the third large block rotates before 128 KiB.
#[test]
fn bounded_replacements_keep_all_offsets_readable() -> Result<(), ArchiveError> {
    let dir = tempdir()?;
    let (mut owner, _) = Device::register("A")?;
    let mut disk = DiskArchive::open(dir.path())?;
    for time in 1..=3 {
        disk.store(&owner.send(&owner.contact(), time, &vec![0; 60_000])?)?;
    }
    assert!(dir.path().join(SECOND).exists());
    assert!(fs::metadata(dir.path().join(FIRST))?.len() <= 128 * 1024);
    drop(disk);
    let reopened = DiskArchive::open(dir.path())?;
    assert_eq!(reopened.range(owner.journal(), 1..=3, 3)?.len(), 3);
    Ok(())
}
