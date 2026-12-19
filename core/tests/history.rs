//! Local retention, partial histories and recovery using deterministic UTC boundaries.
use lotsofus_core::{
    Archive, Device, DiskArchive, Retention,
    sync::{Pull, Replica, SyncError},
};
use std::{error::Error, fs, io::Write};
use tempfile::tempdir;

/// Seconds in one UTC calendar day for the Unix timestamps used by the protocol.
const DAY: u32 = 86400;

/// Count actual downloads independently of inventory requests and check their order.
/// Pull from `source` into `local` at time `now`. Return requested timestamps and page count or a sync error.
fn recover(
    source: &Replica,
    local: &mut Replica,
    now: u64,
) -> Result<(Vec<u32>, usize), Box<dyn Error>> {
    let mut pull = Pull::default();
    let mut request = Some(pull.request());
    let mut times = Vec::new();
    let mut pages = 0;
    while let Some(q) = request {
        if q[0] == 1 {
            times.push(u32::from_be_bytes(q[1..5].try_into()?));
        } else {
            pages += 1;
        }
        assert!(pages <= 6 && times.len() <= 90);
        request = pull.advance(&source.answer(&q)?, local, now)?;
    }
    assert!(times.windows(2).all(|pair| pair[0] > pair[1]));
    Ok((times, pages))
}

/// Restore both directions from the newest day, expand in place and trim only the reader.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn recover_ninety_days_without_repeating_known_records() -> Result<(), Box<dyn Error>> {
    let origin = tempdir()?;
    let reader = tempdir()?;
    let (mut a, phrase) = Device::register("A")?;
    let (mut b, _) = Device::register("B")?;
    let (j1, j2) = (a.journal(), b.journal());
    let mut full = DiskArchive::open(origin.path())?;
    for day in 1..=90 {
        let bytes = if day % 2 == 0 {
            a.send(&b.contact(), day * DAY, b"out")?
        } else {
            b.send(&a.contact(), day * DAY, b"in")?
        };
        full.store(&bytes)?;
    }
    drop((a, b));
    let now = u64::from(90 * DAY + 1234);
    let source = Replica::new(full);
    let (mut dest, _) =
        Replica::resume(DiskArchive::open(reader.path())?, Some("7".parse()?), now)?;
    let (times, pages) = recover(&source, &mut dest, now)?;
    assert_eq!(times, (84..=90).rev().map(|n| n * DAY).collect::<Vec<_>>());
    assert_eq!(pages, 1);
    drop(dest);
    let restored = Device::recover(phrase.expose())?;
    let files = DiskArchive::open(reader.path())?;
    assert_eq!(files.report().indexed, 7);
    assert!(files.range(j1, 1..=1, 1)?.is_empty());
    assert!(restored.open(&files.range(j1, 45..=45, 1)?[0])?.as_slice() == b"out");
    assert!(restored.open(&files.range(j2, 45..=45, 1)?[0])?.as_slice() == b"in");
    let (mut dest, _) = Replica::resume(files, None, now)?;
    assert_eq!(dest.history().to_string(), "7");
    dest.set_history("30".parse()?, now)?;
    let (times, pages) = recover(&source, &mut dest, now)?;
    assert_eq!((times.len(), pages, dest.count()), (23, 2, 30));
    dest.set_history(Retention::All, now)?;
    assert_eq!(recover(&source, &mut dest, now)?.0.len(), 60);
    assert_eq!(dest.count(), 90);
    assert!(recover(&source, &mut dest, now)?.0.is_empty());
    let result = dest.set_history("7".parse()?, now)?;
    assert_eq!((result.removed, dest.count()), (83, 7));
    assert_eq!(fs::read_dir(reader.path().join("history"))?.count(), 7);
    assert_eq!(fs::read_dir(origin.path().join("history"))?.count(), 90);
    drop((dest, source));
    let reader = DiskArchive::open(reader.path())?;
    assert_eq!(
        (reader.report().indexed, reader.report().duplicates),
        (7, 0)
    );
    assert_eq!(DiskArchive::open(origin.path())?.report().indexed, 90);
    Ok(())
}

/// Apply the cutoff at midnight, including late arrivals and pending requests.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn midnight_and_in_flight_records() -> Result<(), Box<dyn Error>> {
    let source = tempdir()?;
    let local = tempdir()?;
    let (mut owner, _) = Device::register("A")?;
    let old = owner.send(&owner.contact(), DAY - 1, b"old")?;
    let new = owner.send(&owner.contact(), DAY, b"new")?;
    let mut full = Replica::new(DiskArchive::open(source.path())?);
    full.accept(&old, DAY.into())?;
    let (mut limited, _) = Replica::resume(
        DiskArchive::open(local.path())?,
        Some("1".parse()?),
        u64::from(DAY - 1),
    )?;
    let mut pull = Pull::default();
    let get = pull
        .advance(&full.answer(&[0])?, &mut limited, u64::from(DAY - 1))?
        .ok_or("missing request")?;
    limited.rollover(DAY.into())?;
    assert!(
        pull.advance(&full.answer(&get)?, &mut limited, DAY.into())?
            .is_none()
    );
    assert!(matches!(
        limited.accept(&old, DAY.into()),
        Err(SyncError::Expired)
    ));
    limited.accept(&new, DAY.into())?;
    assert_eq!(limited.count(), 1);
    assert!(limited.rollover(u64::from(2 * DAY - 1))?.is_none());
    assert_eq!(
        limited
            .rollover(u64::from(2 * DAY))?
            .ok_or("no cleanup")?
            .removed,
        1
    );
    assert_eq!(limited.answer(&[0])?, [2]);
    assert_eq!(limited.answer(&get)?, [4]);
    Ok(())
}

