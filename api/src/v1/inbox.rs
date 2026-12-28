//! Native inbox views over a locked archive. Filtering never modifies replicated data.
use super::{Conversation, MessageError, Session};

/// A local choice returned by the inbox. Ignore unknown rule kinds on older clients.
pub struct InboxRule {
    /// Stable purpose, independent from translated labels.
    pub kind: String,
    /// Full account or group identifier, or a supported global preference value.
    pub target: String,
}

/// A consistent direct inbox snapshot. Neither list includes message bodies.
pub struct Inbox {
    /// Saved contacts and conversations eligible for ordinary display.
    pub chats: Vec<Conversation>,
    /// Incoming conversations needing an explicit decision.
    pub requests: Vec<Conversation>,
    /// Device-local preferences active for this snapshot.
    pub rules: Vec<InboxRule>,
    /// Supported preference operations for capability discovery.
    pub actions: Vec<String>,
}

/// Derive recipient views from verified history without altering the raw history API.
impl Session {
    /// Return the native inbox or an archive error. Never save a contact, advance read
    /// progress, send a receipt or change network state while classifying conversations.
    pub fn inbox(&self) -> Result<Inbox, MessageError> {
        let (requests, chats) = self
            .conversations()?
            .into_iter()
            .partition(|row| row.card.is_none() && row.nickname.is_some());
        Ok(Inbox {
            chats,
            requests,
            rules: Vec::new(),
            actions: Vec::new(),
        })
    }
}
