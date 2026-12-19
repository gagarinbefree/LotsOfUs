//! Public nickname checks without registration or access to private data.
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
