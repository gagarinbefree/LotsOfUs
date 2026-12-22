//! Rebuild the volatile index from signed LOT segments under a single writer lock.
/// Stage and publish complete segment revisions.
mod commit;
/// Persistent local preferences and safe expiration of complete UTC segments.
mod retention;
use super::{Archive, ArchiveError, Insert, JournalId, Report, classify, inspect, segment};
pub use retention::{Cleanup, Retention};
use std::sync::Arc;
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    ops::RangeInclusive,
    path::{Path, PathBuf},
};

/// Only offsets, lengths and digests live in RAM. The path is shared by the entire segment.
struct Position {
    /// Immutable path of the source segment.
    file: Arc<Path>,
    /// Byte offset of the signed record after the frame prefix.
    offset: u32,
    /// Length of the signed bytes.
    size: u32,
    /// Public participant IDs for filtering before opening a message.
    participants: Arc<[JournalId; 2]>,
    /// Signed UTC time used for global newest-first ordering.
    timestamp: u32,
    /// Detect changes between initial verification and a subsequent read.
    digest: [u8; 32],
}

/// Read only the requested frame, checking the cached length and hash.
impl Position {
    /// Return the original signed bytes without holding an open file between calls.
    /// Return the bytes at this offset or an error if the segment changed or cannot be read.
    fn read(&self) -> Result<Vec<u8>, ArchiveError> {
        let mut file = File::open(&self.file)?;
        let mut header = [0; 4];
        file.read_exact(&mut header)?;
        if &header != segment::MAGIC {
            return Err(ArchiveError::Corrupt);
        }
        file.seek(SeekFrom::Start(u64::from(self.offset) - 4))?;
        let mut prefix = [0; 4];
        file.read_exact(&mut prefix)?;
        if u32::from_be_bytes(prefix) != self.size {
            return Err(ArchiveError::Corrupt);
        }
        let mut record = vec![0; self.size as usize];
        file.read_exact(&mut record)?;
        if blake3::hash(&record).as_bytes() != &self.digest {
            return Err(ArchiveError::Corrupt);
        }
        Ok(record)
    }
}

/// Last segment number and writable byte length for one UTC day.
#[derive(Default)]
struct Tail {
    /// Last sequence in the day, starting at one on disk.
    part: u32,
    /// Full capacity seals damaged tails without rewriting them.
    size: u64,
    /// Digest of the complete writable part at its last successful scan or commit.
    digest: Option<blake3::Hash>,
    /// Path of the append target, shared across its index entries.
    file: Option<Arc<Path>>,
}

/// Single-writer local archive. Opening it validates the files and rebuilds the in-memory index.
pub struct DiskArchive {
    /// History path owned by this archive.
    history: PathBuf,
    /// Order positions by device and by the full unsigned sequence number.
    index: BTreeMap<JournalId, BTreeMap<u64, Position>>,
    /// Keep the exclusive lock alive until all handles are released.
    _lock: File,
    /// Next append location for each known day.
    tails: BTreeMap<String, Tail>,
    /// Replay statistics, including damaged input that could not be indexed.
    report: Report,
    /// A failed append can leave a complete but unindexed record.
    dirty: bool,
}

/// Reject noncanonical segment names before indexing files.
/// Parse segment file `name` and return its UTC day and part number, rejecting malformed names.
fn parts(name: &str) -> Result<(time::Date, u32), ArchiveError> {
    let fail = || ArchiveError::Corrupt;
    let (date, part) = name
        .strip_suffix(".lot")
        .and_then(|s| s.split_once('.'))
        .ok_or_else(fail)?;
    let (year, rest) = date.split_once('-').ok_or_else(fail)?;
    let (month, day) = rest.split_once('-').ok_or_else(fail)?;
    let year = year.parse().map_err(|_| fail())?;
    let month = month
        .parse::<u8>()
        .map_err(|_| fail())?
        .try_into()
        .map_err(|_| fail())?;
    let day = day.parse().map_err(|_| fail())?;
    let parsed = time::Date::from_calendar_date(year, month, day).map_err(|_| fail())?;
    if parsed.to_string() != date || !(1970..=2106).contains(&year) {
        return Err(fail());
    }
    let n = part.parse::<u32>().map_err(|_| fail())?;
    if n == 0 || format!("{n:04}") != part {
        return Err(fail());
    }
    Ok((parsed, n))
}

