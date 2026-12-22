//! Shared message fields for the process and WebAssembly transports.
use super::v1;
use serde_json::{Value, json};

/// Serialize a participant-only `item` without formatting plaintext into diagnostics.
pub(super) fn message(item: v1::Message) -> Value {
    json!({"accountId":item.account_id,"journalId":item.journal_id,"number":item.number,
    "timestamp":item.timestamp,"nickname":item.nickname,"outgoing":item.outgoing,
    "cursor":item.cursor,"text":item.text})
}

/// Return the public activity fields for a verified conversation or contact `row`.
pub(super) fn peer(row: v1::Conversation) -> Value {
    json!({"accountId":row.account_id,"nickname":row.nickname,"card":row.card,"timestamp":row.timestamp,"unread":row.unread})
}
