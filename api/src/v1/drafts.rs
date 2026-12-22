//! Encrypted, device-local composer text. Never replicated or indexed on disk.
use super::{MessageError as E, Session, messages::decode};
use std::collections::BTreeMap;
use zeroize::Zeroizing;

const DRAFTS: &str = "drafts-v1";
const MAX: usize = (32 + 2 + 1024) * 4096;

/// One temporary map of local composer values keyed by recipient.
type Drafts = BTreeMap<[u8; 32], Zeroizing<String>>;

/// Keep typed drafts distinct from pending signed sends.
impl Session {
    /// Return all authenticated drafts or reject malformed state without replacing it.
    fn drafts(&self) -> Result<Drafts, E> {
        let bytes = self.load_local(DRAFTS, MAX)?;
        let mut rest = bytes.as_slice();
        let mut drafts = Drafts::new();
        while !rest.is_empty() {
            let (header, tail) = rest.split_at_checked(34).ok_or(E::Unavailable)?;
            let id = header[..32].try_into().map_err(|_| E::Unavailable)?;
            let len = usize::from(u16::from_le_bytes([header[32], header[33]]));
            let (text, next) = tail.split_at_checked(len).ok_or(E::Unavailable)?;
            let value = std::str::from_utf8(text).map_err(|_| E::Unavailable)?;
            if !(1..=1024).contains(&len)
                || drafts.len() >= 4096
                || drafts
                    .insert(id, Zeroizing::new(value.to_owned()))
                    .is_some()
            {
                return Err(E::Unavailable);
            }
            rest = next;
        }
        Ok(drafts)
    }

    /// Return the draft for `account` or empty text if absent. Fail on invalid IDs or storage errors.
    pub fn draft(&self, account: &str) -> Result<String, E> {
        let id = decode::<32>(account)?;
        Ok(self
            .drafts()?
            .get(&id)
            .map(|s| s.to_string())
            .unwrap_or_default())
    }

    /// Replace local composer `text` for `account`. Empty text clears it.
    /// Return success after persistence or a fixed size, ID or archive error.
    pub fn set_draft(&mut self, account: &str, text: &str) -> Result<(), E> {
        let id = decode::<32>(account)?;
        if text.len() > 1024 {
            return Err(E::Text);
        }
        let mut drafts = self.drafts()?;
        if text.is_empty() {
            if drafts.remove(&id).is_none() {
                return Ok(());
            }
        } else {
            drafts.insert(id, Zeroizing::new(text.to_owned()));
        }
        if drafts.len() > 4096 {
            return Err(E::Unavailable);
        }
        let mut data = Zeroizing::new(Vec::new());
        for (key, value) in drafts {
            data.extend_from_slice(&key);
            data.extend_from_slice(&(value.len() as u16).to_le_bytes());
            data.extend_from_slice(value.as_bytes());
        }
        self.save_local(DRAFTS, &data, MAX)
    }
}
