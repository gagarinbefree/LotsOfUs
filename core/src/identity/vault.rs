//! One protected OS credential per named installation. Never persist a recovery phrase.
use super::{ArchiveKey, Contact, Device, JournalTip, Suite, nickname};
use ed25519_dalek::SigningKey;
use hpke::{Deserializable, Kem, Serializable};
use zeroize::Zeroizing;

/// Failures intentionally exclude platform diagnostics, names and credential data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VaultError {
    /// An unsupported platform, inaccessible credential or invalid record.
    Unavailable,
    /// Another journal already occupies the requested slot.
    Conflict,
    /// A slot must contain one to 48 lowercase ASCII letters, digits or hyphens.
    InvalidSlot,
}

/// Serialize access within the app, including initialization of the Android store.
static ACCESS: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Keep access to raw record bytes private to the engine.
trait Slot {
    /// Return the protected record or absence. Propagate access and corruption errors.
    fn read(&self) -> Result<Option<Zeroizing<Vec<u8>>>, VaultError>;
    /// Store the complete secret record in `bytes` or return an access error.
    fn write(&self, bytes: &[u8]) -> Result<(), VaultError>;
    /// Remove the selected local credential, failing if the store rejects deletion.
    fn remove(&self) -> Result<(), VaultError>;
}

/// Validate `name`, then run `action` under the platform lock and return its result.
/// No filesystem fallback is permitted when native protection is missing.
fn access<T>(
    name: &str,
    action: impl FnOnce(&dyn Slot) -> Result<T, VaultError>,
) -> Result<T, VaultError> {
    if !(1..=48).contains(&name.len())
        || !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(VaultError::InvalidSlot);
    }
    let _guard = ACCESS.lock().map_err(|_| VaultError::Unavailable)?;
    #[cfg(windows)]
    let _lock = platform::lock()?;
    #[cfg(any(windows, target_os = "android"))]
    return action(&platform::entry(name)?);
    #[cfg(not(any(windows, target_os = "android")))]
    {
        let _ = action;
        Err(VaultError::Unavailable)
    }
}

/// Keep a verified checkpoint with the device credential and never with archive offsets.
impl Device {
    /// Save this device under `name` without replacing a different journal.
    /// Creating a new credential requires an unused journal. Repeated saves are idempotent.
    pub fn remember(&self, name: &str) -> Result<(), VaultError> {
        let mut active = self
            .saved_slot
            .lock()
            .map_err(|_| VaultError::Unavailable)?;
        if active.as_deref().is_some_and(|current| current != name) {
            return Err(VaultError::Conflict);
        }
        access(name, |slot| self.save(slot))?;
        *active = Some(name.to_owned());
        Ok(())
    }

    /// Return a device from `name`, None for absence, or an error for inaccessible data.
    pub fn resume(name: &str) -> Result<Option<Self>, VaultError> {
        let mut saved = access(name, Self::load)?;
        if let Some(device) = saved.as_mut() {
            device.saved_slot = std::sync::Mutex::new(Some(name.to_owned()));
        }
        Ok(saved)
    }

    /// Delete only this device's credential at `name`. Keep the live session usable.
    pub fn forget(&self, name: &str) -> Result<(), VaultError> {
        let mut active = self
            .saved_slot
            .lock()
            .map_err(|_| VaultError::Unavailable)?;
        access(name, |slot| self.erase(slot))?;
        if active.as_deref() == Some(name) {
            *active = None;
        }
        Ok(())
    }

    /// Advance the protected credential to `next` only if no concurrent writer
    /// changed the old journal tip. Temporary devices keep their tip in memory.
    pub(super) fn checkpoint(&self, next: JournalTip) -> Result<(), VaultError> {
        let active = self
            .saved_slot
            .lock()
            .map_err(|_| VaultError::Unavailable)?;
        if let Some(name) = active.as_ref() {
            access(name, |slot| self.advance(slot, next))?;
        }
        Ok(())
    }

    /// Persist encrypted `record` for the attached slot before append or reject a stale writer.
    pub(super) fn reserve(&self, record: &[u8]) -> Result<(), VaultError> {
        let active = self
            .saved_slot
            .lock()
            .map_err(|_| VaultError::Unavailable)?;
        if let Some(name) = active.as_ref() {
            access(name, |slot| self.stage(slot, record))?;
        }
        Ok(())
    }

