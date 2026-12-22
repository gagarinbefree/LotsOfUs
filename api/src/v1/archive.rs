//! One archive handle per account session. No borrowed index, raw keys or file handles escape.
use super::Session;
use lotsofus_core::sync::Replica;
use lotsofus_core::{Archive, ArchiveError, ChainState, DiskArchive, Insert, Retention, inspect};
use lotsofus_node::network::{embedded::Network, now};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

/// Stable archive failures. Never include a path, OS diagnostic or block in an error.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArchiveFailure {
    /// Confirm the phrase before creating or reading local storage.
    BackupPending,
    /// Close the current archive before opening a different one.
    AlreadyOpen,
    /// This operation needs an attached archive.
    NotOpen,
    /// A different local owner holds the archive lock.
    Busy,
    /// The caller did not supply an absolute host directory.
    InvalidRoot,
    /// The signed record or its one-based address is invalid.
    InvalidBlock,
    /// The record falls outside the local retention window.
    Expired,
    /// The position conflicts with a verified record.
    Conflict,
    /// Unavailable storage, unsupported segments, invalid settings or failed checkpoint.
    Unavailable,
}

/// Map engine errors to a small, path-free API domain.
impl From<ArchiveError> for ArchiveFailure {
    /// Return the public classification of `error` without any native details.
    fn from(error: ArchiveError) -> Self {
        match error {
            ArchiveError::Busy => Self::Busy,
            ArchiveError::Invalid(_) => Self::InvalidBlock,
            _ => Self::Unavailable,
        }
    }
}

/// Public identity of a trusted signed block in the device journal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Checkpoint {
    /// One-based journal sequence.
    pub number: u64,
    /// Signed UTC time in Unix seconds.
    pub timestamp: u32,
    /// Digest of the complete signed block, including its signature.
    pub hash: [u8; 32],
}

/// Report for the locked directory. Record counters refer to all journals.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArchiveStatus {
    /// Number of unique verified records including successful imports.
    pub indexed: u64,
    /// Invalid records found during replay.
    pub rejected: u64,
    /// Partial segment tails kept for diagnostics.
    pub incomplete: u64,
    /// Repeated copies discovered on disk.
    pub duplicates: u64,
    /// Incompatible signed records found during replay.
    pub conflicts: u64,
    /// Reconciliation status for this device, independent of other devices on the account.
    pub chain: &'static str,
    /// Last trusted checkpoint. A warning can leave it ahead of the visible archive.
    pub tip: Option<Checkpoint>,
}

/// A duplicate is a successful idempotent import.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ImportResult {
    /// A verified record was synced and indexed.
    Stored,
    /// An identical record already existed.
    Duplicate,
}

/// Private state kept alive exactly as long as a session owns the directory lock.
pub(super) struct Attachment {
    /// Local trusted addresses for this account.
    pub(super) trusted: std::path::PathBuf,
    pub(super) contacts: std::path::PathBuf,
    pub(super) network: Option<Network>,
    pub(super) replica: Arc<Mutex<Replica>>,
    pub(super) policy: Retention,
    pub(super) cleaned: u64,
    pub(super) state: ChainState,
}

/// Apply the configured policy against the local clock on every read and import.
impl Attachment {
    /// Acquire exclusive access or return a fixed error if a previous operation panicked.
    pub(super) fn lock(&self) -> Result<MutexGuard<'_, Replica>, ArchiveFailure> {
        self.replica.lock().map_err(|_| ArchiveFailure::Unavailable)
    }

    /// Return the inclusive cutoff in UTC seconds or fail on an invalid system clock.
    pub(super) fn cutoff(&self) -> Result<u64, ArchiveFailure> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| ArchiveFailure::Unavailable)?;
        Ok(self.policy.cutoff(now.as_secs()))
    }
}

/// Own one locked, verified archive. Logout automatically drops the attachment.
impl Session {
    /// Lock the absolute directory `root`, replay LOT and return the validated snapshot.
    /// Leave the session detached on failure and never prune data while opening.
    pub fn open_archive(&mut self, root: &Path) -> Result<ArchiveStatus, ArchiveFailure> {
        if self.backup.is_some() {
            return Err(ArchiveFailure::BackupPending);
        }
        if self.archive.is_some() {
            return Err(ArchiveFailure::AlreadyOpen);
        }
        if !root.is_absolute() {
            return Err(ArchiveFailure::InvalidRoot);
        }
        let mut disk = DiskArchive::open(root)?;
        disk.history_setting()?;
        let state = self.device.recover_append(&mut disk)?;
        let replica = Replica::attach(disk, now())?;
        self.archive = Some(Attachment {
            trusted: root.join(format!("trusted-{}.peers", super::hex(self.account_id()))),
            contacts: root.join(format!("contacts-{}.cards", super::hex(self.account_id()))),
            policy: replica.history(),
            cleaned: 0,
            network: None,
            replica: Arc::new(Mutex::new(replica)),
            state,
        });
        self.archive_status()
    }

