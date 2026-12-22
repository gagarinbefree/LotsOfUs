//! An explicitly temporary Client API adapter. No file handles, credential slots or sockets.
use super::messages::{self, Key, Source, contact};
use super::{Conversation, Message, MessageError, Session, hex, verify_card};
use lotsofus_core::{Archive, Insert, MemoryArchive, TextError};
use std::collections::{BTreeMap, BTreeSet};

/// A disposable device, volatile address book and verified ciphertext, owned by one client.
pub struct PortableSession {
    account: Session,
    archive: MemoryArchive,
    cards: BTreeMap<String, String>,
    keys: BTreeSet<Key>,
}

/// Only a fresh journal can enter this session. A saved device cannot be attached.
impl PortableSession {
    /// Wrap a fresh `account` in a new empty workspace without opening any storage.
    fn new(account: Session) -> Self {
        Self {
            account,
            archive: MemoryArchive::default(),
            cards: BTreeMap::new(),
            keys: BTreeSet::new(),
        }
    }

    /// Register `name` and return a pending device. Report invalid input or missing entropy.
    pub fn register(name: &str) -> Result<Self, &'static str> {
        Session::register(name)
            .map(Self::new)
            .map_err(|error| match error {
                super::ApiError::InvalidNickname => "INVALID_NICKNAME",
                _ => "UNAVAILABLE",
            })
    }

    /// Consume `words` and return a new journal or a fixed recovery failure.
    pub fn restore(words: String) -> Result<Self, &'static str> {
        Session::restore(words)
            .map(Self::new)
            .map_err(|error| match error {
                super::ApiError::InvalidRecoveryPhrase => "INVALID_RECOVERY_PHRASE",
                _ => "UNAVAILABLE",
            })
    }

    /// Return the public account ID in lowercase hexadecimal.
    pub fn account_id(&self) -> String {
        hex(self.account.account_id())
    }

    /// Return the public identifier of this temporary journal.
    pub fn journal_id(&self) -> String {
        hex(self.account.journal_id())
    }

    /// Borrow the pending backup only until confirmation, or report its absence.
    pub fn reveal(&self) -> Result<&str, &'static str> {
        self.account.reveal().map_err(|_| "BACKUP_UNAVAILABLE")
    }

    /// Discard the pending phrase and return its public account ID. Reject a second call.
    pub fn confirm(&mut self) -> Result<String, &'static str> {
        self.account
            .confirm()
            .map(hex)
            .map_err(|_| "BACKUP_UNAVAILABLE")
    }

    /// Return this device's signed public card for explicit sharing.
    pub fn card(&self) -> String {
        self.account.contact_card()
    }

    /// Refuse data access until the new account's one-time backup is confirmed.
    fn ready(&self) -> Result<(), &'static str> {
        if self.account.backup.is_some() {
            return Err("BACKUP_PENDING");
        }
        Ok(())
    }

    /// Verify `card`, retain it in RAM only when `save` is true and return the public ID.
    /// Reject unverified cards or an exhausted local address book without changing it.
    pub fn verify(&mut self, card: &str, save: bool) -> Result<String, &'static str> {
        self.ready()?;
        let id = verify_card(card).map_err(MessageError::code)?;
        if save {
            if self.cards.len() >= 4096 && !self.cards.contains_key(&id) {
                return Err("ARCHIVE_UNAVAILABLE");
            }
            self.cards.insert(id.clone(), card.to_ascii_lowercase());
        }
        Ok(id)
    }

    /// Encrypt one `text` for `card` using optional `nickname` and UTC seconds `time`.
    /// Return a local message after indexing the signed record. Never retry a failed send.
    pub fn send(
        &mut self,
        card: &str,
        text: &str,
        nickname: Option<&str>,
        time: u32,
    ) -> Result<Message, &'static str> {
        self.ready()?;
        let recipient = contact(card).map_err(MessageError::code)?;
        let block = self
            .account
            .device
            .seal_text(&recipient, time, text, nickname)
            .map_err(|e| match e {
                TextError::Nickname => "INVALID_NICKNAME",
                TextError::InvalidText => "INVALID_TEXT",
                TextError::Clock => "CLOCK_ERROR",
                _ => "ARCHIVE_UNAVAILABLE",
            })?;
        let meta = lotsofus_core::inspect(&block).map_err(|_| "INVALID_BLOCK")?;
        if self
            .archive
            .store(&block)
            .map_err(|_| "ARCHIVE_UNAVAILABLE")?
            != Insert::Stored
        {
            return Err("BLOCK_CONFLICT");
        }
        self.keys
            .insert((meta.timestamp, meta.number, meta.journal));
        self.account
            .open_text(&block, 0)
            .map_err(MessageError::code)?
            .ok_or("ARCHIVE_UNAVAILABLE")
    }

    /// Verify one complete LOT segment in `bytes` and return the number of new signed records.
    /// Reject invalid input as a unit without adding even its valid prefix.
    pub fn import(&mut self, bytes: &[u8]) -> Result<usize, &'static str> {
        self.ready()?;
        let added = self
            .archive
            .import_lot(bytes)
            .map_err(|_| "INVALID_BLOCK")?;
        let count = added.len();
        self.keys.extend(added);
        Ok(count)
    }

    /// Return a one-message LOT file for readable `journal` position `number`.
    /// Reject unrelated, missing and malformed requests without revealing their contents.
    pub fn export(&self, journal: &str, number: &str) -> Result<Vec<u8>, &'static str> {
        self.read(journal, number)?.ok_or("INVALID_PARAMS")?;
        let (key, n) = messages::position(journal, number).map_err(MessageError::code)?;
        self.archive.export_lot(key, n).map_err(|_| "INVALID_BLOCK")
    }

    /// Return participant text at `journal` position `number` or no message. Reject malformed IDs.
    pub fn read(&self, journal: &str, number: &str) -> Result<Option<Message>, &'static str> {
        self.ready()?;
        let (key, n) = messages::position(journal, number).map_err(MessageError::code)?;
        self.message(key, n).map_err(MessageError::code)
    }

    /// Return at most `limit` readable messages for `account` strictly before `before`.
    /// Reject invalid cursors or page sizes using the same rules as native sessions.
    pub fn list(
        &self,
        account: &str,
        before: Option<&str>,
        limit: u32,
    ) -> Result<Vec<Message>, &'static str> {
        self.ready()?;
        messages::page(self, account, before, limit, None).map_err(MessageError::code)
    }

    /// Return readable threads and explicitly saved cards, newest first, after backup.
    pub fn conversations(&self) -> Result<Vec<Conversation>, &'static str> {
        self.ready()?;
        messages::threads(self, None::<fn([u8; 32], u64) -> bool>).map_err(MessageError::code)
    }
}

/// Supply the shared participant filter with volatile, already verified records.
impl Source for PortableSession {
    /// Return a snapshot of the verified public address book.
    fn cards(&self) -> Result<BTreeMap<String, String>, MessageError> {
        Ok(self.cards.clone())
    }

    /// Return all in-memory positions newest first. Shared paging filters the optional `_peer`.
    fn keys(&self, _peer: Option<[u8; 32]>) -> Result<Vec<Key>, MessageError> {
        Ok(self.keys.iter().rev().copied().collect())
    }

    /// Decode a participant record at `journal` position `number` or return no readable message.
    fn message(&self, journal: [u8; 32], number: u64) -> Result<Option<Message>, MessageError> {
        match self
            .archive
            .range(journal, number..=number, 1)
            .map_err(|_| MessageError::Unavailable)?
            .pop()
        {
            Some(block) => self.account.open_text(&block, 0),
            None => Ok(None),
        }
    }
}
