//! Device persistence is independent of recovery and never serializes a pending backup.
use super::Session;
use lotsofus_core::{Device, VaultError};

/// True when this build includes a native credential adapter. Access may still fail.
pub const DEVICE_STORAGE: bool = cfg!(any(windows, target_os = "android"));

/// Public failures specific to device storage. No OS details are exposed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StorageError {
    /// Confirm the initial recovery phrase before saving this device.
    BackupPending,
    /// The named slot contains another device and cannot be replaced or removed.
    DeviceConflict,
    /// Slot names accept 1 to 48 lowercase ASCII letters, digits or hyphens.
    InvalidSlot,
    /// The store is unavailable or the protected record is invalid.
    StorageUnavailable,
}

/// Translate internal storage failures to stable API classifications.
impl From<VaultError> for StorageError {
    /// Return the public classification of `error` without carrying platform diagnostics.
    fn from(error: VaultError) -> Self {
        match error {
            VaultError::Conflict => Self::DeviceConflict,
            VaultError::InvalidSlot => Self::InvalidSlot,
            VaultError::Unavailable => Self::StorageUnavailable,
        }
    }
}

/// Opt in to device continuity on a trusted host.
impl Session {
    /// Save this device to `slot` after confirmation. Reject replacement or unavailable storage.
    pub fn remember(&self, slot: &str) -> Result<(), StorageError> {
        if self.backup.is_some() {
            return Err(StorageError::BackupPending);
        }
        Ok(self.device.remember(slot)?)
    }

    /// Return the saved session from `slot` or None for an empty slot.
    /// Access failures never generate a replacement or restore backup access.
    pub fn resume(slot: &str) -> Result<Option<Self>, StorageError> {
        Ok(Device::resume(slot)?.map(Self::reopen))
    }

    /// Convert a validated local `device` into a session without pending recovery words.
    fn reopen(device: Device) -> Self {
        Self {
            archive: None,
            device,
            backup: None,
        }
    }

    /// Remove this device from `slot` if present, retaining the current session.
    /// Reject mismatched records and storage errors.
    pub fn forget(&self, slot: &str) -> Result<(), StorageError> {
        Ok(self.device.forget(slot)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verify the public mapping of each native failure without requiring a platform credential.
    #[test]
    fn stable_storage_errors() {
        assert_eq!(
            StorageError::from(VaultError::InvalidSlot),
            StorageError::InvalidSlot
        );
        assert_eq!(
            StorageError::from(VaultError::Unavailable),
            StorageError::StorageUnavailable
        );
        assert_eq!(
            StorageError::from(VaultError::Conflict),
            StorageError::DeviceConflict
        );
    }

    /// A reopened device must retain both public identifiers and never recreate the original backup.
    #[test]
    fn resume_never_reveals_words() -> Result<(), super::super::ApiError> {
        let mut fresh = Session::register("sample")?;
        let account = fresh.confirm()?;
        let journal = fresh.journal_id();
        let mut resumed = Session::reopen(fresh.device);
        assert!(resumed.account_id() == account && resumed.journal_id() == journal);
        assert!(resumed.reveal().is_err() && resumed.confirm().is_err());
        Ok(())
    }
}
