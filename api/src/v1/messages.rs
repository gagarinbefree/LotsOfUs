//! Local conversations over authenticated LOT records. No transport or plaintext cache.
use super::{Session, archive::Attachment};
use lotsofus_core::{Archive, ChainState, Contact, TextError, inspect};
use std::{
    collections::BTreeMap,
    io::Write,
    time::{SystemTime, UNIX_EPOCH},
};

/// Public errors independent of file names and message content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageError {
    /// Invalid address, limit or cursor.
    Params,
    /// Invalid binding or malformed card.
    Card,
    /// An open archive is required.
    Closed,
    /// The local display name must be set or corrected.
    Nickname,
    /// Empty or oversized text.
    Text,
    /// Unresolved continuity warning.
    Unsafe,
    /// Clock regression or unavailable UTC.
    Clock,
    /// Storage failure. Reopen before retrying.
    Unavailable,
}

/// Fixed error names shared with native adapters.
impl MessageError {
    /// Return the public identifier without including any data from the request.
    pub fn code(self) -> &'static str {
        match self {
            Self::Params => "INVALID_PARAMS",
            Self::Card => "INVALID_CARD",
            Self::Closed => "ARCHIVE_CLOSED",
            Self::Nickname => "INVALID_NICKNAME",
            Self::Text => "INVALID_TEXT",
            Self::Unsafe => "UNSAFE_JOURNAL",
            Self::Clock => "CLOCK_ERROR",
            Self::Unavailable => "ARCHIVE_UNAVAILABLE",
        }
    }
}

/// A decrypted text accessible only to a participant. Never log this object.
pub struct Message {
    /// Public journal key in lowercase hex.
    pub journal_id: String,
    /// Decimal sequence within the device journal.
    pub number: String,
    /// Public UTC Unix seconds.
    pub timestamp: u32,
    /// Other account in lowercase hex.
    pub account_id: String,
    /// Authenticated sender's display name.
    pub nickname: String,
    /// True for any sending device belonging to this account.
    pub outgoing: bool,
    /// Decrypted UTF-8 content.
    pub text: String,
    /// Exclusive pagination boundary for the next page.
    pub cursor: String,
}

/// A local contact or conversation. IDs are authoritative.
pub struct Conversation {
    /// Other account in lowercase hex.
    pub account_id: String,
    /// Explicitly added public binding, when available.
    pub card: Option<String>,
    /// Most recent incoming nickname, if any.
    pub nickname: Option<String>,
    /// Latest readable UTC message time, if any.
    pub timestamp: Option<u32>,
}

