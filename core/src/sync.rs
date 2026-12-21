//! Bounded, transport-independent inventory exchange for the LotsOfUs sync protocol.
use crate::{Archive, ArchiveError, Cleanup, DiskArchive, Insert, JournalId, Retention, inspect};
use std::collections::{BTreeSet, VecDeque};

/// A peer can advertise at most one small page per response.
const PAGE: usize = 16;
/// Timestamp, sequence, journal and digest in descending wire order.
type Key = [u8; 76];
/// Maximum size of a request including its opcode.
pub const REQUEST_MAX: usize = 77;
/// Maximum size of a reply containing a single signed record.
pub const RESPONSE_MAX: usize = 65967;
/// Version negotiated on each request-response stream.
pub const PROTOCOL: &str = "/lotsofus/sync/1.0.0";
/// Only complete signed records are announced on this topic.
pub const TOPIC: &str = "/lotsofus/blocks/1.0.0";

/// Distinguish invalid network input from a local storage failure.
#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    /// Invalid wire data or a response unrelated to the outstanding request.
    #[error("invalid synchronization packet")]
    Packet,
    /// A valid message can still fall outside the recipient's local calendar window.
    #[error("outside local history window")]
    Expired,
    /// Local time is the sole reference for the future tolerance.
    #[error("block timestamp too far ahead")]
    Future,
    /// The archive rejected the record or failed to persist it.
    #[error(transparent)]
    Archive(#[from] ArchiveError),
}

/// Encode fixed-width fields so byte comparisons give the same order on every client.
/// Return the ordered key for UTC `time`, sequence `number`, signer `journal` and record `hash`.
fn key(time: u32, number: u64, journal: JournalId, hash: [u8; 32]) -> Key {
    let mut value = [0; 76];
    value[..4].copy_from_slice(&time.to_be_bytes());
    value[4..12].copy_from_slice(&number.to_be_bytes());
    value[12..44].copy_from_slice(&journal);
    value[44..].copy_from_slice(&hash);
    value
}

/// Allow small clock differences without advancing the retention window to a peer's clock.
/// Return whether `timestamp` is at most five minutes ahead of local UTC seconds `now`.
fn in_window(timestamp: u32, now: u64) -> bool {
    u64::from(timestamp) <= now.saturating_add(300)
}

/// Compute the advertised identity only from the actual authenticated bytes.
/// Return an authenticated key for `block` at local time `now`, or a record or clock error.
fn identify(block: &[u8], now: u64) -> Result<Key, SyncError> {
    let meta = inspect(block).map_err(ArchiveError::from)?;
    if !in_window(meta.timestamp, now) {
        return Err(SyncError::Future);
    }
    Ok(key(
        meta.timestamp,
        meta.number,
        meta.journal,
        *blake3::hash(block).as_bytes(),
    ))
}

/// Return the Unix seconds stored in the leading bytes of `id`.
fn timestamp(id: &Key) -> u64 {
    u64::from(u32::from_be_bytes([id[0], id[1], id[2], id[3]]))
}

/// An open archive with a volatile ordering for cross-journal synchronization.
pub struct Replica {
    archive: DiskArchive,
    keys: BTreeSet<Key>,
    history: Retention,
    cutoff: u64,
}

/// Serve bounded pages and keep announcements subordinate to signature verification.
impl Replica {
    /// Take ownership of `archive` and return a replica serving its full verified inventory.
    pub fn new(archive: DiskArchive) -> Self {
        let mut replica = Self {
            archive,
            keys: BTreeSet::new(),
            history: Retention::All,
            cutoff: 0,
        };
        replica.reindex();
        replica
    }

    /// Build a non-destructive serving view over locked `archive` at UTC seconds `now`.
    /// Return the replica or an error reading the local retention preference.
    pub fn attach(archive: DiskArchive, now: u64) -> Result<Self, ArchiveError> {
        let history = archive.history_setting()?;
        let mut replica = Self {
            archive,
            history,
            cutoff: history.cutoff(now),
            keys: BTreeSet::new(),
        };
        replica.reindex();
        Ok(replica)
    }

    /// Refresh the serving window at UTC seconds `now` without deleting any files.
    pub fn refresh_window(&mut self, now: u64) {
        let cutoff = self.history.cutoff(now);
        if self.cutoff != cutoff {
            self.cutoff = cutoff;
            self.reindex();
        }
    }

