#![forbid(unsafe_code)]

//! Offline identity, signed records and durable replication.
/// Message encryption and signature verification.
mod envelope;
/// Account recovery and device authorization.
mod identity;
/// Private, reusable recipient-bound contact invitations.
mod invitation;
/// Shared storage contracts and disk adapters.
mod storage;
/// Paginated archive replication independent of the network transport.
pub mod sync;
/// Canonical signed block representation.
mod wire;
pub use storage::{Archive, ArchiveError, Cleanup, DiskArchive, Report, Retention};

pub use envelope::{Metadata, inspect};
pub use identity::{
    ChainState, Contact, Device, JournalTip, RecoveryPhrase, TextError, VaultError, nickname,
};

/// Protocol failures intentionally omit message contents and key material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{self:?}")]
pub enum Error {
    /// The trimmed nickname is empty or outside its byte limits.
    InvalidNickname,
    /// Mnemonic word list, length or checksum is invalid.
    InvalidPhrase,
    /// The operating system could not supply entropy.
    Randomness,
    /// The signed record has invalid framing or metadata.
    InvalidBlock,
    /// The device signature could not be verified.
    InvalidSignature,
    /// The device is not authorized by the claimed account.
    InvalidBinding,
    /// The local identity is not part of this conversation.
    NotParticipant,
    /// The encrypted content or a wrapped key failed authentication.
    Authentication,
    /// The message exceeds the encoded length limit.
    TooLarge,
    /// A timestamp would move the journal backwards.
    Clock,
    /// The journal cannot allocate another sequence number.
    Exhausted,
}

use std::collections::{BTreeMap, btree_map::Entry};

/// Raw Ed25519 public key identifying one independent journal.
pub type JournalId = [u8; 32];

/// Outcome of an insertion at a specific journal position.
#[derive(Debug, PartialEq, Eq)]
pub enum Insert {
    /// A new position was written.
    Stored,
    /// An identical block was already present.
    Duplicate,
    /// A signed block disagrees with the existing journal.
    Conflict,
}

/// Verified in-memory records for a disposable client or a synthetic test.
#[derive(Clone, Default)]
pub struct MemoryArchive {
    journals: BTreeMap<JournalId, BTreeMap<u64, Vec<u8>>>,
}

/// Raw in-memory helpers for synthetic fixtures and low-level readers.
impl MemoryArchive {
    /// A conflicting record never replaces the first copy.
    /// Return the insertion outcome for signed `block` at sequence `number` in `journal`.
    pub fn insert(&mut self, journal: JournalId, number: u64, block: &[u8]) -> Insert {
        match self.journals.entry(journal).or_default().entry(number) {
            Entry::Vacant(slot) => {
                slot.insert(block.to_vec());
                Insert::Stored
            }
            Entry::Occupied(slot) if slot.get() == block => Insert::Duplicate,
            Entry::Occupied(_) => Insert::Conflict,
        }
    }

    /// Descending journal sequence, independent of delivery order.
    /// Return at most `limit` borrowed blocks from `journal`, starting at its highest sequence.
    pub fn newest(&self, journal: JournalId, limit: usize) -> Vec<&[u8]> {
        self.journals
            .get(&journal)
            .into_iter()
            .flat_map(|blocks| blocks.values().rev())
            .take(limit)
            .map(Vec::as_slice)
            .collect()
    }
}