    /// Return the current scan counters and trusted tip, or fail when detached.
    pub fn archive_status(&self) -> Result<ArchiveStatus, ArchiveFailure> {
        let live = self.archive.as_ref().ok_or(ArchiveFailure::NotOpen)?;
        let replica = live.lock()?;
        let report = replica.archive().report();
        let chain = match live.state {
            ChainState::Empty => "empty",
            ChainState::Verified => "verified",
            ChainState::Behind => "behind",
            ChainState::Gap => "gap",
            ChainState::Damaged => "damaged",
            ChainState::Conflict => "conflict",
        };
        Ok(ArchiveStatus {
            indexed: report.indexed,
            conflicts: report.conflicts,
            duplicates: report.duplicates,
            incomplete: report.incomplete,
            rejected: report.rejected,
            chain,
            tip: self
                .device
                .journal_tip()
                .map(|(number, timestamp, hash)| Checkpoint {
                    number,
                    timestamp,
                    hash,
                }),
        })
    }

    /// Import one signed `block` from any journal and report storage or duplication.
    /// Reconcile local imports after durable writes. Detach on an uncertain commit or readback.
    pub fn import_block(&mut self, block: &[u8]) -> Result<ImportResult, ArchiveFailure> {
        let live = self.archive.as_mut().ok_or(ArchiveFailure::NotOpen)?;
        let meta = inspect(block).map_err(|_| ArchiveFailure::InvalidBlock)?;
        if u64::from(meta.timestamp) < live.cutoff()? {
            return Err(ArchiveFailure::Expired);
        }
        let result = live.lock()?.import(block);
        match result {
            Ok(Insert::Duplicate) => return Ok(ImportResult::Duplicate),
            Ok(Insert::Conflict) => return Err(ArchiveFailure::Conflict),
            Ok(Insert::Stored) => (),
            Err(error) => {
                self.archive = None;
                return Err(error.into());
            }
        }
        if meta.journal == self.device.journal() {
            let result = self.device.reconcile(live.lock()?.archive());
            match result {
                Ok(state) => live.state = state,
                Err(error) => {
                    self.archive = None;
                    return Err(error.into());
                }
            }
        }
        Ok(ImportResult::Stored)
    }

    /// Return verified signed bytes for `journal` at positive `number`, or None if absent
    /// or expired. Reject an invalid address or changed record without revealing bytes.
    pub fn read_block(
        &self,
        journal: [u8; 32],
        number: u64,
    ) -> Result<Option<Vec<u8>>, ArchiveFailure> {
        let live = self.archive.as_ref().ok_or(ArchiveFailure::NotOpen)?;
        if number == 0 {
            return Err(ArchiveFailure::InvalidBlock);
        }
        let Some(block) = live
            .lock()?
            .archive()
            .range(journal, number..=number, 1)?
            .pop()
        else {
            return Ok(None);
        };
        let meta = inspect(&block).map_err(|_| ArchiveFailure::InvalidBlock)?;
        Ok((u64::from(meta.timestamp) >= live.cutoff()?).then_some(block))
    }

    /// Release the archive lock without deleting any data. Fail if already detached.
    pub fn close_archive(&mut self) -> Result<(), ArchiveFailure> {
        self.archive.take().ok_or(ArchiveFailure::NotOpen)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lotsofus_core::Device;

    /// Require detachment on a changed predecessor in both the active part
    /// and an older UTC day. Return fixed fixture errors without message data.
    #[test]
    fn recheck_after_import_detaches_on_tamper() -> Result<(), &'static str> {
        check_tampered_import(3, 1)?;
        check_tampered_import(86400, 2)
    }

