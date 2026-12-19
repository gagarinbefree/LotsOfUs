//! Local account enrollment and recovery, nickname checks and authenticated record inspection.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

use crate::frb_generated::StreamSink;

/// A draft that is safe to preview, or the reason why the preview stays disabled.
pub struct NicknamePreview {
    /// The original Unicode spelling without surrounding whitespace, empty on rejection.
    pub name: String,
    /// Whether a nonblank draft exceeded the protocol's encoded length.
    pub too_long: bool,
}

/// Check the untrusted editor text in `input` using the account registration rule.
///
/// Returns the accepted spelling or an empty name and a flag distinguishing
/// an oversized draft from an empty one. This operation never creates keys.
#[flutter_rust_bridge::frb(sync)]
pub fn preview_nickname(input: String) -> NicknamePreview {
    match lotsofus_core::nickname(&input) {
        Ok(name) => NicknamePreview {
            name: name.to_owned(),
            too_long: false,
        },
        Err(_) => NicknamePreview {
            name: String::new(),
            too_long: !input.trim().is_empty(),
        },
    }
}

/// Authenticate signed binary `records` in order and send each public nickname to `sink`.
///
/// Close the stream on completion or cancellation. Send a fixed error event on
/// malformed input so no unverified name or record details reach the caller.
pub fn verified_nicknames(records: Vec<Vec<u8>>, sink: StreamSink<String>) {
    for record in records {
        let Ok(metadata) = lotsofus_core::inspect(&record) else {
            let _ = sink.add_error("Invalid signed block".to_owned());
            return;
        };
        if sink.add(metadata.nickname.to_owned()).is_err() {
            break;
        }
    }
}

/// Own a single device and its pending backup entirely in native memory.
/// Dart receives a handle and can request the recovery text only until confirmation.
#[flutter_rust_bridge::frb(opaque)]
pub struct Enrollment {
    device: lotsofus_core::Device,
    backup: Option<lotsofus_core::RecoveryPhrase>,
}

/// Register the untrusted nickname `name` on a worker and return a new local session.
/// Return no handle on validation, randomness or key creation failure.
pub fn enroll(name: String) -> Option<Enrollment> {
    let (device, backup) = lotsofus_core::Device::register(&name).ok()?;
    Some(Enrollment {
        device,
        backup: Some(backup),
    })
}

/// Restore a fresh device from the untrusted English recovery `words` on a worker.
/// Return no session on malformed input or device creation failure. No fallback
/// registration takes place. Do not retain a backup that the user already has.
pub fn restore_account(words: String) -> Option<Enrollment> {
    let words = zeroize::Zeroizing::new(words);
    if words.len() > 1024 {
        return None;
    }
    let mut normalized = zeroize::Zeroizing::new(String::with_capacity(words.len()));
    for word in words.split_whitespace() {
        if !normalized.is_empty() {
            normalized.push(' ');
        }
        normalized.push_str(word);
    }
    let device = lotsofus_core::Device::recover(&normalized).ok()?;
    Some(Enrollment {
        device,
        backup: None,
    })
}

/// Expose public identifiers and restrict backup access to the review step.
impl Enrollment {
    /// Return the public identifier shared by all devices for this account.
    #[flutter_rust_bridge::frb(sync)]
    pub fn account_id(&self) -> Vec<u8> {
        self.device.contact().id().to_vec()
    }

    /// Return the public signing key of this device's independent journal.
    #[flutter_rust_bridge::frb(sync)]
    pub fn journal_id(&self) -> Vec<u8> {
        self.device.journal().to_vec()
    }

    /// Return the words for explicit display, or nothing after confirmation.
    /// The caller must discard its display copy when the screen loses focus.
    #[flutter_rust_bridge::frb(sync)]
    pub fn reveal(&self) -> Option<String> {
        self.backup
            .as_ref()
            .map(|phrase| phrase.expose().to_owned())
    }

    /// Drop the native backup, keep the device and return its public account ID.
    /// Repeating the operation returns nothing.
    #[flutter_rust_bridge::frb(sync)]
    pub fn confirm(&mut self) -> Option<Vec<u8>> {
        self.backup.take()?;
        Some(self.account_id())
    }
}
