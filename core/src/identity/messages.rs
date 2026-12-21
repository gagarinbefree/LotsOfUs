//! A protected device reserves exactly one signed block before modifying LOT.
use crate::{
    Archive, ArchiveError, ChainState, Contact, Device, DiskArchive, Error, Insert, JournalTip,
};

/// Local send failures that reveal neither plaintext nor storage paths.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("{self:?}")]
pub enum TextError {
    /// Text is blank or exceeds the local 1024-byte limit.
    InvalidText,
    /// Recovered devices need a valid public nickname.
    Nickname,
    /// The local clock precedes the last signed time.
    Clock,
    /// A warning prevents continuing this journal safely.
    UnsafeJournal,
    /// Storage or signing failed. Reopen and check history before retrying.
    Unavailable,
}

/// Commit messages to one verified device journal.
impl Device {
    /// Replay any reserved encrypted block into `disk` exactly once, then return the chain
    /// state. Keep a pending reservation on warnings or I/O errors for the next recovery.
    pub fn recover_append(&mut self, disk: &mut DiskArchive) -> Result<ChainState, ArchiveError> {
        if let Some(record) = &self.pending
            && disk.store(record)? == Insert::Conflict
        {
            return Ok(ChainState::Conflict);
        }
        self.reconcile(disk)
    }

    /// Reject blank or oversized `text` before reconciling or changing a device journal.
    fn validate_text(text: &str) -> Result<(), TextError> {
        if text.trim().is_empty() || text.len() > 1024 {
            return Err(TextError::InvalidText);
        }
        Ok(())
    }

    /// Seal one UTF-8 `text` for `recipient` at UTC `time` using optional display `name`.
    /// Return signed bytes and advance the volatile tip, or report a validation or signing error.
    pub fn seal_text(
        &mut self,
        recipient: &Contact,
        time: u32,
        text: &str,
        name: Option<&str>,
    ) -> Result<Vec<u8>, TextError> {
        Self::validate_text(text)?;
        self.sign_text(recipient, time, text, name)
    }

    /// Sign a validated `text` for `recipient` at UTC `time`, applying optional `name`.
    /// Return the signed record or a fixed nickname, clock or signing failure.
    fn sign_text(
        &mut self,
        recipient: &Contact,
        time: u32,
        text: &str,
        name: Option<&str>,
    ) -> Result<Vec<u8>, TextError> {
        if let Some(value) = name {
            self.set_nickname(value).map_err(|_| TextError::Nickname)?;
        }
        self.send(recipient, time, text.as_bytes())
            .map_err(|error| match error {
                Error::InvalidNickname => TextError::Nickname,
                Error::Clock => TextError::Clock,
                _ => TextError::Unavailable,
            })
    }

    /// Sign `text` for `recipient` at Unix `time`, optionally setting `name`, and append to
    /// `disk`. Return the committed tip. On uncertainty, reopen the archive before retrying.
    pub fn append_text(
        &mut self,
        disk: &mut DiskArchive,
        recipient: &Contact,
        time: u32,
        text: &str,
        name: Option<&str>,
    ) -> Result<JournalTip, TextError> {
        Self::validate_text(text)?;
        if self.pending.is_some()
            || !matches!(
                self.reconcile(disk).map_err(|_| TextError::Unavailable)?,
                ChainState::Empty | ChainState::Verified
            )
        {
            return Err(TextError::UnsafeJournal);
        }
        let old = self.tip;
        let record = self.sign_text(recipient, time, text, name)?;
        self.tip = old;
        self.reserve(&record).map_err(|_| TextError::Unavailable)?;
        self.pending = Some(record);
        if self
            .recover_append(disk)
            .map_err(|_| TextError::Unavailable)?
            != ChainState::Verified
        {
            return Err(TextError::UnsafeJournal);
        }
        self.tip.ok_or(TextError::Unavailable)
    }
}
