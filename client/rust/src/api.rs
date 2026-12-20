//! Local account enrollment and recovery, nickname checks and authenticated record inspection.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

use crate::frb_generated::StreamSink;
use lotsofus_api::v1;

/// Return the version of the shared client contract for compatibility checks.
#[flutter_rust_bridge::frb(sync)]
pub fn api_version() -> String {
    v1::VERSION.to_owned()
}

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
    let draft = v1::preview(&input);
    NicknamePreview {
        name: draft.name,
        too_long: draft.too_long,
    }
}

/// Authenticate signed binary `records` in order and send each public nickname to `sink`.
///
/// Close the stream on completion or cancellation. Send a fixed error event on
/// malformed input so no unverified name or record details reach the caller.
pub fn verified_nicknames(records: Vec<Vec<u8>>, sink: StreamSink<String>) {
    for record in records {
        let Ok(name) = v1::verified_nickname(&record) else {
            let _ = sink.add_error("Invalid signed block".to_owned());
            return;
        };
        if sink.add(name.to_owned()).is_err() {
            break;
        }
    }
}

/// Own a single device and its pending backup entirely in native memory.
/// Dart receives a handle and can request the recovery text only until confirmation.
#[flutter_rust_bridge::frb(opaque)]
pub struct Enrollment {
    session: v1::Session,
}

/// Register the untrusted nickname `name` on a worker and return a new local session.
/// Return no handle on validation, randomness or key creation failure.
pub fn enroll(name: String) -> Option<Enrollment> {
    v1::Session::register(&name)
        .ok()
        .map(|session| Enrollment { session })
}

/// Restore a fresh device from the untrusted English recovery `words` on a worker.
/// Return no session on malformed input or device creation failure. No fallback
/// registration takes place. Do not retain a backup that the user already has.
pub fn restore_account(words: String) -> Option<Enrollment> {
    v1::Session::restore(words)
        .ok()
        .map(|session| Enrollment { session })
}

/// Return the protected session in `slot`, None when empty or a fixed error on access failure.
pub fn resume_device(slot: String) -> Result<Option<Enrollment>, String> {
    v1::Session::resume(&slot)
        .map(|saved| saved.map(|session| Enrollment { session }))
        .map_err(|_| "STORAGE_UNAVAILABLE".to_owned())
}

/// Expose public identifiers and restrict backup access to the review step.
impl Enrollment {
    /// Persist this confirmed device in `slot`. Return false if the OS or API refuses.
    pub fn remember_device(&self, slot: String) -> bool {
        self.session.remember(&slot).is_ok()
    }

    /// Remove only this device from `slot` and return whether the operation succeeded.
    pub fn forget_device(&self, slot: String) -> bool {
        self.session.forget(&slot).is_ok()
    }

    /// Return the public identifier shared by all devices for this account.
    #[flutter_rust_bridge::frb(sync)]
    pub fn account_id(&self) -> Vec<u8> {
        self.session.account_id().to_vec()
    }

    /// Return the public signing key of this device's independent journal.
    #[flutter_rust_bridge::frb(sync)]
    pub fn journal_id(&self) -> Vec<u8> {
        self.session.journal_id().to_vec()
    }

    /// Return the words for explicit display, or nothing after confirmation.
    /// The caller must discard its display copy when the screen loses focus.
    #[flutter_rust_bridge::frb(sync)]
    pub fn reveal(&self) -> Option<String> {
        self.session.reveal().ok().map(str::to_owned)
    }

    /// Drop the native backup, keep the device and return its public account ID.
    /// Repeating the operation returns nothing.
    #[flutter_rust_bridge::frb(sync)]
    pub fn confirm(&mut self) -> Option<Vec<u8>> {
        self.session.confirm().ok().map(|id| id.to_vec())
    }
}