    /// Return a read-only view of the same archive used by network reconciliation.
    pub fn archive(&self) -> &DiskArchive {
        &self.archive
    }

    /// Import signed `block` locally and return the storage outcome or validation error.
    /// Preserve the local import contract independently of network clock tolerance.
    pub fn import(&mut self, block: &[u8]) -> Result<Insert, ArchiveError> {
        let meta = inspect(block)?;
        let result = self.archive.store(block)?;
        if result == Insert::Stored && u64::from(meta.timestamp) >= self.cutoff {
            self.keys.insert(key(
                meta.timestamp,
                meta.number,
                meta.journal,
                *blake3::hash(block).as_bytes(),
            ));
        }
        Ok(result)
    }

    /// Commit `text` from `device` to `recipient` at Unix `time` with optional `name`.
    /// Index only the durable tip and return it, propagating signing and storage failures.
    pub fn append_text(
        &mut self,
        device: &mut crate::Device,
        recipient: &crate::Contact,
        time: u32,
        text: &str,
        name: Option<&str>,
    ) -> Result<crate::JournalTip, crate::TextError> {
        let tip = device.append_text(&mut self.archive, recipient, time, text, name)?;
        self.keys.insert(key(tip.1, tip.0, device.journal(), tip.2));
        Ok(tip)
    }

    /// Restore the local setting under the archive lock before serving any requests.
    /// Open `archive` for service at UTC seconds `now`, applying optional policy override `selection`.
    /// Return the replica and cleanup report or a storage error.
    pub fn resume(
        archive: DiskArchive,
        selection: Option<Retention>,
        now: u64,
    ) -> Result<(Self, Cleanup), ArchiveError> {
        let saved = archive.history_setting()?;
        let mut replica = Self {
            archive,
            keys: BTreeSet::new(),
            history: saved,
            cutoff: 0,
        };
        let stats = replica.set_history(selection.unwrap_or(saved), now)?;
        Ok((replica, stats))
    }

    /// Expose the local selection without sending it to other nodes.
    /// Return the local policy currently applied to every journal.
    pub fn history(&self) -> Retention {
        self.history
    }

    /// Exclude preserved damaged segments from the visible inventory when they age out.
    /// Refresh the serving set in place from the archive and current cutoff.
    fn reindex(&mut self) {
        self.keys = self
            .archive
            .inventory()
            .filter(|(time, _, _, _)| u64::from(*time) >= self.cutoff)
            .map(|(time, n, j, h)| key(time, n, j, h))
            .collect();
    }

    /// Persist explicit policy changes, then expire old data and refresh the serving view.
    /// Apply `policy` at UTC seconds `now` and return cleanup statistics or a persistence error.
    pub fn set_history(&mut self, policy: Retention, now: u64) -> Result<Cleanup, ArchiveError> {
        self.archive.ensure_ready()?;
        let cutoff = policy.cutoff(now);
        if self.history != policy {
            self.archive.save_history(policy)?;
        }
        let stats = self.archive.expire(cutoff)?;
        self.history = policy;
        self.cutoff = cutoff;
        self.reindex();
        Ok(stats)
    }

    /// Apply a UTC day change once, without rewriting the saved preference.
    /// Reevaluate the day at `now`. Return optional cleanup statistics, propagating archive errors.
    pub fn rollover(&mut self, now: u64) -> Result<Option<Cleanup>, ArchiveError> {
        if self.cutoff == self.history.cutoff(now) {
            return Ok(None);
        }
        self.set_history(self.history, now).map(Some)
    }

    /// Check the local time at receipt even if the request preceded midnight.
    /// Return whether `id` predates the local history window at UTC seconds `now`.
    fn expired(&self, id: &Key, now: u64) -> bool {
        timestamp(id) < self.history.cutoff(now)
    }

    /// Return the number of blocks currently available to peers.
    pub fn count(&self) -> usize {
        self.keys.len()
    }

    /// Apply the same network time policy for local live imports and remote announcements.
    /// Check `block` at UTC seconds `now` and return its insertion outcome or a synchronization error.
    pub fn accept(&mut self, block: &[u8], now: u64) -> Result<Insert, SyncError> {
        let id = identify(block, now)?;
        if self.expired(&id, now) {
            return Err(SyncError::Expired);
        }
        self.commit(id, block)
    }