/// Preserve untrusted files and unrelated data even when old verified records expire.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn preserve_damaged_and_unrelated_files() -> Result<(), Box<dyn Error>> {
    let dir = tempdir()?;
    let root = dir.path();
    let (mut owner, _) = Device::register("A")?;
    let old = owner.send(&owner.contact(), 1, b"x")?;
    DiskArchive::open(root)?.store(&old)?;
    let path = root.join("history/1970-01-01.0001.lot");
    fs::OpenOptions::new()
        .append(true)
        .open(&path)?
        .write_all(&[0])?;
    let original = fs::read(&path)?;
    fs::write(root.join("history/notes.txt"), b"keep")?;
    fs::write(root.join("contact"), b"keep")?;
    let (mut archive, summary) =
        Replica::resume(DiskArchive::open(root)?, Some("1".parse()?), DAY.into())?;
    assert_eq!(summary.preserved, 1);
    assert_eq!(archive.count(), 0);
    assert_eq!(fs::read(&path)?, original);
    assert_eq!(fs::read(root.join("history/notes.txt"))?, b"keep");
    assert_eq!(fs::read(root.join("contact"))?, b"keep");
    archive.set_history(Retention::All, DAY.into())?;
    assert_eq!(archive.count(), 1);
    Ok(())
}

/// Invalid or truncated settings must never initiate deletion.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn invalid_policy_fails_closed() -> Result<(), Box<dyn Error>> {
    let dir = tempdir()?;
    for value in ["", "0", "-1", "1.5", "3d", "+7", "01", "4294967296"] {
        assert!(value.parse::<Retention>().is_err());
    }
    assert_eq!("all".parse::<Retention>()?, Retention::All);
    assert_eq!("90".parse::<Retention>()?.cutoff(100), 0);
    assert_eq!(
        "7".parse::<Retention>()?.cutoff(u64::from(DAY * 90)),
        u64::from(DAY * 84)
    );
    let (mut owner, _) = Device::register("A")?;
    let block = owner.send(&owner.contact(), 1, b"x")?;
    DiskArchive::open(dir.path())?.store(&block)?;
    fs::write(dir.path().join("history-days"), b"1")?;
    assert!(Replica::resume(DiskArchive::open(dir.path())?, None, DAY.into()).is_err());
    assert_eq!(DiskArchive::open(dir.path())?.report().indexed, 1);
    Ok(())
}

/// Reuse the first free part after shrinking and expanding, even with a torn earlier file.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn reexpand_keeps_only_surviving_part_numbers() -> Result<(), Box<dyn Error>> {
    for torn in [false, true] {
        let dir = tempdir()?;
        let root = dir.path();
        let (mut owner, _) = Device::register("A")?;
        let block = owner.send(&owner.contact(), 1, b"one")?;
        let first = root.join("history/1970-01-01.0001.lot");
        if torn {
            fs::create_dir(root.join("history"))?;
            fs::write(&first, b"LO")?;
        }
        let mut replica = Replica::new(DiskArchive::open(root)?);
        replica.accept(&block, DAY.into())?;
        let path = if torn {
            root.join("history/1970-01-01.0002.lot")
        } else {
            first.clone()
        };
        let bytes = fs::read(&path)?;
        let result = replica.set_history("1".parse()?, DAY.into())?;
        assert_eq!(result.removed, 1);
        assert!(!path.exists());
        replica.set_history(Retention::All, DAY.into())?;
        replica.accept(&block, DAY.into())?;
        assert!(
            path.exists(),
            "part sequence must match the surviving files"
        );
        assert_eq!(fs::read(path)?, bytes);
        if torn {
            assert_eq!(fs::read(first)?, b"LO");
        }
    }
    Ok(())
}

/// Reject complete but corrupted records and excessively long settings during cleanup.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn preserve_bad_signature_and_reject_long_preference() -> Result<(), Box<dyn Error>> {
    let dir = tempdir()?;
    let root = dir.path();
    let (mut owner, _) = Device::register("A")?;
    let block = owner.send(&owner.contact(), 1, b"one")?;
    DiskArchive::open(root)?.store(&block)?;
    let path = root.join("history/1970-01-01.0001.lot");
    let mut bytes = fs::read(&path)?;
    bytes[10] ^= 1;
    fs::write(&path, &bytes)?;
    let (archive, report) =
        Replica::resume(DiskArchive::open(root)?, Some("1".parse()?), DAY.into())?;
    assert_eq!(report.preserved, 1);
    drop(archive);
    fs::write(root.join("history-days"), b"123456789012345\n")?;
    assert!(Replica::resume(DiskArchive::open(root)?, None, DAY.into()).is_err());
    assert_eq!(fs::read(path)?, bytes);
    Ok(())
}
