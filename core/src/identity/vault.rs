//! One protected OS credential per named installation. Never persist a recovery phrase.
use super::{ArchiveKey, Contact, Device, Suite, nickname};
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

/// Persist only the initial journal, binding, optional nickname and history decryption key.
impl Device {
    /// Save this device under `name` without replacing a different journal.
    /// Refuse a journal that already has messages until atomic tip persistence exists.
    pub fn remember(&self, name: &str) -> Result<(), VaultError> {
        access(name, |slot| self.save(slot))
    }

    /// Return a device from `name`, None for absence, or an error for inaccessible data.
    pub fn resume(name: &str) -> Result<Option<Self>, VaultError> {
        access(name, Self::load)
    }

    /// Delete only this device's credential at `name`. Keep the live session usable.
    pub fn forget(&self, name: &str) -> Result<(), VaultError> {
        access(name, |slot| self.erase(slot))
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
        if self.tip.is_some() {
            return Err(VaultError::Unavailable);
        }
        if !self.matches_slot(slot)? {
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
        let mut bytes = Zeroizing::new(Vec::with_capacity(484));
        bytes.extend_from_slice(b"LOU1");
        bytes.extend_from_slice(self.signing.as_bytes());
        bytes.resize(68, 0);
        self.archive.write_exact(&mut bytes[36..68]);
        bytes.extend_from_slice(&self.binding);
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
        if !(229..=484).contains(&bytes.len()) || !bytes.starts_with(b"LOU1") {
            return None;
        }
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
        let name = std::str::from_utf8(&body[197..]).ok()?;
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
            tip: None,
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