    /// Compare `slot` with this live writer, returning a checked device or a concurrency error.
    fn checked(&self, slot: &dyn Slot) -> Result<Self, VaultError> {
        let saved = Self::load(slot)?.ok_or(VaultError::Unavailable)?;
        if saved.contact != self.contact
            || saved.journal() != self.journal()
            || saved.tip != self.tip
            || saved.pending != self.pending
        {
            return Err(VaultError::Conflict);
        }
        Ok(saved)
    }

    /// Store the current credential and signed `record` in `slot`, requiring exact readback.
    /// The bounded nested credential preserves the previous checkpoint until LOT syncs.
    fn stage(&self, slot: &dyn Slot, record: &[u8]) -> Result<(), VaultError> {
        self.checked(slot)?;
        let base = self.encode();
        let mut bytes = Zeroizing::new(Vec::with_capacity(6 + base.len() + record.len()));
        bytes.extend_from_slice(b"LOU3");
        bytes.extend_from_slice(&(base.len() as u16).to_be_bytes());
        bytes.extend_from_slice(&base);
        bytes.extend_from_slice(record);
        slot.write(&bytes)?;
        if slot.read()?.as_ref() != Some(&bytes) {
            return Err(VaultError::Unavailable);
        }
        Ok(())
    }

    /// Compare the saved identity and previous checkpoint in `slot`, then write
    /// and verify `next`. Missing or changed credentials cannot be recreated here.
    fn advance(&self, slot: &dyn Slot, next: JournalTip) -> Result<(), VaultError> {
        let mut saved = self.checked(slot)?;
        saved.tip = Some(next);
        let encoded = saved.encode();
        slot.write(&encoded)?;
        if slot.read()?.as_ref() != Some(&encoded) {
            return Err(VaultError::Unavailable);
        }
        Ok(())
    }

    /// Check the journal in `slot`. Return true for a match, false for absence, or a conflict.
    fn matches_slot(&self, slot: &dyn Slot) -> Result<bool, VaultError> {
        match Self::load(slot)? {
            Some(other) if other.contact != self.contact || other.journal() != self.journal() => {
                Err(VaultError::Conflict)
            }
            other => Ok(other.is_some()),
        }
    }

    /// Write one checked local record into `slot` and verify readback. Propagate store failures.
    fn save(&self, slot: &dyn Slot) -> Result<(), VaultError> {
        if !self.matches_slot(slot)? {
            if self.tip.is_some() {
                return Err(VaultError::Unavailable);
            }
            let bytes = self.encode();
            slot.write(&bytes)?;
            if !self.matches_slot(slot)? {
                return Err(VaultError::Unavailable);
            }
        }
        Ok(())
    }

    /// Remove the matching entry from `slot` if present and verify absence before success.
    fn erase(&self, slot: &dyn Slot) -> Result<(), VaultError> {
        if self.matches_slot(slot)? {
            slot.remove()?;
            if slot.read()?.is_some() {
                return Err(VaultError::Unavailable);
            }
        }
        Ok(())
    }

    /// Return a private versioned record. The checksum detects accidental corruption only.
    fn encode(&self) -> Zeroizing<Vec<u8>> {
        let mut bytes = Zeroizing::new(Vec::with_capacity(528));
        bytes.extend_from_slice(if self.tip.is_some() { b"LOU2" } else { b"LOU1" });
        bytes.extend_from_slice(self.signing.as_bytes());
        bytes.resize(68, 0);
        self.archive.write_exact(&mut bytes[36..68]);
        bytes.extend_from_slice(&self.binding);
        if let Some((number, time, digest)) = self.tip {
            bytes.extend_from_slice(&number.to_be_bytes());
            bytes.extend_from_slice(&time.to_be_bytes());
            bytes.extend_from_slice(&digest);
        }
        bytes.extend_from_slice(self.nickname.as_deref().unwrap_or_default().as_bytes());
        let digest = blake3::hash(&bytes);
        bytes.extend_from_slice(digest.as_bytes());
        bytes
    }

