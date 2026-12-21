//! Storage contract for authenticated messages.
use crate::{Error, Insert, JournalId, MemoryArchive, Metadata, inspect};
/// Rebuild and query offsets in memory.
mod disk;
/// Read and write the versioned segment format.
mod segment;
pub use disk::{Cleanup, DiskArchive, Retention};
use std::ops::RangeInclusive;

/// Distinguishes verification errors from storage failures.
#[derive(Debug, thiserror::Error)]
pub enum ArchiveError {
    /// Retention settings must be explicit and canonical to authorize cleanup.
    #[error("invalid local history setting")]
    Retention,
    /// File access or durability failure.
    #[error("archive I/O failed")]
    Io(#[from] std::io::Error),
    /// Message verification failed.
    #[error("invalid block")]
    Invalid(#[from] Error),
    /// Data differs from what was indexed.
    #[error("inconsistent archive")]
    Corrupt,
    /// Another archive instance holds the exclusive directory lock.
    #[error("archive is already open")]
    Busy,
    /// Unknown file formats must not be modified.
    #[error("unsupported archive format")]
    Unsupported,
    /// The outcome of a failed write requires replay before the next operation.
    #[error("close and reopen the archive after a failed write")]
    Reopen,
}
/// Summary of the most recent recovery scan.
#[derive(Default, Debug)]
pub struct Report {
    /// Number of unique valid records.
    pub indexed: u64,
    /// Number of damaged records.
    pub rejected: u64,
    /// Number of segments with a partial tail.
    pub incomplete: u64,
    /// Repeated copies found during replay.
    pub duplicates: u64,
    /// Signed records disagreeing with their neighbors or an existing position.
    pub conflicts: u64,
}
/// Common contract for application-level signed record storage.
pub trait Archive {
    /// Validate and add one signed record, preserving existing identities.
    /// Return the insertion outcome for signed `bytes`, or propagate validation and archive errors.
    fn store(&mut self, bytes: &[u8]) -> Result<Insert, ArchiveError>;
    /// Return up to `limit` blocks of `journal` in inclusive sequence `span`, newest first, or a read error.
    fn range(
        &self,
        journal: JournalId,
        span: RangeInclusive<u64>,
        limit: usize,
    ) -> Result<Vec<Vec<u8>>, ArchiveError>;
}

/// Compare a candidate with its position and both immediate neighbors, even on reverse arrival.
/// Compare the candidate `bytes` described by `meta` with `archive`. Return an insertion outcome or a lookup error.
fn classify(
    archive: &dyn Archive,
    meta: &Metadata<'_>,
    bytes: &[u8],
) -> Result<Insert, ArchiveError> {
    let n = meta.number;
    for old in archive.range(meta.journal, n.saturating_sub(1)..=n.saturating_add(1), 3)? {
        let other = inspect(&old)?;
        if other.number == n {
            return Ok(if bytes == old {
                Insert::Duplicate
            } else {
                Insert::Conflict
            });
        }
        let coherent = if other.number < n {
            other.timestamp <= meta.timestamp && *blake3::hash(&old).as_bytes() == meta.previous
        } else {
            meta.timestamp <= other.timestamp && *blake3::hash(bytes).as_bytes() == other.previous
        };
        if !coherent || other.sender != meta.sender {
            return Ok(Insert::Conflict);
        }
    }
    Ok(Insert::Stored)
}

/// Transfer complete LOT files between independent in-memory sessions.
impl MemoryArchive {
    /// Verify a bounded single-day LOT segment in `bytes` and return new record positions.
    /// Ignore exact duplicates. A broken frame, signature or chain leaves the archive intact.
    pub fn import_lot(&mut self, bytes: &[u8]) -> Result<Vec<(u32, u64, JournalId)>, ArchiveError> {
        if bytes.len() as u64 > segment::CAP {
            return Err(ArchiveError::Corrupt);
        }
        let mut staged = self.clone();
        let mut added = Vec::new();
        let mut day = None;
        let end = segment::scan_reader(&mut &bytes[..], bytes.len() as u64, |_, block| {
            let meta = inspect(block)?;
            let current = meta.timestamp / 86_400;
            if day.replace(current).is_some_and(|prior| prior != current) {
                return Err(ArchiveError::Corrupt);
            }
            match classify(&staged, &meta, block)? {
                Insert::Conflict => return Err(ArchiveError::Corrupt),
                Insert::Duplicate => (),
                Insert::Stored => {
                    staged.insert(meta.journal, meta.number, block);
                    added.push((meta.timestamp, meta.number, meta.journal));
                }
            }
            Ok(())
        })?;
        if end != segment::End::Clean {
            return Err(ArchiveError::Corrupt);
        }
        *self = staged;
        Ok(added)
    }

    /// Return a complete one-frame segment for signed `journal` position `number`.
    /// Never include another peer's records. Reject missing or unauthenticated positions.
    pub fn export_lot(&self, journal: JournalId, number: u64) -> Result<Vec<u8>, ArchiveError> {
        let block = self
            .journals
            .get(&journal)
            .and_then(|rows| rows.get(&number))
            .ok_or(ArchiveError::Corrupt)?;
        let meta = inspect(block)?;
        if meta.journal != journal || meta.number != number {
            return Err(ArchiveError::Corrupt);
        }
        let mut result = Vec::with_capacity(block.len() + 8);
        segment::write_frame(&mut result, true, block)?;
        Ok(result)
    }
}

/// Apply the same signed-block policy used by the durable adapter.
impl Archive for MemoryArchive {
    /// Index only authenticated records, with no silent replacement.
    /// Return the insertion outcome for signed `bytes`, or propagate validation and archive errors.
    fn store(&mut self, bytes: &[u8]) -> Result<Insert, ArchiveError> {
        let meta = inspect(bytes)?;
        let result = classify(self, &meta, bytes)?;
        if result == Insert::Stored {
            self.insert(meta.journal, meta.number, bytes);
        }
        Ok(result)
    }

    /// Copy the requested page so that callers need not hold a storage lock.
    /// Return up to `limit` blocks of `journal` in inclusive sequence `span`, newest first, or a read error.
    fn range(
        &self,
        journal: JournalId,
        span: RangeInclusive<u64>,
        limit: usize,
    ) -> Result<Vec<Vec<u8>>, ArchiveError> {
        if span.is_empty() {
            return Ok(Vec::new());
        }
        Ok(self
            .journals
            .get(&journal)
            .into_iter()
            .flat_map(|blocks| blocks.range(span.clone()).rev())
            .take(limit)
            .map(|(_, data)| data.clone())
            .collect())
    }
}

/// Exercise valid signatures on conflicting synthetic journal histories.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::Device;

    /// A signed fork must not replace a block or attach to the wrong neighbor.
    /// Return success after the assertions or propagate the fixture or operation error.
    #[test]
    fn rejects_forks_in_either_delivery_order() -> Result<(), ArchiveError> {
        let (mut author, _) = Device::register("A")?;
        let peer = author.contact();
        let first = author.send(&peer, 1, b"one")?;
        let second = author.send(&peer, 2, b"two")?;
        author.tip = None;
        let fork = author.send(&peer, 1, b"other")?;
        let mut archive = MemoryArchive::default();
        archive.store(&first)?;
        assert_eq!(archive.store(&fork)?, Insert::Conflict);
        let mut reverse = MemoryArchive::default();
        reverse.store(&second)?;
        assert_eq!(reverse.store(&fork)?, Insert::Conflict);
        let mut forward = MemoryArchive::default();
        forward.store(&fork)?;
        assert_eq!(forward.store(&second)?, Insert::Conflict);
        let start = 2;
        assert!(forward.range(author.journal(), start..=1, 1)?.is_empty());
        Ok(())
    }

    /// Keep the first verified block after a conflicting segment is copied into history.
    /// Return success after the assertions or propagate the fixture or operation error.
    #[test]
    fn replay_exposes_conflicts_without_replacing_the_first_copy() -> Result<(), ArchiveError> {
        let dir = tempfile::tempdir()?;
        let (mut author, _) = Device::register("A")?;
        let first = author.send(&author.contact(), 1, b"x")?;
        author.tip = None;
        let fork = author.send(&author.contact(), 1, b"y")?;
        let mut archive = DiskArchive::open(dir.path())?;
        archive.store(&first)?;
        assert_eq!(archive.store(&fork)?, Insert::Conflict);
        drop(archive);
        let other = dir.path().join("history/1970-01-01.0002.lot");
        segment::write_frame(&mut std::fs::File::create_new(other)?, true, &fork)?;
        let archive = DiskArchive::open(dir.path())?;
        assert_eq!(archive.report().conflicts, 1);
        assert_eq!(archive.range(author.journal(), 1..=1, 1)?, [first]);
        Ok(())
    }
}