/// Convert public `bytes` to a lowercase text identifier.
pub fn hex(bytes: impl AsRef<[u8]>) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.as_ref().len() * 2);
    for byte in bytes.as_ref() {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Return exactly N decoded bytes from `value` or a fixed argument error.
fn decode<const N: usize>(value: &str) -> Result<[u8; N], MessageError> {
    if value.len() != 2 * N || !value.is_ascii() {
        return Err(MessageError::Params);
    }
    let mut bytes = [0; N];
    for (i, b) in bytes.iter_mut().enumerate() {
        let pair = &value[2 * i..2 * i + 2];
        if !pair.as_bytes().iter().all(u8::is_ascii_hexdigit) {
            return Err(MessageError::Params);
        }
        *b = u8::from_str_radix(pair, 16).map_err(|_| MessageError::Params)?;
    }
    Ok(bytes)
}

/// Return the verified account ID for hexadecimal `card`. Verification has no side effects.
pub fn verify_card(card: &str) -> Result<String, MessageError> {
    Ok(hex(contact(card)?.id()))
}

/// Validate the complete device binding in `card` and return the authenticated contact.
fn contact(card: &str) -> Result<Contact, MessageError> {
    Contact::from_card(&decode::<161>(card).map_err(|_| MessageError::Card)?)
        .map_err(|_| MessageError::Card)
}

/// Public record ordering. Ties are resolved by sequence and journal.
type Key = (u32, u64, [u8; 32]);

/// Parse canonical `cursor` from a previous message or reject it without disk access.
fn boundary(cursor: &str) -> Result<Key, MessageError> {
    if cursor.len() != 88 || !cursor.as_bytes().iter().all(u8::is_ascii_hexdigit) {
        return Err(MessageError::Params);
    }
    let timestamp = u32::from_str_radix(&cursor[..8], 16).map_err(|_| MessageError::Params)?;
    let number = u64::from_str_radix(&cursor[8..24], 16).map_err(|_| MessageError::Params)?;
    if number == 0 {
        return Err(MessageError::Params);
    }
    Ok((timestamp, number, decode(&cursor[24..])?))
}

/// Keep public address book data separate from signed LOT records.
impl Session {
    /// Return the active device's public card as 322 hexadecimal characters.
    pub fn contact_card(&self) -> String {
        hex(self.device.contact_card())
    }

    /// Return the locked attachment or a closed-archive error.
    fn attached(&self) -> Result<&Attachment, MessageError> {
        self.archive.as_ref().ok_or(MessageError::Closed)
    }

    /// Read and reverify the explicitly saved public cards. Reject malformed local data.
    fn cards(&self) -> Result<BTreeMap<String, String>, MessageError> {
        let path = &self.attached()?.contacts;
        let mut cards = BTreeMap::new();
        match std::fs::symlink_metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(cards),
            Ok(meta) if meta.is_file() && meta.len() <= 161 * 4096 => (),
            _ => return Err(MessageError::Unavailable),
        }
        let bytes = std::fs::read(path).map_err(|_| MessageError::Unavailable)?;
        for chunk in bytes.chunks(161) {
            let item = Contact::from_card(chunk).map_err(|_| MessageError::Unavailable)?;
            cards.insert(hex(item.id()), hex(chunk));
        }
        Ok(cards)
    }

    /// Verify `card`, atomically store this public contact after consent and return its ID.
    /// No message, private key or journal offset is written to the address book.
    pub fn add_contact(&mut self, card: &str) -> Result<String, MessageError> {
        let id = verify_card(card)?;
        let mut cards = self.cards()?;
        cards.insert(id.clone(), card.to_ascii_lowercase());
        if cards.len() > 4096 {
            return Err(MessageError::Unavailable);
        }
        let path = &self.attached()?.contacts;
        let mut tmp =
            tempfile::NamedTempFile::new_in(path.parent().ok_or(MessageError::Unavailable)?)
                .map_err(|_| MessageError::Unavailable)?;
        for value in cards.values() {
            tmp.write_all(&decode::<161>(value)?)
                .map_err(|_| MessageError::Unavailable)?;
        }
        tmp.as_file()
            .sync_all()
            .map_err(|_| MessageError::Unavailable)?;
        tmp.persist(path).map_err(|_| MessageError::Unavailable)?;
        Ok(id)
    }

    /// Send `text` locally to the verified `card` with optional public `nickname`.
    /// Return the committed message or detach on uncertain storage. This never dials a peer.
    pub fn send_message(
        &mut self,
        card: &str,
        text: &str,
        nickname: Option<&str>,
    ) -> Result<Message, MessageError> {
        let to = contact(card)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| MessageError::Clock)?;
        let time = u32::try_from(now.as_secs()).map_err(|_| MessageError::Clock)?;
        let live = self.archive.as_mut().ok_or(MessageError::Closed)?;
        let result = live
            .lock()
            .map_err(|_| MessageError::Unavailable)?
            .append_text(&mut self.device, &to, time, text, nickname);
        let tip = match result {
            Ok(tip) => tip,
            Err(TextError::InvalidText) => return Err(MessageError::Text),
            Err(TextError::Clock) => return Err(MessageError::Clock),
            Err(TextError::Nickname) => return Err(MessageError::Nickname),
            Err(TextError::UnsafeJournal) => return Err(MessageError::Unsafe),
            Err(TextError::Unavailable) => {
                self.archive = None;
                return Err(MessageError::Unavailable);
            }
        };
        live.state = ChainState::Verified;
        if let Some(network) = &live.network
            && let Some(bytes) = live
                .lock()
                .map_err(|_| MessageError::Unavailable)?
                .archive()
                .range(self.device.journal(), tip.0..=tip.0, 1)
                .map_err(|_| MessageError::Unavailable)?
                .pop()
        {
            network.publish(bytes);
        }
        self.read_message(&hex(self.journal_id()), &tip.0.to_string())?
            .ok_or(MessageError::Unavailable)
    }

    /// Return readable UTF-8 content at `journal` and canonical decimal `number`.
    /// Missing, unrelated, expired and non-text messages are absent.
    pub fn read_message(
        &self,
        journal: &str,
        number: &str,
    ) -> Result<Option<Message>, MessageError> {
        let n = number.parse::<u64>().map_err(|_| MessageError::Params)?;
        if n == 0 || n.to_string() != number {
            return Err(MessageError::Params);
        }
        self.message(decode(journal)?, n)
    }

    /// Decrypt `journal` at `number` only for participants, returning no metadata on denial.
    fn message(&self, journal: [u8; 32], number: u64) -> Result<Option<Message>, MessageError> {
        let live = self.attached()?;
        let Some(block) = live
            .lock()
            .map_err(|_| MessageError::Unavailable)?
            .archive()
            .range(journal, number..=number, 1)
            .map_err(|_| MessageError::Unavailable)?
            .pop()
        else {
            return Ok(None);
        };
        let meta = inspect(&block).map_err(|_| MessageError::Unavailable)?;
        if u64::from(meta.timestamp) < live.cutoff().map_err(|_| MessageError::Unavailable)? {
            return Ok(None);
        }
        let Ok(bytes) = self.device.open(&block) else {
            return Ok(None);
        };
        let Ok(text) = std::str::from_utf8(&bytes) else {
            return Ok(None);
        };
        let outgoing = meta.sender.id() == self.account_id();
        let account_id = hex(if outgoing {
            meta.recipient
        } else {
            meta.sender.id()
        });
        let journal_id = hex(journal);
        Ok(Some(Message {
            cursor: format!("{:08x}{number:016x}{journal_id}", meta.timestamp),
            nickname: meta.nickname.to_owned(),
            text: text.to_owned(),
            number: number.to_string(),
            timestamp: meta.timestamp,
            journal_id,
            account_id,
            outgoing,
        }))
    }

    /// Return participant addresses filtered by the current UTC window, newest first.
    fn keys(&self) -> Result<Vec<Key>, MessageError> {
        let live = self.attached()?;
        Ok(live
            .lock()
            .map_err(|_| MessageError::Unavailable)?
            .archive()
            .messages_for(
                self.account_id(),
                live.cutoff().map_err(|_| MessageError::Unavailable)?,
            ))
    }

    /// Return at most `limit` (1 to 50) readable messages with `account` before the
    /// optional exclusive `before` cursor. Reject malformed input without a partial page.
    pub fn list_messages(
        &self,
        account: &str,
        before: Option<&str>,
        limit: u32,
    ) -> Result<Vec<Message>, MessageError> {
        let id = hex(decode::<32>(account)?);
        if !(1..=50).contains(&limit) {
            return Err(MessageError::Params);
        }
        let boundary = before.map(boundary).transpose()?;
        let mut result = Vec::new();
        for key in self.keys()? {
            if boundary.is_some_and(|b| key >= b) {
                continue;
            }
            if let Some(message) = self.message(key.2, key.1)?
                && message.account_id == id
            {
                result.push(message);
                if result.len() == limit as usize {
                    break;
                }
            }
        }
        Ok(result)
    }

    /// Return distinct local contacts and readable threads in descending activity order.
    /// Never label an outgoing-only thread with the local sender's own nickname.
    pub fn conversations(&self) -> Result<Vec<Conversation>, MessageError> {
        let mut rows = BTreeMap::new();
        for (account_id, card) in self.cards()? {
            rows.insert(
                account_id.clone(),
                Conversation {
                    account_id,
                    card: Some(card),
                    nickname: None,
                    timestamp: None,
                },
            );
        }
        for (time, n, journal) in self.keys()? {
            if let Some(m) = self.message(journal, n)? {
                let row = rows
                    .entry(m.account_id.clone())
                    .or_insert_with(|| Conversation {
                        account_id: m.account_id,
                        card: None,
                        nickname: None,
                        timestamp: None,
                    });
                row.timestamp.get_or_insert(time);
                if !m.outgoing && row.nickname.is_none() {
                    row.nickname = Some(m.nickname);
                }
            }
        }
        let mut list: Vec<_> = rows.into_values().collect();
        list.sort_by_key(|row| std::cmp::Reverse(row.timestamp));
        Ok(list)
    }
}
