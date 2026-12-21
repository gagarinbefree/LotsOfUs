//! Commit a bounded, verified LOT part without modifying its live bytes in place.
use super::{ArchiveError, File, Path, fs, segment};
use std::io::{Read, Write};

/// Bound the extra space and write amplification of replacing the active part.
/// Larger LOT v1 files remain readable up to the format's 8 MiB limit.
pub(super) const TARGET: u64 = 128 * 1024;

/// Return the full replacement image at `path` only within the smaller write
/// budget. Propagate read errors and reject an oversized or growing file.
fn read_image(path: &Path) -> Result<Vec<u8>, ArchiveError> {
    let mut image = Vec::new();
    File::open(path)?.take(TARGET + 1).read_to_end(&mut image)?;
    if image.len() as u64 > TARGET {
        return Err(ArchiveError::Corrupt);
    }
    Ok(image)
}

/// Read the regular file at `path` within the replacement budget. Return its
/// bytes only when they still match the last verified `expected` digest.
fn checked_part(path: &Path, expected: blake3::Hash) -> Result<Vec<u8>, ArchiveError> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.len() > TARGET {
        return Err(ArchiveError::Corrupt);
    }
    let bytes = read_image(path)?;
    if blake3::hash(&bytes) != expected {
        return Err(ArchiveError::Corrupt);
    }
    Ok(bytes)
}

/// Extend the verified part at `path` with signed `record`. An absent `previous`
/// digest starts a new part. Return its payload offset and the new file digest.
/// Reject changes to an open segment before copying it into the next revision.
pub(super) fn append(
    path: &Path,
    previous: Option<blake3::Hash>,
    record: &[u8],
) -> Result<(u64, blake3::Hash), ArchiveError> {
    let mut image = match previous {
        Some(expected) => checked_part(path, expected)?,
        None => Vec::new(),
    };
    segment::write_frame(&mut image, previous.is_none(), record)?;
    let offset = (image.len() - record.len()) as u64;
    let digest = blake3::hash(&image);
    publish(
        path,
        previous,
        |file| {
            file.write_all(&image)?;
            Ok(())
        },
        digest,
    )?;
    Ok((offset, digest))
}

/// Stage `write` in the same directory as `path`. Verify the staged `digest`
/// after sync and recheck the `previous` digest just before replacement.
/// If no prior part was recorded, require an unused destination.
/// Return success after publication or a storage error requiring replay.
fn publish(
    path: &Path,
    previous: Option<blake3::Hash>,
    write: impl FnOnce(&mut File) -> Result<(), ArchiveError>,
    digest: blake3::Hash,
) -> Result<(), ArchiveError> {
    let parent = path.parent().ok_or(ArchiveError::Corrupt)?;
    if !fs::symlink_metadata(parent)?.is_dir() {
        return Err(ArchiveError::Corrupt);
    }
    let mut staged = tempfile::Builder::new()
        .prefix(".lot-stage-")
        .tempfile_in(parent)?;
    write(staged.as_file_mut())?;
    staged.as_file().sync_all()?;
    if blake3::hash(&read_image(staged.path())?) != digest {
        return Err(ArchiveError::Corrupt);
    }
    if let Some(expected) = previous {
        checked_part(path, expected)?;
        staged.persist(path)
    } else {
        staged.persist_noclobber(path)
    }
    .map_err(|error| error.error)?;
    #[cfg(unix)]
    File::open(parent)?.sync_all()?;
    Ok(())
}

