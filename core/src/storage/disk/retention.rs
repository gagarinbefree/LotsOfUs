//! Apply a user-selected window to a local archive without any network side effects.
use super::{ArchiveError, DiskArchive, parts, segment};
use std::{
    collections::BTreeSet,
    fmt, fs,
    io::{ErrorKind, Read, Write},
    num::NonZeroU32,
    path::Path,
    str::FromStr,
};

/// Signed timestamps are Unix seconds and segments cover whole UTC calendar days.
const DAY: u64 = 86400;

/// The only persisted setting is a number of days or the explicit unlimited mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Retention {
    /// Keep all available messages, including archives created by older clients.
    #[default]
    All,
    /// Include today and the preceding N minus one UTC dates.
    Days(NonZeroU32),
}

/// Compute a lower bound from the local clock alone.
impl Retention {
    /// Return the first included second, saturating at the Unix epoch.
    /// Return the first accepted UTC second at local time `now`, or zero for unrestricted history.
    pub fn cutoff(self, now: u64) -> u64 {
        match self {
            Self::All => 0,
            Self::Days(n) => (now / DAY).saturating_sub(u64::from(n.get() - 1)) * DAY,
        }
    }
}

/// Parse both CLI arguments and local preferences with identical rules.
impl FromStr for Retention {
    /// Zero, invalid numbers and malformed preferences must never select a short window.
    type Err = ArchiveError;

    /// Require canonical positive decimal digits or the literal all.
    /// Parse `s` as unlimited history or positive days. Return a policy or a settings error.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s == "all" {
            return Ok(Self::All);
        }
        if s.starts_with('0') || !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(ArchiveError::Retention);
        }
        Ok(Self::Days(s.parse().map_err(|_| ArchiveError::Retention)?))
    }
}

/// Serialize the same local choice for diagnostics and atomic persistence.
impl fmt::Display for Retention {
    /// Write only the canonical token without any archive data.
    /// Write the policy to formatter `f` and return its formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::All => f.write_str("all"),
            Self::Days(days) => days.fmt(f),
        }
    }
}

/// File counts for one expiration pass, independent of the number of messages per file.
#[derive(Default, Debug)]
pub struct Cleanup {
    /// Whole segments removed from this archive.
    pub removed: usize,
    /// Old files kept because their contents could not be verified safely.
    pub preserved: usize,
}

/// Access preferences and remove only known, verified, expired segment files under the archive lock.
impl DiskArchive {
    /// Locate the archive root without traversing any additional directory components.
    /// Return the archive directory or a corruption error if its parent is missing.
    fn root(&self) -> Result<&Path, ArchiveError> {
        self.history.parent().ok_or(ArchiveError::Corrupt)
    }

    /// Missing settings mean unlimited history. A partial write is never a valid preference.
    /// Return the saved policy or unlimited history when absent. Reject unreadable or malformed settings.
    pub fn history_setting(&self) -> Result<Retention, ArchiveError> {
        let path = self.root()?.join("history-days");
        match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Retention::All),
            Ok(meta) if meta.is_file() && meta.len() <= 11 => {}
            _ => return Err(ArchiveError::Retention),
        }
        let mut data = String::new();
        fs::File::open(path)?.take(12).read_to_string(&mut data)?;
        data.strip_suffix('\n')
            .ok_or(ArchiveError::Retention)?
            .parse()
    }

    /// Finish and replace the preference before any old segment becomes eligible for removal.
    /// Persist policy `value` and return success or a write error.
    pub(crate) fn save_history(&self, value: Retention) -> Result<(), ArchiveError> {
        let root = self.root()?;
        let mut file = tempfile::NamedTempFile::new_in(root)?;
        writeln!(file, "{value}")?;
        file.as_file().sync_all()?;
        file.persist(root.join("history-days"))
            .map_err(|err| err.error)?;
        #[cfg(unix)]
        fs::File::open(root)?.sync_all()?;
        Ok(())
    }

    /// Recheck frame boundaries and each digest against the verified scan before unlinking.
    /// Return whether the entire segment `path` belongs to `day` and predates `cutoff`, or a scan error.
    fn can_expire(&self, path: &Path, day: &str, cutoff: u64) -> Result<bool, ArchiveError> {
        let bytes = segment::read(path)?;
        let mut safe = true;
        let end = segment::scan(&bytes, |_, record| {
            let Ok(meta) = super::inspect(record) else {
                safe = false;
                return Ok(());
            };
            let known = self
                .index
                .get(&meta.journal)
                .and_then(|rows| rows.get(&meta.number));
            safe &= u64::from(meta.timestamp) < cutoff
                && segment::day(meta.timestamp)? == day
                && known.is_some_and(|p| p.digest == *blake3::hash(record).as_bytes());
            Ok(())
        })?;
        Ok(safe && end == segment::End::Clean)
    }

    /// Never remove a directory, symlink, partial segment or unrelated application file.
    /// Drop eligible history before UTC second `cutoff` and return cleanup counts or an archive error.
    pub(crate) fn expire(&mut self, cutoff: u64) -> Result<Cleanup, ArchiveError> {
        if self.dirty {
            return Err(ArchiveError::Reopen);
        }
        let mut stats = Cleanup::default();
        if cutoff == 0 {
            return Ok(stats);
        }
        if !fs::symlink_metadata(&self.history)?.is_dir() {
            return Err(ArchiveError::Corrupt);
        }
        let first = segment::day(u32::try_from(cutoff).map_err(|_| ArchiveError::Retention)?)?;
        let mut expired = BTreeSet::new();
        let mut surviving = std::collections::BTreeMap::<String, u32>::new();
        for entry in fs::read_dir(&self.history)? {
            let item = entry?;
            let path = item.path();
            if path.extension().is_none_or(|ext| ext != "lot") {
                continue;
            }
            let name = item.file_name();
            let (day, part) = parts(name.to_str().ok_or(ArchiveError::Corrupt)?)?;
            if day >= first.as_str() {
                continue;
            }
            if item.file_type()?.is_file()
                && self.tails.get(day).is_some_and(|tail| part <= tail.part)
                && self.can_expire(&path, day, cutoff)?
            {
                expired.insert(path);
            } else {
                stats.preserved += 1;
                let largest = surviving.entry(day.to_owned()).or_default();
                *largest = (*largest).max(part);
            }
        }
        // A failed unlink makes the old offsets unreliable until the next complete scan.
        self.dirty = true;
        for path in &expired {
            fs::remove_file(path)?;
            stats.removed += 1;
        }
        self.index.retain(|_, rows| {
            rows.retain(|_, pos| !expired.contains(pos.file.as_ref()));
            !rows.is_empty()
        });
        self.report.indexed = self.index.values().map(|rows| rows.len() as u64).sum();
        // Match a fresh scan: restart at part one only if the day is completely empty.
        self.tails.retain(|day, tail| {
            if day >= &first {
                return true;
            }
            let Some(&last) = surviving.get(day) else {
                return false;
            };
            tail.part = last;
            tail.size = segment::CAP;
            tail.file = None;
            true
        });
        self.dirty = false;
        Ok(stats)
    }
}