/// Stream the segment at `path` into `visit` in physical order. Return the
/// framing state, original length and optional digest for a writable part.
/// Reject changes in file length during verification and propagate read errors.
fn scan_file(
    path: &Path,
    mut visit: impl FnMut(usize, &[u8]) -> Result<(), ArchiveError>,
) -> Result<(segment::End, u64, Option<blake3::Hash>), ArchiveError> {
    let file = File::open(path)?;
    let length = file.metadata()?.len();
    let mut reader = std::io::BufReader::new(&file);
    let mut hasher = (length < commit::TARGET).then(blake3::Hasher::new);
    if let Some(hash) = &mut hasher {
        hash.update(segment::MAGIC);
    }
    let end = segment::scan_reader(&mut reader, length, |offset, record| {
        if let Some(hash) = &mut hasher {
            segment::write_frame(hash, false, record)?;
        }
        visit(offset, record)
    })?;
    if file.metadata()?.len() != length {
        return Err(ArchiveError::Corrupt);
    }
    let digest = hasher.map(|hash| hash.finalize());
    Ok((end, length, digest))
}

/// Keep all index lifecycle operations under one directory lock.
impl DiskArchive {
    /// Open an archive without creating or consulting a persistent index.
    /// Lock the archive at `root` and return its rebuilt view, or a lock, format or I/O error.
    pub fn open(root: &Path) -> Result<Self, ArchiveError> {
        let history = root.join("history");
        fs::create_dir_all(&history)?;
        if !fs::symlink_metadata(&history)?.is_dir() {
            return Err(ArchiveError::Corrupt);
        }

        let lock_path = root.join(".lot-archive.lock");

        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)?;
        lock.try_lock().map_err(|_| ArchiveError::Busy)?;
        let mut archive = Self {
            history,
            index: BTreeMap::new(),
            _lock: lock,
            tails: BTreeMap::new(),
            report: Report::default(),
            dirty: false,
        };
        archive.rebuild()?;
        Ok(archive)
    }

    /// The count of indexed records includes subsequent successful writes.
    /// Return the current scan counters by reference.
    pub fn report(&self) -> &Report {
        &self.report
    }

    /// Return (UTC seconds, number, journal) in descending order for `account` at or after
    /// `cutoff`. These public candidates still require successful decryption by the reader.
    pub fn messages_for(&self, account: [u8; 32], cutoff: u64) -> Vec<(u32, u64, JournalId)> {
        self.candidates(account, None, cutoff)
    }

    /// Return newest-first candidates for exactly `account` and `peer` at or after
    /// `cutoff`, skipping unrelated offsets before disk access or decryption.
    pub fn messages_with(
        &self,
        account: JournalId,
        peer: JournalId,
        cutoff: u64,
    ) -> Vec<(u32, u64, JournalId)> {
        self.candidates(account, Some(peer), cutoff)
    }

    /// Select visible records for `account` since `cutoff`. When `peer` is set,
    /// require the exact pair in either direction, including self-addressed records.
    fn candidates(
        &self,
        account: JournalId,
        peer: Option<JournalId>,
        cutoff: u64,
    ) -> Vec<(u32, u64, JournalId)> {
        let mut keys = Vec::new();
        for (&journal, rows) in &self.index {
            for (&number, pos) in rows {
                if u64::from(pos.timestamp) >= cutoff
                    && match peer {
                        None => pos.participants.contains(&account),
                        Some(id) => {
                            *pos.participants == [account, id] || *pos.participants == [id, account]
                        }
                    }
                {
                    keys.push((pos.timestamp, number, journal));
                }
            }
        }
        keys.sort_unstable_by(|a, b| b.cmp(a));
        keys
    }

    /// Stream verified inventory metadata without exposing storage paths.
    /// Return an iterator over timestamp, sequence, journal and digest for each indexed block.
    pub(crate) fn inventory(&self) -> impl Iterator<Item = (u32, u64, JournalId, [u8; 32])> + '_ {
        self.index.iter().flat_map(|(&journal, rows)| {
            rows.iter()
                .map(move |(&n, pos)| (pos.timestamp, n, journal, pos.digest))
        })
    }

    /// Index the first valid copy of each position in deterministic segment order.
    /// Refresh the in-memory table and return success or the first fatal scan error.
    fn rebuild(&mut self) -> Result<(), ArchiveError> {
        let mut paths = Vec::new();
        for entry in fs::read_dir(&self.history)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().is_none_or(|ext| ext != "lot") {
                continue;
            }
            if !entry.file_type()?.is_file() {
                return Err(ArchiveError::Corrupt);
            }
            let name = entry
                .file_name()
                .into_string()
                .map_err(|_| ArchiveError::Corrupt)?;
            let (date, part) = parts(&name)?;
            paths.push((date, part));
        }
        paths.sort_unstable();
        for (date, part) in paths {
            let day = date.to_string();
            let file: Arc<Path> = self.history.join(format!("{day}.{part:04}.lot")).into();
            let warnings = (self.report.rejected, self.report.conflicts);
            let (end, length, digest) = scan_file(&file, |offset, record| {
                let Ok(meta) = inspect(record) else {
                    self.report.rejected += 1;
                    return Ok(());
                };
                if segment::day(meta.timestamp)? != day {
                    self.report.rejected += 1;
                    return Ok(());
                }
                match classify(self, &meta, record)? {
                    Insert::Stored => self.index(&meta, record, file.clone(), offset as u64)?,
                    Insert::Duplicate => self.report.duplicates += 1,
                    Insert::Conflict => self.report.conflicts += 1,
                }
                Ok(())
            })?;
            let size = match end {
                segment::End::Clean
                    if warnings == (self.report.rejected, self.report.conflicts) =>
                {
                    length
                }
                segment::End::Clean => segment::CAP,
                segment::End::Incomplete => {
                    self.report.incomplete += 1;
                    segment::CAP
                }
                segment::End::Damaged => {
                    self.report.rejected += 1;
                    segment::CAP
                }
            };
            self.tails.insert(
                day,
                Tail {
                    part,
                    size,
                    digest: digest.filter(|_| size < commit::TARGET),
                    file: Some(file),
                },
            );
        }
        Ok(())
    }

    /// Store offsets, never plaintext. Call only for a complete and authenticated block.
    /// Record `meta` and a digest of `bytes` at the payload `offset` in `file`. Return an error on size overflow.
    fn index(
        &mut self,
        meta: &crate::Metadata<'_>,
        bytes: &[u8],
        file: Arc<Path>,
        offset: u64,
    ) -> Result<(), ArchiveError> {
        let rows = self.index.entry(meta.journal).or_default();
        let pair = [meta.sender.id(), meta.recipient];
        // Reuse a matching pair for consecutive messages without a global account table.
        let participants = rows
            .last_key_value()
            .filter(|(_, position)| *position.participants == pair)
            .map_or_else(
                || Arc::new(pair),
                |(_, position)| position.participants.clone(),
            );
        let position = Position {
            timestamp: meta.timestamp,
            participants,
            file,
            offset: u32::try_from(offset).map_err(|_| ArchiveError::Corrupt)?,
            size: u32::try_from(bytes.len()).map_err(|_| ArchiveError::Corrupt)?,
            digest: *blake3::hash(bytes).as_bytes(),
        };
        rows.insert(meta.number, position);
        self.report.indexed += 1;
        Ok(())
    }

    /// Return a replay requirement after any uncertain filesystem mutation.
    pub(crate) fn ensure_ready(&self) -> Result<(), ArchiveError> {
        if self.dirty {
            Err(ArchiveError::Reopen)
        } else {
            Ok(())
        }
    }

    /// Select a segment, flush it and only then advance the index.
    /// Write `bytes` to the day identified by `meta`. Return success after indexing or propagate a storage error.
    fn persist(&mut self, meta: &crate::Metadata<'_>, bytes: &[u8]) -> Result<(), ArchiveError> {
        let day = segment::day(meta.timestamp)?;
        let tail = self.tails.entry(day.clone()).or_default();
        if tail.part == 0 || tail.size + 4 + bytes.len() as u64 > commit::TARGET {
            tail.part = tail.part.checked_add(1).ok_or(ArchiveError::Corrupt)?;
            tail.digest = None;
            tail.file = Some(
                self.history
                    .join(format!("{day}.{:04}.lot", tail.part))
                    .into(),
            );
        }
        let file = tail.file.clone().ok_or(ArchiveError::Corrupt)?;
        let (offset, digest) = commit::append(&file, tail.digest, bytes)?;
        tail.digest = Some(digest);
        tail.size = offset + bytes.len() as u64;
        self.index(meta, bytes, file, offset)
    }
}