/// Inject errors and process termination at the file write boundary.
#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::ErrorKind, process::Command};

    /// Keep a newer source file when it changes during staging. Return success
    /// after verifying both the live data and cleanup of the private copy.
    #[test]
    fn concurrent_change_survives_staging() -> Result<(), ArchiveError> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("part.lot");
        fs::write(&path, b"old")?;
        let result = publish(
            &path,
            Some(blake3::hash(b"old")),
            |file| {
                file.write_all(b"staged")?;
                fs::write(&path, b"new")?;
                Ok(())
            },
            blake3::hash(b"staged"),
        );
        assert!(matches!(result, Err(ArchiveError::Corrupt)));
        assert_eq!(fs::read(path)?, b"new");
        Ok(())
    }

    /// Reject mismatched staged data and unexpected existing files. Return any
    /// fixture error and require that both failures leave the original intact.
    #[test]
    fn staged_damage_and_new_part_collision_are_safe() -> Result<(), ArchiveError> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("part.lot");
        fs::write(&path, b"original")?;
        let bad = publish(
            &path,
            Some(blake3::hash(b"original")),
            |_| Ok(()),
            blake3::hash(b"expected"),
        );
        assert!(matches!(bad, Err(ArchiveError::Corrupt)));
        let collision = publish(&path, None, |_| Ok(()), blake3::hash(b""));
        assert!(matches!(collision, Err(ArchiveError::Io(_))));
        assert_eq!(fs::read(path)?, b"original");
        assert!(matches!(
            checked_part(dir.path(), blake3::hash(b"")),
            Err(ArchiveError::Corrupt)
        ));
        Ok(())
    }

    /// Keep a full disk from publishing a partial first or subsequent frame.
    /// Return setup or verification errors for the isolated file.
    #[test]
    fn full_disk_preserves_committed_bytes() -> Result<(), ArchiveError> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("part.lot");
        for old in [b"".as_slice(), b"LOT\x01"] {
            if !old.is_empty() {
                fs::write(&path, old)?;
            }
            for cut in [0, 1, 3, 4, 7, 37] {
                let result = publish(
                    &path,
                    (!old.is_empty()).then(|| blake3::hash(old)),
                    |file| {
                        file.write_all(&[0; 37][..cut])?;
                        Err(std::io::Error::from(ErrorKind::StorageFull).into())
                    },
                    blake3::hash(old),
                );
                assert!(
                    matches!(result, Err(ArchiveError::Io(e)) if e.kind() == ErrorKind::StorageFull)
                );
                if old.is_empty() {
                    assert!(!path.exists());
                } else {
                    assert_eq!(fs::read(&path)?, old);
                }
            }
        }
        assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        Ok(())
    }

    /// Exit a child before publication without running destructors. Return success
    /// only when the parent reopens the original archive and appends exactly once.
    #[test]
    fn interrupted_process_preserves_segment() -> Result<(), ArchiveError> {
        use crate::{Archive, Device, DiskArchive, Insert};
        if std::env::var_os("LOTSOFUS_CHILD_WRITER").is_some() {
            let path = Path::new("history/1970-01-01.0001.lot");
            let _lock = DiskArchive::open(Path::new("."))?;
            return publish(
                path,
                Some(blake3::hash(&fs::read(path)?)),
                |file| {
                    file.write_all(&[0, 0, 2])?;
                    file.sync_all()?;
                    std::process::exit(73)
                },
                blake3::hash(b"unused"),
            );
        }
        let dir = tempfile::tempdir()?;
        let (mut owner, _) = Device::register("A")?;
        let first = owner.send(&owner.contact(), 1, b"a")?;
        let second = owner.send(&owner.contact(), 2, b"b")?;
        DiskArchive::open(dir.path())?.store(&first)?;
        let status = Command::new(std::env::current_exe()?)
            .arg("interrupted_process_preserves_segment")
            .current_dir(dir.path())
            .env("LOTSOFUS_CHILD_WRITER", "1")
            .status()?;
        assert_eq!(status.code(), Some(73));
        let mut disk = DiskArchive::open(dir.path())?;
        assert_eq!(disk.report().incomplete, 0);
        assert_eq!(disk.store(&second)?, Insert::Stored);
        assert_eq!(disk.store(&second)?, Insert::Duplicate);
        assert_eq!(disk.range(owner.journal(), 1..=2, 2)?, [second, first]);
        Ok(())
    }
}
