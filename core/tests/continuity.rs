//! Exercise actual LOT replay without consulting a persistent index.
use lotsofus_core::{Archive, ChainState, Device, DiskArchive};
use std::io::Write;

/// Rebuild an out-of-order local journal and verify the next block links to its real tip.
/// Return fixture errors without including key material or message contents.
#[test]
fn reverse_replay_and_gap_repair() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let (mut owner, _) = Device::register("A")?;
    let (mut other, _) = Device::register("B")?;
    let one = owner.send(&other.contact(), 1, b"one")?;
    let two = owner.send(&other.contact(), 2, b"two")?;
    let three = owner.send(&other.contact(), 3, b"three")?;
    let mut disk = DiskArchive::open(dir.path())?;
    disk.store(&other.send(&owner.contact(), 4, b"four")?)?;
    assert_eq!(other.reconcile(&disk)?, ChainState::Verified);
    disk.store(&three)?;
    disk.store(&one)?;
    assert_eq!(owner.reconcile(&disk)?, ChainState::Gap);
    disk.store(&two)?;
    drop(disk);
    let disk = DiskArchive::open(dir.path())?;
    assert_eq!(owner.reconcile(&disk)?, ChainState::Verified);
    let (number, time, hash) = owner.journal_tip().ok_or("missing tip")?;
    assert_eq!((number, time), (3, 3));
    assert_eq!(hash, *blake3::hash(&three).as_bytes());
    assert!(owner.send(&other.contact(), 2, b"old").is_err());
    let next = owner.send(&other.contact(), 5, b"new")?;
    let parsed = lotsofus_core::inspect(&next)?;
    assert_eq!((parsed.number, parsed.previous), (4, hash));
    assert_eq!(owner.reconcile(&disk)?, ChainState::Behind);
    Ok(())
}

/// Keep usable records visible and torn bytes intact without treating a damaged tail as clean.
#[test]
fn torn_tail_is_not_a_clean_checkpoint() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let (mut owner, _) = Device::register("A")?;
    let (mut fresh, _) = Device::register("B")?;
    let mut disk = DiskArchive::open(dir.path())?;
    assert_eq!(fresh.reconcile(&disk)?, ChainState::Empty);
    disk.store(&owner.send(&fresh.contact(), 1, b"test")?)?;
    drop(disk);
    let file = dir.path().join("history/1970-01-01.0001.lot");
    std::fs::OpenOptions::new()
        .append(true)
        .open(&file)?
        .write_all(&[0, 0])?;
    let before = std::fs::read(&file)?;
    let disk = DiskArchive::open(dir.path())?;
    assert_eq!(fresh.reconcile(&disk)?, ChainState::Damaged);
    assert_eq!(disk.report().indexed, 1);
    assert_eq!(std::fs::read(&file)?, before);
    Ok(())
}

/// Persist a legacy credential before any messages. Reopen across multiple scans
/// and reject a missing tip without clearing the protected high-water mark.
#[cfg(windows)]
#[test]
fn protected_windows_restart() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let slot = format!("replay-test-{}", std::process::id());
    let (mut original, _) = Device::register("A")?;
    original.remember(&slot).map_err(|_| "save")?;
    let mut disk = DiskArchive::open(dir.path())?;
    for time in 1..=17 {
        let bytes = original.send(&original.contact(), time, b"synthetic")?;
        disk.store(&bytes)?;
    }
    let expected = original.journal_tip();
    drop(original);
    let mut resumed = Device::resume(&slot)
        .map_err(|_| "read")?
        .ok_or("missing")?;
    assert_eq!(resumed.reconcile(&disk)?, ChainState::Verified);
    assert_eq!(resumed.journal_tip(), expected);
    drop(resumed);
    drop(disk);
    let mut again = Device::resume(&slot)
        .map_err(|_| "resume")?
        .ok_or("absent")?;
    let empty = DiskArchive::open(&dir.path().join("empty"))?;
    let state = again.reconcile(&empty)?;
    let repeat = again.remember(&slot);
    again.forget(&slot).map_err(|_| "forget")?;
    assert_eq!(again.journal_tip(), expected);
    assert_eq!(state, ChainState::Behind);
    assert!(repeat.is_ok());
    Ok(())
}
