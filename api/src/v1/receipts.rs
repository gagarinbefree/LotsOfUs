//! R1 acknowledgement envelopes inside ordinary signed and encrypted records.
use super::{
    MessageError as E, Session, hex,
    messages::{Source, boundary, decode},
};
use std::collections::BTreeMap;

/// Return the canonical signed-record digest from `text`, leaving malformed text visible.
pub(super) fn digest(text: &str) -> Option<&str> {
    let value = text.strip_prefix("lots:r1:")?;
    (value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f')))
    .then_some(value)
}

impl Session {
    /// Resolve `cursor` to a direct message. Return its counterparty, direction and
    /// exact signed-block digest or reject a stale, unrelated or control record.
    fn receipt_target(&self, cursor: &str) -> Result<(String, bool, String), E> {
        let (_, number, journal) = boundary(cursor)?;
        let message = self.message(journal, number)?.ok_or(E::Params)?;
        if message.cursor != cursor
            || message.account_id == hex(self.account_id())
            || self.grouped(&message)
        {
            return Err(E::Params);
        }
        let bytes = self
            .read_block(journal, number)
            .map_err(|_| E::Unavailable)?
            .ok_or(E::Params)?;
        Ok((
            message.account_id,
            message.outgoing,
            blake3::hash(&bytes).to_hex().to_string(),
        ))
    }

    /// Return the subset of up to 50 direct `cursors` with a retained authenticated
    /// acknowledgement in the reverse direction for `account`. Reject mismatched targets.
    pub fn receipts(&self, account: &str, cursors: &[String]) -> Result<Vec<String>, E> {
        if !(1..=50).contains(&cursors.len()) {
            return Err(E::Params);
        }
        let peer = decode::<32>(account)?;
        let mut wanted = BTreeMap::new();
        for cursor in cursors {
            let (id, outgoing, hash) = self.receipt_target(cursor)?;
            if id != account || wanted.insert(hash, (outgoing, cursor)).is_some() {
                return Err(E::Params);
            }
        }
        let mut found = Vec::new();
        for (_, number, journal) in self.keys(Some(peer))? {
            if let Some(row) = self.message(journal, number)?
                && row.account_id == account
                && let Some(hash) = digest(&row.text)
                && let Some((original, cursor)) = wanted.get(hash)
                && *original != row.outgoing
            {
                found.push((*cursor).clone());
                wanted.remove(hash);
                if wanted.is_empty() {
                    break;
                }
            }
        }
        Ok(found)
    }

    /// Explicitly acknowledge one incoming direct `cursor` using optional recovery `nickname`.
    /// Return false if already acknowledged locally. Propagate contact and append failures.
    pub fn acknowledge(&mut self, cursor: &str, nickname: Option<&str>) -> Result<bool, E> {
        let (account, outgoing, hash) = self.receipt_target(cursor)?;
        if outgoing {
            return Err(E::Params);
        }
        if !self.receipts(&account, &[cursor.to_owned()])?.is_empty() {
            return Ok(false);
        }
        let card = self.cards()?.remove(&account).ok_or(E::Card)?;
        self.append_message(&card, &format!("lots:r1:{hash}"), nickname)?;
        Ok(true)
    }
}