    /// Read `slot` without repair or replacement. Reject damaged keys and invalid bindings.
    fn load(slot: &dyn Slot) -> Result<Option<Self>, VaultError> {
        slot.read()?
            .map(|bytes| Self::decode(&bytes).ok_or(VaultError::Unavailable))
            .transpose()
    }

    /// Return the initial device only if `bytes` have valid framing and matching key pairs.
    fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.get(..4)? == b"LOU3" {
            let len = u16::from_be_bytes(bytes.get(4..6)?.try_into().ok()?) as usize;
            let (base, record) = bytes.get(6..)?.split_at_checked(len)?;
            if !(229..=528).contains(&len) || base.starts_with(b"LOU3") || record.len() > 1772 {
                return None;
            }
            let mut device = Self::decode(base)?;
            let meta = crate::inspect(record).ok()?;
            let (last, time, digest) = device.tip.unwrap_or_default();
            if meta.journal != device.journal()
                || meta.sender != device.contact
                || last.checked_add(1)? != meta.number
                || time > meta.timestamp
                || digest != meta.previous
                || device.nickname.as_deref() != Some(meta.nickname)
            {
                return None;
            }
            device.pending = Some(record.to_vec());
            return Some(device);
        }
        let offset = match bytes.get(..4)? {
            b"LOU1" if (229..=484).contains(&bytes.len()) => 197,
            b"LOU2" if (273..=528).contains(&bytes.len()) => 241,
            _ => return None,
        };
        let (body, checksum) = bytes.split_at(bytes.len() - 32);
        if blake3::hash(body).as_bytes() != checksum {
            return None;
        }
        let signing = SigningKey::from_bytes(body[4..36].try_into().ok()?);
        let archive = ArchiveKey::from_bytes(&body[36..68]).ok()?;
        let binding = body[68..197].try_into().ok()?;
        let contact = Contact::from_binding(&binding, signing.verifying_key().to_bytes()).ok()?;
        if Suite::sk_to_pk(&archive).to_bytes().as_slice() != contact.encryption {
            return None;
        }
        let tip = if offset == 241 {
            let n = u64::from_be_bytes(body[197..205].try_into().ok()?);
            if n == 0 {
                return None;
            }
            Some((
                n,
                u32::from_be_bytes(body[205..209].try_into().ok()?),
                body[209..241].try_into().ok()?,
            ))
        } else {
            None
        };
        let name = std::str::from_utf8(&body[offset..]).ok()?;
        let nickname = if name.is_empty() {
            None
        } else {
            let checked = nickname(name).ok()?;
            if checked != name {
                return None;
            }
            Some(checked.to_owned())
        };
        Some(Self {
            signing,
            archive,
            binding,
            contact,
            nickname,
            tip,
            pending: None,
            saved_slot: Default::default(),
        })
    }
}

/// Native adapters use one credential per slot and keep raw bytes inside Rust.
#[cfg(any(windows, target_os = "android"))]
mod platform {
    use super::{Slot, VaultError, Zeroizing};
    use keyring_core::{CredentialStore, Entry, Error};
    use std::{collections::HashMap, sync::Arc};

    /// Acquire a data-free lock in this Windows user's local directory across app processes.
    /// Return a live file guard or fail before touching credentials.
    #[cfg(windows)]
    pub(super) fn lock() -> Result<std::fs::File, VaultError> {
        let root = std::env::var_os("LOCALAPPDATA").ok_or(VaultError::Unavailable)?;
        let file = std::fs::File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(std::path::PathBuf::from(root).join("LotsOfUs-vault.lock"))
            .map_err(|_| VaultError::Unavailable)?;
        file.lock().map_err(|_| VaultError::Unavailable)?;
        Ok(file)
    }

