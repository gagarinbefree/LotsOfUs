//! Track only acknowledged incoming journal ranges, without file offsets or plaintext.
use super::{
    MessageError as E, Session,
    messages::{Source, boundary},
};
use std::collections::BTreeMap;
use zeroize::Zeroizing;

const READ: &str = "read-v1";
const MAX: usize = 48 * 65_536;

/// Inclusive intervals keyed by the originating journal and first sequence number.
#[derive(Default)]
pub(super) struct Reading(BTreeMap<([u8; 32], u64), u64>);

/// Query progress without assuming that out-of-order gaps have been opened.
impl Reading {
    /// Return whether `journal` position `number` belongs to an acknowledged interval.
    pub(super) fn contains(&self, journal: [u8; 32], number: u64) -> bool {
        self.0
            .range((journal, 0)..=(journal, number))
            .next_back()
            .is_some_and(|(_, end)| *end >= number)
    }

    /// Insert `number` in `journal` and merge adjacent ranges. Return whether progress changed.
    fn insert(&mut self, journal: [u8; 32], number: u64) -> bool {
        if self.contains(journal, number) {
            return false;
        }
        let mut start = number;
        if let Some((&(_, left), &end)) = self.0.range((journal, 0)..(journal, number)).next_back()
            && end.checked_add(1) == Some(number)
        {
            start = left;
        }
        let end = number
            .checked_add(1)
            .and_then(|next| self.0.remove(&(journal, next)))
            .unwrap_or(number);
        self.0.insert((journal, start), end);
        true
    }
}

/// Keep reading progress independent of send reservations and the remote protocol.
impl Session {
    /// Return authenticated local progress or a fixed failure without modifying damaged data.
    pub(super) fn reading(&self) -> Result<Reading, E> {
        let bytes = self.load_local(READ, MAX)?;
        let mut result = Reading::default();
        for row in bytes.chunks(48) {
            if row.len() != 48 {
                return Err(E::Unavailable);
            }
            let id = row[..32].try_into().map_err(|_| E::Unavailable)?;
            let start = u64::from_le_bytes(row[32..40].try_into().map_err(|_| E::Unavailable)?);
            let end = u64::from_le_bytes(row[40..].try_into().map_err(|_| E::Unavailable)?);
            if start == 0 || end < start || result.0.insert((id, start), end).is_some() {
                return Err(E::Unavailable);
            }
        }
        Ok(result)
    }

    /// Mark one loaded page of incoming `cursors` from `account`. Return success after
    /// atomic persistence, rejecting the entire batch on invalid input or archive errors.
    pub fn mark_read(&mut self, account: &str, cursors: &[String]) -> Result<(), E> {
        if !(1..=50).contains(&cursors.len()) {
            return Err(E::Params);
        }
        let mut progress = self.reading()?;
        let mut changed = false;
        for cursor in cursors {
            let (_, n, id) = boundary(cursor)?;
            let item = self.message(id, n)?.ok_or(E::Params)?;
            if item.outgoing || item.account_id != account || item.cursor != *cursor {
                return Err(E::Params);
            }
            changed |= progress.insert(id, n);
        }
        if changed {
            let mut bytes = Zeroizing::new(Vec::new());
            for ((id, start), end) in progress.0 {
                bytes.extend_from_slice(&id);
                bytes.extend_from_slice(&start.to_le_bytes());
                bytes.extend_from_slice(&end.to_le_bytes());
            }
            self.save_local(READ, &bytes, MAX)?;
        }
        Ok(())
    }
}