/// Signed record access through the in-memory index.
impl Archive for DiskArchive {
    /// Never acknowledge a block until the append and index update succeed.
    /// Validate signed `bytes` and return their insertion outcome or a validation or storage error.
    fn store(&mut self, bytes: &[u8]) -> Result<Insert, ArchiveError> {
        self.ensure_ready()?;
        let meta = inspect(bytes)?;
        let result = classify(self, &meta, bytes)?;
        if result == Insert::Stored {
            self.dirty = true;
            self.persist(&meta, bytes)?;
            self.dirty = false;
        }
        Ok(result)
    }

    /// Recheck the stored digest and frame size before returning a record.
    /// Read `journal` over inclusive sequence `span` and return at most `limit` records in descending order or an I/O error.
    fn range(
        &self,
        journal: JournalId,
        span: RangeInclusive<u64>,
        limit: usize,
    ) -> Result<Vec<Vec<u8>>, ArchiveError> {
        self.ensure_ready()?;
        let Some(positions) = self.index.get(&journal) else {
            return Ok(Vec::new());
        };
        if span.is_empty() {
            return Ok(Vec::new());
        }
        positions
            .range(span)
            .rev()
            .take(limit)
            .map(|(_, pos)| pos.read())
            .collect()
    }
}

/// Keep the in-memory position compact on both 32-bit and 64-bit targets.
#[cfg(test)]
mod tests {
    use super::*;