    /// Open the local-only OS credential for validated `name` or fail without logging details.
    pub(super) fn entry(name: &str) -> Result<Entry, VaultError> {
        #[cfg(windows)]
        let store: Arc<CredentialStore> =
            windows_native_keyring_store::Store::new().map_err(|_| VaultError::Unavailable)?;
        #[cfg(windows)]
        let options = HashMap::from([("persistence", "local")]);
        #[cfg(target_os = "android")]
        let store: Arc<CredentialStore> =
            android_native_keyring_store::Store::new_with_configuration(&HashMap::from([(
                "name",
                "lotsofus-device-v1",
            )]))
            .map_err(|_| VaultError::Unavailable)?;
        #[cfg(target_os = "android")]
        let options = HashMap::new();
        Entry::new_in_store_with_modifiers(&store, "org.lotsofus.device.v1", name, &options)
            .map_err(|_| VaultError::Unavailable)
    }

    /// Translate the keyring error domain without treating inaccessible records as absent.
    impl Slot for Entry {
        /// Return zeroizing credential bytes or None only for a missing entry.
        fn read(&self) -> Result<Option<Zeroizing<Vec<u8>>>, VaultError> {
            match self.get_secret() {
                Ok(data) => Ok(Some(Zeroizing::new(data))),
                Err(Error::NoEntry) => Ok(None),
                Err(_) => Err(VaultError::Unavailable),
            }
        }
        /// Commit `bytes` under operating system protection or report an unavailable store.
        fn write(&self, bytes: &[u8]) -> Result<(), VaultError> {
            self.set_secret(bytes).map_err(|_| VaultError::Unavailable)
        }
        /// Delete this credential or propagate rejection by the operating system.
        fn remove(&self) -> Result<(), VaultError> {
            self.delete_credential()
                .map_err(|_| VaultError::Unavailable)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// A disposable credential store for cross-platform corruption and round-trip tests.
    #[derive(Default)]
    struct Memory(RefCell<Option<Zeroizing<Vec<u8>>>>);

    /// Model OS writes without persistent storage or diagnostic output.
    impl Slot for Memory {
        /// Return the current disposable record or absence.
        fn read(&self) -> Result<Option<Zeroizing<Vec<u8>>>, VaultError> {
            Ok(self.0.borrow().clone())
        }
        /// Copy synthetic `bytes` into memory and report success.
        fn write(&self, bytes: &[u8]) -> Result<(), VaultError> {
            self.0.replace(Some(Zeroizing::new(bytes.to_vec())));
            Ok(())
        }
        /// Drop test data and report success.
        fn remove(&self) -> Result<(), VaultError> {
            self.0.replace(None);
            Ok(())
        }
    }

    /// Simulate a credential service acknowledging a change without committing it.
    struct Frozen(Memory);

    /// Expose the initial record regardless of writes and removals.
    impl Slot for Frozen {
        /// Return the original credential or absence for the subsequent readback check.
        fn read(&self) -> Result<Option<Zeroizing<Vec<u8>>>, VaultError> {
            self.0.read()
        }

        /// Discard the proposed record in `_bytes` and return a misleading success.
        fn write(&self, _bytes: &[u8]) -> Result<(), VaultError> {
            Ok(())
        }

        /// Leave the original credential intact despite reporting success.
        fn remove(&self) -> Result<(), VaultError> {
            Ok(())
        }
    }

    /// Check every readback after a lost write or removal. Return only fixture errors.
    #[test]
    fn lost_credential_updates_are_detected() -> Result<(), &'static str> {
        let slot = Frozen(Memory::default());
        let (device, _) = Device::register("fixture").map_err(|_| "register")?;
        assert_eq!(device.save(&slot), Err(VaultError::Unavailable));
        device.save(&slot.0).map_err(|_| "save")?;
        let next = (1, 42, [1; 32]);
        assert_eq!(device.advance(&slot, next), Err(VaultError::Unavailable));
        assert_eq!(device.erase(&slot), Err(VaultError::Unavailable));
        let copy = Device::load(&slot).map_err(|_| "load")?.ok_or("lost")?;
        assert_eq!(copy.journal_tip(), None);
        *copy.saved_slot.lock().map_err(|_| "lock")? = Some("original".into());
        assert_eq!(copy.remember("another"), Err(VaultError::Conflict));
        Ok(())
    }

