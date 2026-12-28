//! Client API v1. Dropping a session ends its local device lifetime.
/// Exclusive LOT access and local journal continuity.
#[cfg(not(target_arch = "wasm32"))]
mod archive;
/// Local archive history controls and verified cleanup counts.
#[cfg(not(target_arch = "wasm32"))]
mod history;
#[cfg(not(target_arch = "wasm32"))]
pub use history::{HistoryError, HistoryReport};
/// Derived inbox lists and recipient controls.
#[cfg(not(target_arch = "wasm32"))]
mod inbox;
#[cfg(not(target_arch = "wasm32"))]
pub use inbox::{Inbox, InboxRule};
/// Device-local encrypted composer drafts.
#[cfg(not(target_arch = "wasm32"))]
mod drafts;
/// Authenticated per-device settings in the locked archive.
#[cfg(not(target_arch = "wasm32"))]
mod preferences;

/// Explicit, authenticated recipient acknowledgements for native direct conversations.
#[cfg(not(target_arch = "wasm32"))]
mod receipts;

/// Reading progress for incoming pages.
#[cfg(not(target_arch = "wasm32"))]
mod reading;

/// Encrypted copies for small fixed membership groups on native archives.
#[cfg(not(target_arch = "wasm32"))]
mod groups;
#[cfg(not(target_arch = "wasm32"))]
pub use groups::{Group, GroupActivity};

/// Signed contacts, local sends and participant history.
mod messages;
/// Temporary messaging with explicitly imported and exported LOT files.
mod portable;
pub use portable::PortableSession;
/// Opt-in networking over the attached session archive.
#[cfg(not(target_arch = "wasm32"))]
mod network;
/// Local transport preferences with explicit startup consent.
#[cfg(not(target_arch = "wasm32"))]
mod trusted;
#[cfg(not(target_arch = "wasm32"))]
pub use archive::{ArchiveFailure, ArchiveStatus, Checkpoint, ImportResult};
pub use messages::{Conversation, Message, MessageError, hex, verify_card};
#[cfg(not(target_arch = "wasm32"))]
pub use network::{Activity, NetworkError, NetworkStatus, PeerState, Statistics, SyncStatus};
#[cfg(not(target_arch = "wasm32"))]
pub use trusted::{Invitation, PrivateInvitation};
/// Protected device persistence on supported hosts.
#[cfg(not(target_arch = "wasm32"))]
mod device;
#[cfg(not(target_arch = "wasm32"))]
pub use device::{DEVICE_STORAGE, StorageError};
use lotsofus_core::{Device, RecoveryPhrase};
use zeroize::Zeroizing;

/// Public API version, independent of application and wire versions.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Stable public failures. Never retain user input or native diagnostics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ApiError {
    /// The public name was empty or too long.
    InvalidNickname,
    /// The input failed recovery validation.
    InvalidRecoveryPhrase,
    /// No pending registration backup is available.
    BackupUnavailable,
    /// Block or account authentication failed.
    InvalidBlock,
    /// A native resource needed for account creation was unavailable.
    Unavailable,
}

/// A safe display value for the nickname editor.
pub struct NicknamePreview {
    /// Accepted trimmed spelling or an empty string on rejection.
    pub name: String,
    /// True only when a nonempty nickname exceeded the byte limit.
    pub too_long: bool,
}

/// Validate untrusted `input` and return a preview without generating a device.
pub fn preview(input: &str) -> NicknamePreview {
    let name = lotsofus_core::nickname(input).unwrap_or_default();
    NicknamePreview {
        name: name.to_owned(),
        too_long: name.is_empty() && !input.trim().is_empty(),
    }
}

/// Return the verified public nickname of signed `record` or reject the entire block.
pub fn verified_nickname(record: &[u8]) -> Result<&str, ApiError> {
    lotsofus_core::inspect(record)
        .map(|metadata| metadata.nickname)
        .map_err(|_| ApiError::InvalidBlock)
}

/// Own one independent device. The native keys and optional backup stay private.
pub struct Session {
    device: Device,
    #[cfg(not(target_arch = "wasm32"))]
    archive: Option<archive::Attachment>,
    backup: Option<RecoveryPhrase>,
}

/// Register, recover and inspect a device through public values only.
impl Session {
    /// Return a fresh session for `name` or an error on invalid input or unavailable entropy.
    pub fn register(name: &str) -> Result<Self, ApiError> {
        let (device, backup) = Device::register(name).map_err(|error| match error {
            lotsofus_core::Error::InvalidNickname => ApiError::InvalidNickname,
            _ => ApiError::Unavailable,
        })?;
        Ok(Self {
            #[cfg(not(target_arch = "wasm32"))]
            archive: None,
            device,
            backup: Some(backup),
        })
    }

    /// Consume `words` and return a new journal for the recovered identity.
    /// Reject invalid input without registering a replacement or retaining a backup.
    pub fn restore(words: String) -> Result<Self, ApiError> {
        let words = Zeroizing::new(words);
        if words.len() > 1024 {
            return Err(ApiError::InvalidRecoveryPhrase);
        }
        let mut normalized = Zeroizing::new(String::with_capacity(words.len()));
        for word in words.split_whitespace() {
            if !normalized.is_empty() {
                normalized.push(' ');
            }
            normalized.push_str(word);
        }
        let device = Device::recover(&normalized).map_err(|error| match error {
            lotsofus_core::Error::InvalidPhrase => ApiError::InvalidRecoveryPhrase,
            _ => ApiError::Unavailable,
        })?;
        Ok(Self {
            #[cfg(not(target_arch = "wasm32"))]
            archive: None,
            device,
            backup: None,
        })
    }

    /// Return the public identifier common to all devices on this account.
    pub fn account_id(&self) -> [u8; 32] {
        self.device.contact().id()
    }

    /// Return the public identifier of the independent device journal.
    pub fn journal_id(&self) -> [u8; 32] {
        self.device.journal()
    }

    /// Borrow the pending recovery phrase for display, or fail after confirmation or recovery.
    pub fn reveal(&self) -> Result<&str, ApiError> {
        self.backup
            .as_ref()
            .map(RecoveryPhrase::expose)
            .ok_or(ApiError::BackupUnavailable)
    }

    /// Discard the pending phrase and return the public account ID exactly once.
    /// Fail when there was no pending backup.
    pub fn confirm(&mut self) -> Result<[u8; 32], ApiError> {
        self.backup.take().ok_or(ApiError::BackupUnavailable)?;
        Ok(self.account_id())
    }
}