    /// Verify that growth during a scan invalidates its snapshot. Return any
    /// setup failure without consulting a real archive.
    #[test]
    fn growth_during_replay_is_rejected() -> Result<(), ArchiveError> {
        use std::io::Write;
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("part.lot");
        segment::write_frame(&mut File::create_new(&path)?, true, &[1; 494])?;
        let result = scan_file(&path, |_, _| {
            File::options().append(true).open(&path)?.write_all(&[0])?;
            Ok(())
        });
        assert!(matches!(result, Err(ArchiveError::Corrupt)));
        Ok(())
    }

    /// Check participant sharing and exact account filters across a recipient
    /// change, replay and a new append. Return fixture or archive errors.
    #[test]
    fn shared_participants_preserve_filters() -> Result<(), ArchiveError> {
        use crate::Device;
        let dir = tempfile::tempdir()?;
        let (mut owner, _) = Device::register("A")?;
        let (first, _) = Device::register("B")?;
        let (second, _) = Device::register("C")?;
        let mut disk = DiskArchive::open(dir.path())?;
        for time in 1..=2 {
            disk.store(&owner.send(&first.contact(), time, b"a")?)?;
        }
        let path = dir.path().join("history/1970-01-01.0001.lot");
        let before = fs::read(&path)?;
        drop(disk);
        let mut disk = DiskArchive::open(dir.path())?;
        disk.store(&owner.send(&second.contact(), 3, b"b")?)?;
        assert!(fs::read(path)?.starts_with(&before));
        let id = owner.journal();
        let rows = &disk.index[&id];
        assert!(Arc::ptr_eq(&rows[&1].participants, &rows[&2].participants));
        assert_eq!(
            disk.messages_for(first.contact().id(), 0),
            [(2, 2, id), (1, 1, id)]
        );
        assert_eq!(disk.messages_for(second.contact().id(), 0), [(3, 3, id)]);
        assert_eq!(
            disk.messages_for(owner.contact().id(), 2),
            [(3, 3, id), (2, 2, id)]
        );
        Ok(())
    }

    /// Bound the inline cost per B-tree slot, including unused capacity.
    #[test]
    fn compact_index_position() {
        assert!(std::mem::size_of::<Position>() <= 80);
    }
}