    /// Reject malformed records even with valid checksums. Return setup failures only.
    #[test]
    fn invalid_checkpoint_or_untrimmed_name() -> Result<(), &'static str> {
        let (mut device, _) = Device::register("fixture").map_err(|_| "register")?;
        device.tip = Some((0, 42, [1; 32]));
        assert!(Device::decode(&device.encode()).is_none());
        device.tip = Some((1, 42, [1; 32]));
        device.nickname = Some(" fixture".into());
        assert!(Device::decode(&device.encode()).is_none());
        Ok(())
    }

    /// Exercise replay across a page boundary when protected storage becomes inaccessible.
    /// Return fixture failures and verify that a retry uses the previous trusted position.
    #[test]
    fn failed_checkpoint_preserves_trusted_position() -> Result<(), &'static str> {
        use crate::{Archive, ChainState, DiskArchive};
        let slot = Memory::default();
        let dir = tempfile::tempdir().map_err(|_| "directory")?;
        let mut disk = DiskArchive::open(dir.path()).map_err(|_| "disk")?;
        let (mut writer, _) = Device::register(&"雨".repeat(85)).map_err(|_| "register")?;
        writer.save(&slot).map_err(|_| "save")?;
        let copy = Device::load(&slot).map_err(|_| "load")?.ok_or("missing")?;
        for time in 1..=17 {
            let block = writer
                .send(&writer.contact(), time, b"example")
                .map_err(|_| "send")?;
            disk.store(&block).map_err(|_| "store")?;
            if time == 1 {
                copy.advance(&slot, writer.journal_tip().ok_or("first")?)
                    .map_err(|_| "save first")?;
            }
        }
        let record = slot.read().map_err(|_| "read")?.ok_or("empty")?;
        assert_eq!(record.len(), 528);
        let mut reader = Device::load(&slot).map_err(|_| "load")?.ok_or("missing")?;
        let first = reader.journal_tip().ok_or("no checkpoint")?;
        assert_eq!(first.0, 1);
        // An invalid selector fails before any operating system credential can be opened.
        reader.saved_slot = std::sync::Mutex::new(Some("invalid slot".into()));
        assert!(reader.reconcile(&disk).is_err());
        assert_eq!(reader.journal_tip(), Some(first));
        assert_eq!(disk.report().indexed, 17);
        let mut retry = Device::load(&slot)
            .map_err(|_| "reload")?
            .ok_or("missing")?;
        assert_eq!(retry.journal_tip(), Some(first));
        assert_eq!(
            retry.reconcile(&disk).map_err(|_| "replay")?,
            ChainState::Verified
        );
        assert_eq!(retry.journal_tip(), writer.journal_tip());
        Ok(())
    }

    /// Reject a stale writer after its credential is removed or replaced by another device
    /// on the same account. Return setup errors without exposing either credential.
    #[test]
    fn checkpoint_cannot_restore_a_forgotten_device() -> Result<(), &'static str> {
        let slot = Memory::default();
        let (mut writer, words) = Device::register("A").map_err(|_| "register")?;
        writer.save(&slot).map_err(|_| "save")?;
        let stale = Device::load(&slot).map_err(|_| "read")?.ok_or("missing")?;
        writer
            .send(&writer.contact(), 1, b"example")
            .map_err(|_| "send")?;
        let next = writer.journal_tip().ok_or("missing tip")?;
        writer.erase(&slot).map_err(|_| "erase")?;
        assert_eq!(stale.advance(&slot, next), Err(VaultError::Unavailable));
        assert!(slot.read().map_err(|_| "check")?.is_none());
        let replacement = Device::recover(words.expose()).map_err(|_| "recover")?;
        replacement.save(&slot).map_err(|_| "replace")?;
        assert_eq!(stale.advance(&slot, next), Err(VaultError::Conflict));
        let current = Device::load(&slot)
            .map_err(|_| "reload")?
            .ok_or("missing")?;
        assert_eq!(current.journal(), replacement.journal());
        assert_eq!(current.journal_tip(), None);
        Ok(())
    }

    /// Simulate a crash before and after the LOT append, reject stale writers, and verify
    /// that pending state never carries plaintext. Return only fixture errors.
    #[test]
    fn encrypted_reservation_replay() -> Result<(), Box<dyn std::error::Error>> {
        use crate::{Archive, ChainState, DiskArchive};
        let slot = Memory::default();
        let (mut writer, _) = Device::register(&"雨".repeat(85))?;
        writer.save(&slot).map_err(|_| "save")?;
        let owner = Device::load(&slot).map_err(|_| "read")?.ok_or("missing")?;
        let block = writer.send(&writer.contact(), 10, &[42; 1024])?;
        assert_eq!(
            owner.stage(&Frozen(Memory(RefCell::new(Some(owner.encode())))), &block),
            Err(VaultError::Unavailable)
        );
        owner.stage(&slot, &block).map_err(|_| "stage")?;
        assert_eq!(owner.stage(&slot, &block), Err(VaultError::Conflict));
        let mut staged = slot.read().map_err(|_| "read")?.ok_or("missing")?;
        assert!(!staged.windows(1024).any(|s| s == [42; 1024]));
        let directory = tempfile::tempdir()?;
        for _ in 0..2 {
            let mut saved = Device::load(&slot)
                .map_err(|_| "resume")?
                .ok_or("missing")?;
            let mut disk = DiskArchive::open(directory.path())?;
            assert_eq!(saved.recover_append(&mut disk)?, ChainState::Verified);
            assert_eq!(disk.report().indexed, 1);
            assert_eq!(saved.journal_tip(), writer.journal_tip());
            assert!(saved.pending.is_none());
        }
        let mut fork = Device::decode(&owner.encode()).ok_or("fork")?;
        let alternate = fork.send(&fork.contact(), 10, b"another")?;
        let separate = tempfile::tempdir()?;
        let mut conflict = DiskArchive::open(separate.path())?;
        conflict.store(&alternate)?;
        let mut saved = Device::decode(&staged).ok_or("staged")?;
        assert_eq!(saved.recover_append(&mut conflict)?, ChainState::Conflict);
        assert_eq!(saved.reconcile(&conflict)?, ChainState::Conflict);
        saved
            .advance(&slot, writer.journal_tip().ok_or("tip")?)
            .map_err(|_| "finish")?;
        assert!(
            Device::load(&slot)
                .map_err(|_| "load")?
                .ok_or("absent")?
                .pending
                .is_none()
        );
        staged[6..10].copy_from_slice(b"LOU3");
        assert!(Device::decode(&staged).is_none());
        Ok(())
    }

    /// Check actual decryption, preserved public data and conflict handling without logging secrets.
    #[test]
    fn protected_identity_round_trip() -> Result<(), &'static str> {
        let slot = Memory::default();
        let name = "雨".repeat(85);
        let (device, phrase) = Device::register(&name).map_err(|_| "register")?;
        let mut other = Device::recover(phrase.expose()).map_err(|_| "recover")?;
        other.set_nickname("other").map_err(|_| "name")?;
        let block = other
            .send(&device.contact(), 1, b"example")
            .map_err(|_| "send")?;
        assert!(other.save(&slot).is_err());
        device.save(&slot).map_err(|_| "save")?;
        let record = slot.read().map_err(|_| "read")?.ok_or("missing")?;
        assert_eq!(record.len(), 484);
        assert!(
            !record
                .windows(phrase.expose().len())
                .any(|s| s == phrase.expose().as_bytes())
        );
        let restored = Device::recover(phrase.expose()).map_err(|_| "restore")?;
        drop(device);
        let saved = Device::load(&slot).map_err(|_| "load")?.ok_or("empty")?;
        assert!(saved.nickname.as_deref() == Some(name.as_str()));
        assert!(saved.open(&block).map_err(|_| "decrypt")?.as_slice() == b"example");
        assert!(matches!(restored.save(&slot), Err(VaultError::Conflict)));
        assert!(matches!(restored.erase(&slot), Err(VaultError::Conflict)));
        saved.erase(&slot).map_err(|_| "delete")?;
        restored.save(&slot).map_err(|_| "save restored")?;
        assert!(
            Device::load(&slot)
                .map_err(|_| "resume")?
                .ok_or("absent")?
                .nickname
                .is_none()
        );
        Ok(())
    }

    /// Reopen a legacy saved journal, advance only through signed records, and reject rollback.
    #[test]
    fn protected_checkpoint() -> Result<(), &'static str> {
        use crate::{Archive, ChainState, DiskArchive};
        let slot = Memory::default();
        let dir = tempfile::tempdir().map_err(|_| "directory")?;
        let mut disk = DiskArchive::open(dir.path()).map_err(|_| "disk")?;
        let (mut original, _) = Device::register("A").map_err(|_| "device")?;
        original.save(&slot).map_err(|_| "save")?;
        let mut copy = Device::load(&slot).map_err(|_| "read")?.ok_or("missing")?;
        let one = original
            .send(&original.contact(), 1, b"one")
            .map_err(|_| "one")?;
        let two = original
            .send(&original.contact(), 2, b"two")
            .map_err(|_| "two")?;
        disk.store(&one).map_err(|_| "write")?;
        disk.store(&two).map_err(|_| "write")?;
        let target = original.tip.ok_or("tip")?;
        copy.advance(&slot, target).map_err(|_| "checkpoint")?;
        assert!(copy.advance(&slot, target).is_err());
        let mut resumed = Device::load(&slot).map_err(|_| "resume")?.ok_or("empty")?;
        assert_eq!(resumed.journal_tip(), Some(target));
        assert_eq!(
            resumed.reconcile(&disk).map_err(|_| "check")?,
            ChainState::Verified
        );
        assert!(resumed.send(&original.contact(), 1, b"old").is_err());
        let next = resumed
            .send(&original.contact(), 2, b"new")
            .map_err(|_| "next")?;
        let meta = crate::inspect(&next).map_err(|_| "inspect")?;
        assert_eq!((meta.number, meta.previous), (3, target.2));
        let other = tempfile::tempdir().map_err(|_| "temp")?;
        let mut missing = DiskArchive::open(other.path()).map_err(|_| "empty disk")?;
        assert_eq!(
            copy.reconcile(&missing).map_err(|_| "empty")?,
            ChainState::Empty
        );
        assert_eq!(
            resumed.reconcile(&missing).map_err(|_| "behind")?,
            ChainState::Behind
        );
        missing.store(&two).map_err(|_| "middle")?;
        assert_eq!(
            copy.reconcile(&missing).map_err(|_| "gap")?,
            ChainState::Gap
        );
        missing.store(&one).map_err(|_| "first")?;
        assert_eq!(
            copy.reconcile(&missing).map_err(|_| "replay")?,
            ChainState::Verified
        );
        assert_eq!(copy.journal_tip(), Some(target));
        copy.tip = None;
        let fork = copy.send(&copy.contact(), 1, b"fork").map_err(|_| "fork")?;
        assert!(
            copy.reconcile(&missing)
                .is_ok_and(|s| s == ChainState::Conflict)
        );
        let file = other.path().join("history/1970-01-01.0002.lot");
        drop(missing);
        std::fs::write(
            file,
            [
                b"LOT\x01".as_slice(),
                &(fork.len() as u32).to_be_bytes(),
                &fork,
            ]
            .concat(),
        )
        .map_err(|_| "conflict")?;
        let bad = DiskArchive::open(other.path()).map_err(|_| "bad")?;
        assert_eq!(
            copy.reconcile(&bad).map_err(|_| "conflict")?,
            ChainState::Conflict
        );
        Ok(())
    }

    /// Corrupt framing and key relationships, then ensure operations preserve damaged records.
    #[test]
    fn damage_fails_closed() -> Result<(), &'static str> {
        let slot = Memory::default();
        let (device, _) = Device::register("abc").map_err(|_| "register")?;
        let original = device.encode();
        for len in 0..original.len() {
            assert!(Device::decode(&original[..len]).is_none());
        }
        for index in [0, 4, 45, 70, 197] {
            let mut record = original.clone();
            record[index] ^= 0xff;
            assert!(Device::decode(&record).is_none());
            let (body, checksum) = record.split_at_mut(original.len() - 32);
            checksum.copy_from_slice(blake3::hash(body).as_bytes());
            slot.write(&record).map_err(|_| "write")?;
            assert!(Device::load(&slot).is_err());
            assert!(device.save(&slot).is_err() && device.erase(&slot).is_err());
            assert!(slot.read().map_err(|_| "check")?.as_ref() == Some(&record));
        }
        Ok(())
    }
}