    /// Import a third record at `timestamp`. Return success if the damaged part
    /// stays intact and exactly `remaining` records survive replay, or a fixture error.
    fn check_tampered_import(timestamp: u32, remaining: u64) -> Result<(), &'static str> {
        let home = tempfile::tempdir().map_err(|_| "directory")?;
        let root = home.path();
        let mut session = Session::register("A").map_err(|_| "register")?;
        session.confirm().map_err(|_| "backup")?;
        let recipient = session.device.contact();
        session.open_archive(root).map_err(|_| "open")?;
        for time in 1..=2 {
            let block = session
                .device
                .send(&recipient, time, b"ok")
                .map_err(|_| "block")?;
            session.import_block(&block).map_err(|_| "import")?;
        }
        let file = root.join("history/1970-01-01.0001.lot");
        let mut data = std::fs::read(&file).map_err(|_| "segment")?;
        data[100] ^= 1;
        std::fs::write(&file, &data).map_err(|_| "damage")?;
        let third = session
            .device
            .send(&recipient, timestamp, b"third")
            .map_err(|_| "third")?;
        assert_eq!(
            session.import_block(&third),
            Err(ArchiveFailure::Unavailable)
        );
        assert_eq!(session.archive_status(), Err(ArchiveFailure::NotOpen));
        let report = session.open_archive(root).map_err(|_| "reopen")?;
        assert_eq!(
            (report.indexed, report.rejected, report.chain),
            (remaining, 1, "damaged")
        );
        assert!(std::fs::read(&file).map_err(|_| "readback")? == data);
        assert_eq!(
            root.join("history/1970-01-02.0001.lot").exists(),
            timestamp == 86400
        );
        assert_eq!(
            ArchiveFailure::from(ArchiveError::Invalid(lotsofus_core::Error::InvalidBlock)),
            ArchiveFailure::InvalidBlock
        );
        Ok(())
    }

    /// Simulate a clean installation and signed input from the same journal before reopening.
    /// Return fixed fixture errors only. A hole and a stale archive must preserve the checkpoint.
    #[test]
    fn verify_own_journal() -> Result<(), &'static str> {
        let home = tempfile::tempdir().map_err(|_| "directory")?;
        let root = home.path();
        let mut session = Session::register("A").map_err(|_| "register")?;
        session.confirm().map_err(|_| "confirm")?;
        let recipient = session.device.contact();
        let one = session
            .device
            .send(&recipient, 1, b"a")
            .map_err(|_| "one")?;
        let two = session
            .device
            .send(&recipient, 2, b"b")
            .map_err(|_| "two")?;
        session.open_archive(root).map_err(|_| "attach")?;
        assert_eq!(
            session.archive_status().map_err(|_| "status")?.chain,
            "behind"
        );
        assert_eq!(session.import_block(&two), Ok(ImportResult::Stored));
        assert_eq!(session.archive_status().map_err(|_| "status")?.chain, "gap");
        assert_eq!(session.import_block(&one), Ok(ImportResult::Stored));
        assert_eq!(session.import_block(&one), Ok(ImportResult::Duplicate));
        let status = session.archive_status().map_err(|_| "status")?;
        assert_eq!(status.chain, "verified");
        assert_eq!(status.tip.ok_or("absent tip")?.number, 2);
        let journal = session.journal_id();
        assert_eq!(
            session.read_block(journal, 0),
            Err(ArchiveFailure::InvalidBlock)
        );
        assert!(session.read_block(journal, 1).map_err(|_| "read")?.as_ref() == Some(&one));
        session.close_archive().map_err(|_| "close")?;
        std::fs::write(root.join("history-days"), "1\n").map_err(|_| "days")?;
        session.open_archive(root).map_err(|_| "reopen")?;
        assert!(
            session
                .read_block(journal, 1)
                .map_err(|_| "read")?
                .is_none()
        );
        assert_eq!(session.import_block(&one), Err(ArchiveFailure::Expired));
        session.close_archive().map_err(|_| "close")?;
        std::fs::write(root.join("history-days"), "all\n").map_err(|_| "all")?;
        session.open_archive(root).map_err(|_| "attach")?;
        let segment = root.join("history/1970-01-01.0001.lot");
        std::fs::write(&segment, b"LOT\x01").map_err(|_| "truncate")?;
        assert!(session.read_block(journal, 2).is_err());
        assert_eq!(session.import_block(&two), Err(ArchiveFailure::Unavailable));
        assert_eq!(session.archive_status(), Err(ArchiveFailure::NotOpen));
        let (mut foreign, _) = Device::register("B").map_err(|_| "other")?;
        let incoming = foreign.send(&recipient, 1, b"c").map_err(|_| "incoming")?;
        session.open_archive(root).map_err(|_| "reopen")?;
        assert_eq!(session.import_block(&incoming), Ok(ImportResult::Stored));
        assert_eq!(
            session.archive_status().map_err(|_| "status")?.chain,
            "behind"
        );
        Ok(())
    }
}