    /// Publish an inventory entry only after a successful durable append.
    /// Store `block` under verified key `id` and return its insertion status or an archive error.
    fn commit(&mut self, id: Key, block: &[u8]) -> Result<Insert, SyncError> {
        let result = self.archive.store(block)?;
        if result == Insert::Stored {
            self.keys.insert(id);
        }
        Ok(result)
    }

    /// Answer one strict request without allocating in proportion to peer-supplied values.
    /// Decode `query` and return a bounded response packet or a protocol or storage error.
    pub fn answer(&self, query: &[u8]) -> Result<Vec<u8>, SyncError> {
        self.archive.ensure_ready()?;
        let mut reply = vec![2];
        match query {
            [0] => {
                for id in self.keys.iter().rev().take(PAGE) {
                    reply.extend(id);
                }
            }
            [0, rest @ ..] if rest.len() == 76 => {
                let cursor: Key = rest.try_into().map_err(|_| SyncError::Packet)?;
                for id in self.keys.range(..cursor).rev().take(PAGE) {
                    reply.extend(id);
                }
            }
            [1, rest @ ..] if rest.len() == 76 => {
                let id: Key = rest.try_into().map_err(|_| SyncError::Packet)?;
                if !self.keys.contains(&id) {
                    return Ok(vec![4]);
                }
                let n = u64::from_be_bytes(id[4..12].try_into().map_err(|_| SyncError::Packet)?);
                let journal = id[12..44].try_into().map_err(|_| SyncError::Packet)?;
                let rows = self.archive.range(journal, n..=n, 1)?;
                reply[0] = 3;
                reply.extend(rows.first().ok_or(ArchiveError::Corrupt)?);
            }
            _ => return Err(SyncError::Packet),
        }
        Ok(reply)
    }
}

/// A single peer's pull cursor, with one outstanding request and at most one queued page.
#[derive(Default)]
pub struct Pull {
    before: Option<Key>,
    pending: VecDeque<Key>,
    last: bool,
}

/// Page from the newest known records towards older entries across every journal.
impl Pull {
    /// Encode the request for the current cursor or the next missing record.
    /// Return the encoded next request for this pull session.
    pub fn request(&self) -> Vec<u8> {
        let mut query = vec![u8::from(!self.pending.is_empty())];
        if let Some(id) = self.pending.front().or(self.before.as_ref()) {
            query.extend(id);
        }
        query
    }

    /// Consume a response once. Drop this session on error or completion.
    /// Apply `response` to `local` at UTC seconds `now`. Return the next request, no request on completion,
    /// or an error if the packet is unrelated, invalid or cannot be saved.
    pub fn advance(
        &mut self,
        response: &[u8],
        local: &mut Replica,
        now: u64,
    ) -> Result<Option<Vec<u8>>, SyncError> {
        if let Some(id) = self.pending.pop_front() {
            match response {
                _ if local.expired(&id, now) => self.last = true,
                [4] => {}
                [3, block @ ..]
                    if response.len() <= RESPONSE_MAX && identify(block, now)? == id =>
                {
                    if local.commit(id, block)? == Insert::Conflict {
                        return Err(SyncError::Packet);
                    }
                }
                _ => return Err(SyncError::Packet),
            }
        } else {
            let [2, raw @ ..] = response else {
                return Err(SyncError::Packet);
            };
            let (items, tail) = raw.as_chunks::<76>();
            if !tail.is_empty() || items.len() > PAGE {
                return Err(SyncError::Packet);
            }
            self.last = items.len() < PAGE;
            for &id in items {
                if self.before.is_some_and(|prev| id >= prev) || id[4..12] == [0; 8] {
                    return Err(SyncError::Packet);
                }
                self.before = Some(id);
                let time = u32::from_be_bytes(id[..4].try_into().map_err(|_| SyncError::Packet)?);
                if local.expired(&id, now) {
                    self.last = true;
                } else if in_window(time, now) && !local.keys.contains(&id) {
                    self.pending.push_back(id);
                }
            }
        }
        while self
            .pending
            .front()
            .is_some_and(|id| local.keys.contains(id) || local.expired(id, now))
        {
            self.pending.pop_front();
        }
        Ok((!self.last || !self.pending.is_empty()).then(|| self.request()))
    }
}
