//! Restore the current journal only from a contiguous, authenticated chain.
use super::Device;
use crate::{Archive, ArchiveError, DiskArchive, inspect};

/// One trusted sequence number, signed Unix time and BLAKE3 digest of the signed record.
pub type JournalTip = (u64, u32, [u8; 32]);

/// Reconciliation outcome for this device. Warnings never authorize advancement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChainState {
    /// This journal has no known predecessor.
    Empty,
    /// The indexed journal matches its anchor or extends it without gaps.
    Verified,
    /// A necessary link is missing.
    Gap,
    /// The scan contains incompatible signatures, senders or links.
    Conflict,
    /// The scan found rejected records or an incomplete frame.
    Damaged,
    /// The newest local record is older than the trusted device checkpoint.
    Behind,
}

/// Reconstruct state separately from contact recovery and message delivery.
impl Device {
    /// Return the last trusted journal tip, including a protected checkpoint if present.
    pub fn journal_tip(&self) -> Option<JournalTip> {
        self.tip
    }

    /// Check the locked `disk` against this device. Return a diagnostic state without
    /// changing the trusted tip on a gap, rollback, conflict, damaged scan or read failure.
    pub fn reconcile(&mut self, disk: &DiskArchive) -> Result<ChainState, ArchiveError> {
        let report = disk.report();
        if report.conflicts != 0 {
            return Ok(ChainState::Conflict);
        }
        if report.incomplete != 0 || report.rejected != 0 {
            return Ok(ChainState::Damaged);
        }
        let journal = self.journal();
        let mut candidate = None;
        let mut upper = u64::MAX;
        let mut successor = None;
        let mut anchored = self.tip.is_none();
        loop {
            let page = disk.range(journal, 1..=upper, 16)?;
            if page.is_empty() {
                break;
            }
            for bytes in page {
                let meta = inspect(&bytes)?;
                let digest = *blake3::hash(&bytes).as_bytes();
                let current = (meta.number, meta.timestamp, digest);
                if let Some(pending) = &self.pending
                    && meta.number == self.tip.map_or(1, |tip| tip.0.saturating_add(1))
                    && pending != &bytes
                {
                    return Ok(ChainState::Conflict);
                }
                if meta.sender != self.contact() {
                    return Ok(ChainState::Conflict);
                }
                if let Some((number, time, previous)) = successor {
                    if meta.number.checked_add(1) != Some(number) {
                        return Ok(ChainState::Gap);
                    }
                    if meta.timestamp > time || digest != previous {
                        return Ok(ChainState::Conflict);
                    }
                }
                if let Some(trusted) = self.tip {
                    if candidate.is_none() && meta.number < trusted.0 {
                        return Ok(ChainState::Behind);
                    }
                    if meta.number == trusted.0 {
                        if current != trusted {
                            return Ok(ChainState::Conflict);
                        }
                        anchored = true;
                    }
                }
                candidate.get_or_insert(current);
                successor = Some((meta.number, meta.timestamp, meta.previous));
                upper = meta.number - 1;
            }
            if upper == 0 {
                break;
            }
        }
        let Some(next) = candidate else {
            return Ok(if self.tip.is_some() {
                ChainState::Behind
            } else {
                ChainState::Empty
            });
        };
        // A shorter retention window can remove a prefix. A saved matching link
        // is the only substitute for that missing prefix.
        if upper > 0 {
            let cut = disk.history_setting()?.cutoff(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            );
            if cut == 0 || self.tip.is_none() {
                return Ok(ChainState::Gap);
            }
            if let (Some((n, time, digest)), Some((_, first_time, previous))) =
                (self.tip, successor)
                && upper == n
                && u64::from(time) < cut
            {
                if previous != digest || first_time < time {
                    return Ok(ChainState::Conflict);
                }
                anchored = true;
            }
        }
        if !anchored {
            return Ok(ChainState::Gap);
        }
        if self.tip != Some(next) {
            self.checkpoint(next).map_err(|_| ArchiveError::Corrupt)?;
            self.tip = Some(next);
            self.pending = None;
        }
        Ok(ChainState::Verified)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A retained prefix may be absent only when the protected link still matches.
    /// Return fixture errors without including any data from credentials.
    #[test]
    fn retained_suffix_needs_a_trusted_link() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        fs::write(dir.path().join("history-days"), "1\n")?;
        let mut disk = DiskArchive::open(dir.path())?;
        let (mut me, _) = Device::register("A")?;
        let to = me.contact();
        me.send(&to, 1, b"a")?;
        let first = me.tip;
        let second = me.send(&to, 86401, b"b")?;
        let checkpoint = me.tip;
        let third = me.send(&to, 172801, b"c")?;
        let newest = me.tip;
        disk.store(&third)?;
        me.tip = first;
        assert_eq!(me.reconcile(&disk)?, ChainState::Gap);
        me.tip = Some((2, 86401, [0; 32]));
        assert_eq!(me.reconcile(&disk)?, ChainState::Conflict);
        me.tip = checkpoint;
        assert_eq!(me.reconcile(&disk)?, ChainState::Verified);
        assert_eq!(me.journal_tip(), newest);
        disk.store(&second)?;
        assert_eq!(me.reconcile(&disk)?, ChainState::Verified);
        me.tip = first;
        assert_eq!(me.reconcile(&disk)?, ChainState::Verified);
        assert_eq!(me.journal_tip(), newest);
        Ok(())
    }
}
