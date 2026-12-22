//! Bounded listener statistics. Never retain addresses, content or native error text.
use super::{Multiaddr, Protocol, Server};

/// Public identity and connection state for one current or pinned transport.
#[derive(Debug, Clone)]
pub struct PeerState {
    /// Base58 transport identity, independent of message keys.
    pub id: String,
    /// An authenticated connection currently exists.
    pub connected: bool,
    /// The caller explicitly requested retries.
    pub pinned: bool,
    /// Distinct authenticated transports in lexical order. Empty while disconnected.
    pub routes: Vec<&'static str>,
}

/// Traffic counted once per application payload submitted or received.
#[derive(Default, Debug, Clone)]
pub struct Statistics {
    /// Connected transport identities.
    pub connected: u32,
    /// Explicit retry targets currently disconnected.
    pub waiting: u32,
    /// Newly accepted remote blocks.
    pub received_blocks: u64,
    /// Replies carrying a block and successful local gossip publications.
    pub sent_blocks: u64,
    /// Sync and gossip payload bytes received before validation.
    pub received_bytes: u64,
    /// Sync and gossip payload bytes queued, independent of delivery.
    pub sent_bytes: u64,
    /// Scheduled maintenance dials for explicit targets.
    pub retries: u64,
    /// Most recent transport or synchronization failure, if any.
    pub last_error: Option<&'static str>,
}

/// Progress for this listener only. A complete comparison covers one peer.
#[derive(Default, Debug, Clone)]
pub struct SyncStatus {
    /// True while the listener is available.
    pub running: bool,
    /// Peers with a pending inventory or record request.
    pub active: u32,
    /// UTC Unix seconds of the latest completed comparison.
    pub last_success: Option<u64>,
}

/// A consistent sample taken on the transport worker.
#[derive(Default, Debug, Clone)]
pub struct Activity {
    /// Aggregate counters for the listener.
    pub statistics: Statistics,
    /// Pull progress for this listener.
    pub sync: SyncStatus,
    /// Connected peers and disconnected retry targets in identity order.
    pub peers: Vec<PeerState>,
}

/// Read live connection state without retaining past peers.
impl Server {
    /// Return the current transport counters and distinct identities, including explicit `pins`.
    pub(super) fn activity(&self, pins: &[Multiaddr]) -> Activity {
        let pinned = pins
            .iter()
            .filter_map(|addr| match addr.iter().last() {
                Some(Protocol::P2p(id)) => Some(id),
                _ => None,
            })
            .collect::<std::collections::BTreeSet<_>>();
        let mut ids = pinned.clone();
        ids.extend(self.swarm.connected_peers().copied());
        let mut result = self.metrics.clone();
        result.sync.running = true;
        result.sync.active = self.active.len() as u32;
        for id in ids {
            let connected = self.swarm.is_connected(&id);
            if connected {
                result.statistics.connected += 1;
            } else {
                result.statistics.waiting += 1;
            }
            result.peers.push(PeerState {
                id: id.to_string(),
                connected,
                pinned: pinned.contains(&id),
                routes: self
                    .paths
                    .values()
                    .filter_map(|(peer, route)| (*peer == id).then_some(*route))
                    .collect::<std::collections::BTreeSet<_>>()
                    .into_iter()
                    .collect(),
            });
        }
        result
    }
}
