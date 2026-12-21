//! LOT v1 framing. A segment contains unmodified signed block-v2 records.
use super::ArchiveError;
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::Path,
};

/// The file signature includes the segment version byte.
const MAGIC: &[u8; 4] = b"LOT\x01";
/// A signed block has two bounded variable length fields.
const MAX: usize = 176 + 255 + 65535;
/// Bound startup memory and file size independently of the claimed record sizes.
pub(super) const CAP: u64 = 8 * 1024 * 1024;

/// UTC date derived only from a verified unsigned Unix timestamp.
/// Return the UTC date of Unix seconds `timestamp` or a calendar conversion error.
pub(super) fn day(timestamp: u32) -> Result<String, ArchiveError> {
    let dt = time::OffsetDateTime::from_unix_timestamp(i64::from(timestamp))
        .map_err(|_| ArchiveError::Corrupt)?;
    Ok(dt.date().to_string())
}

/// Result of scanning one bounded segment.
#[derive(PartialEq, Eq)]
pub(super) enum End {
    /// EOF immediately after a complete frame.
    Clean,
    /// An interrupted append left part of a header or record.
    Incomplete,
    /// Framing is invalid, so the next record cannot be located safely.
    Damaged,
}

/// Return bounded file contents from `path` or a size or I/O error.
pub(super) fn read(path: &Path) -> Result<Vec<u8>, ArchiveError> {
    let mut bytes = Vec::new();
    File::open(path)?.take(CAP + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > CAP {
        return Err(ArchiveError::Corrupt);
    }
    Ok(bytes)
}

/// Pass every complete record to the indexer, preserving the original file on any error.
/// Scan segment `bytes` and call `visit` with each payload offset and slice.
/// Return the end condition or propagate an unsupported format or visitor error.
pub(super) fn scan(
    bytes: &[u8],
    mut visit: impl FnMut(usize, &[u8]) -> Result<(), ArchiveError>,
) -> Result<End, ArchiveError> {
    if bytes.len() < 4 && MAGIC.starts_with(bytes) {
        return Ok(End::Incomplete);
    }
    let Some(mut remaining) = bytes.strip_prefix(MAGIC) else {
        return Err(ArchiveError::Unsupported);
    };
    while !remaining.is_empty() {
        let Some((length, tail)) = remaining.split_first_chunk::<4>() else {
            return Ok(End::Incomplete);
        };
        let size = u32::from_be_bytes(*length) as usize;
        if !(494..=MAX).contains(&size) {
            return Ok(End::Damaged);
        }
        let Some((record, rest)) = tail.split_at_checked(size) else {
            return Ok(End::Incomplete);
        };
        visit(bytes.len() - tail.len(), record)?;
        remaining = rest;
    }
    Ok(End::Clean)
}

/// Write an optional header for a `fresh` stream and one verified `record` to `writer`.
/// Return after writing the complete frame or propagate a length or I/O error.
pub(super) fn write_frame(
    writer: &mut impl Write,
    fresh: bool,
    record: &[u8],
) -> Result<(), ArchiveError> {
    if fresh {
        writer.write_all(MAGIC)?;
    }
    let size = u32::try_from(record.len()).map_err(|_| ArchiveError::Corrupt)?;
    writer.write_all(&size.to_be_bytes())?;
    writer.write_all(record)?;
    Ok(())
}

/// Persist a frame at exactly the expected offset before exposing it in memory.
/// Append `record` at `path` only when the file size matches `expected`.
/// Return the payload offset after flush or an error on mismatch or I/O failure.
pub(super) fn append(path: &Path, expected: u64, record: &[u8]) -> Result<u64, ArchiveError> {
    let fresh = expected == 0;
    let mut file = OpenOptions::new()
        .append(true)
        .create_new(fresh)
        .open(path)?;
    if file.metadata()?.len() != expected {
        return Err(ArchiveError::Corrupt);
    }
    write_frame(&mut file, fresh, record)?;
    let offset = expected + if fresh { 8 } else { 4 };
    file.sync_all()?;
    #[cfg(unix)]
    if fresh {
        File::open(path.parent().ok_or(ArchiveError::Corrupt)?)?.sync_all()?;
    }
    Ok(offset)
}
