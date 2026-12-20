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

/// Path-free summary of the verified archive and this device's trusted journal.
pub struct ArchiveView {
    /// Number of verified records represented as unsigned decimal text.
    pub indexed: String,
    /// Rejected records in the last replay.
    pub rejected: String,
    /// Segments with torn tails.
    pub incomplete: String,
    /// Repeated copies seen during replay.
    pub duplicates: String,
    /// Signed conflicts on disk.
    pub conflicts: String,
    /// Stable public chain state.
    pub chain: String,
    /// Trusted sequence, absent for a new journal.
    pub tip_number: Option<String>,
    /// UTC Unix seconds at the trusted tip.
    pub tip_timestamp: Option<u32>,
    /// Digest of the trusted signed record.
    pub tip_hash: Option<Vec<u8>>,
}

/// Return the transport representation of public API snapshot `status`.
fn archive_view(status: v1::ArchiveStatus) -> ArchiveView {
    ArchiveView {
        indexed: status.indexed.to_string(),
        rejected: status.rejected.to_string(),
        incomplete: status.incomplete.to_string(),
        duplicates: status.duplicates.to_string(),
        conflicts: status.conflicts.to_string(),
        chain: status.chain.to_owned(),
        tip_number: status.tip.map(|tip| tip.number.to_string()),
        tip_timestamp: status.tip.map(|tip| tip.timestamp),
        tip_hash: status.tip.map(|tip| tip.hash.to_vec()),
    }
}

/// Map `error` to a fixed public message without disclosing paths or records.
fn archive_error(error: v1::ArchiveFailure) -> String {
    use v1::ArchiveFailure::*;
    match error {
        BackupPending => "BACKUP_PENDING",
        AlreadyOpen => "ARCHIVE_OPEN",
        NotOpen => "ARCHIVE_CLOSED",
        Busy => "ARCHIVE_BUSY",
        InvalidRoot => "INVALID_PARAMS",
        InvalidBlock => "INVALID_BLOCK",
        Expired => "BLOCK_EXPIRED",
        Conflict => "BLOCK_CONFLICT",
        Unavailable => "ARCHIVE_UNAVAILABLE",
    }
    .to_owned()
}

/// Expose public identifiers and restrict backup access to the review step.
impl Enrollment {
    /// Open the absolute archive `root` and return its verified summary or a fixed failure.
    pub fn open_archive(&mut self, root: String) -> Result<ArchiveView, String> {
        self.session
            .open_archive(std::path::Path::new(&root))
            .map(archive_view)
            .map_err(archive_error)
    }

    /// Return the current archive summary or a fixed error when closed.
    pub fn archive_status(&self) -> Result<ArchiveView, String> {
        self.session
            .archive_status()
            .map(archive_view)
            .map_err(archive_error)
    }

    /// Store authenticated `block` and return stored, duplicate or a fixed failure.
    pub fn import_block(&mut self, block: Vec<u8>) -> Result<String, String> {
        self.session
            .import_block(&block)
            .map(|result| match result {
                v1::ImportResult::Stored => "stored".to_owned(),
                v1::ImportResult::Duplicate => "duplicate".to_owned(),
            })
            .map_err(archive_error)
    }

    /// Read signed bytes from `journal` at decimal `number`, returning None for absent
    /// records or a fixed error for invalid parameters and storage failures.
    pub fn read_block(&self, journal: Vec<u8>, number: String) -> Result<Option<Vec<u8>>, String> {
        let key = journal
            .try_into()
            .map_err(|_| "INVALID_PARAMS".to_owned())?;
        let n = number
            .parse::<u64>()
            .map_err(|_| "INVALID_PARAMS".to_owned())?;
        if n == 0 || n.to_string() != number {
            return Err("INVALID_PARAMS".to_owned());
        }
        self.session.read_block(key, n).map_err(archive_error)
    }

    /// Drop the session's active archive or report an already closed attachment.
    pub fn close_archive(&mut self) -> Result<(), String> {
        self.session.close_archive().map_err(archive_error)
    }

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
