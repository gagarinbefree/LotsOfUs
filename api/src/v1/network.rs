//! Control a private swarm through the same account session as local messages.
use super::Session;
pub use lotsofus_node::network::activity::{Activity, PeerState, Statistics, SyncStatus};
use lotsofus_node::network::embedded::Network;
pub use lotsofus_node::network::embedded::{NetworkError, NetworkStatus};

/// Expose explicit network lifecycle without leaking engine or libp2p types.
impl Session {
    /// Start a listener at optional IPv4 multiaddress `listen`, defaulting to loopback.
    /// Return bound addresses or an error. Leave the session offline on startup failure.
    pub fn start_network(&mut self, listen: Option<&str>) -> Result<NetworkStatus, NetworkError> {
        self.bootstrap(listen, false, &[])
    }

    /// Start a session at `listen` with local mDNS only for explicit `discover`.
    /// Pin `peers` for retries until stop. Return the initial snapshot or a
    /// fixed failure without changing the existing listener.
    pub fn bootstrap(
        &mut self,
        listen: Option<&str>,
        discover: bool,
        peers: &[String],
    ) -> Result<NetworkStatus, NetworkError> {
        let live = self.archive.as_mut().ok_or(NetworkError::Closed)?;
        if live.network.is_some() {
            return Err(NetworkError::Running);
        }
        let network = if !discover && peers.is_empty() {
            Network::start(live.replica.clone(), listen)?
        } else {
            Network::bootstrap(live.replica.clone(), listen, discover, peers)?
        };
        let status = network.status()?;
        live.network = Some(network);
        Ok(status)
    }

    /// Bind `listen` and opt in to Kademlia using only `peers` as initial seeds.
    /// Return the listener snapshot or reject invalid seeds and active sessions.
    pub fn discover(
        &mut self,
        listen: Option<&str>,
        peers: &[String],
    ) -> Result<NetworkStatus, NetworkError> {
        let live = self.archive.as_mut().ok_or(NetworkError::Closed)?;
        if live.network.is_some() {
            return Err(NetworkError::Running);
        }
        let network = Network::discover(live.replica.clone(), listen, peers)?;
        let status = network.status()?;
        live.network = Some(network);
        Ok(status)
    }

    /// Start a listener on `listen` using `peers` for AutoNAT and relay fallback.
    /// Return the initial snapshot or a fixed network error without changing an active listener.
    pub fn traverse(
        &mut self,
        listen: Option<&str>,
        peers: &[String],
    ) -> Result<NetworkStatus, NetworkError> {
        let live = self.archive.as_mut().ok_or(NetworkError::Closed)?;
        if live.network.is_some() {
            return Err(NetworkError::Running);
        }
        let network = Network::traverse(live.replica.clone(), listen, peers)?;
        let status = network.status()?;
        live.network = Some(network);
        Ok(status)
    }

    /// Bind `listen` locally and request a circuit reservation from `address`.
    /// Return the initial snapshot. Poll status for the asynchronous reservation.
    pub fn relay(
        &mut self,
        listen: Option<&str>,
        address: &str,
    ) -> Result<NetworkStatus, NetworkError> {
        let live = self.archive.as_mut().ok_or(NetworkError::Closed)?;
        if live.network.is_some() {
            return Err(NetworkError::Running);
        }
        let network = Network::relay(live.replica.clone(), listen, address)?;
        let status = network.status()?;
        live.network = Some(network);
        Ok(status)
    }

    /// Return bound addresses and connected peer count or a closed or unavailable error.
    pub fn network_status(&self) -> Result<NetworkStatus, NetworkError> {
        let live = self.archive.as_ref().ok_or(NetworkError::Closed)?;
        live.network
            .as_ref()
            .map_or_else(|| Ok(NetworkStatus::default()), Network::status)
    }

    /// Return one consistent sample, a stopped default or an archive or worker error.
    pub fn network_activity(&self) -> Result<Activity, NetworkError> {
        self.archive
            .as_ref()
            .ok_or(NetworkError::Closed)?
            .network
            .as_ref()
            .map_or_else(|| Ok(Activity::default()), Network::activity)
    }

    /// Return this listener's counters, propagating archive and worker errors.
    pub fn network_statistics(&self) -> Result<Statistics, NetworkError> {
        Ok(self.network_activity()?.statistics)
    }

    /// Return distinct connected and pinned identities or an archive or worker error.
    pub fn network_peers(&self) -> Result<Vec<PeerState>, NetworkError> {
        Ok(self.network_activity()?.peers)
    }

    /// Return comparison progress or an archive or worker error.
    pub fn sync_status(&self) -> Result<SyncStatus, NetworkError> {
        Ok(self.network_activity()?.sync)
    }

    /// Request an early comparison and retry of existing routes after a network change.
    /// Return success when queued or a closed, stopped or unavailable error.
    pub fn refresh_network(&self) -> Result<(), NetworkError> {
        self.archive
            .as_ref()
            .ok_or(NetworkError::Closed)?
            .network
            .as_ref()
            .ok_or(NetworkError::Stopped)?
            .refresh()
    }

    /// Queue a dial to pinned `address`. Return success on scheduling or a fixed failure.
    pub fn dial(&self, address: &str) -> Result<(), NetworkError> {
        self.schedule(address, false)
    }

    /// Keep a pinned `address` until stop. Return success on scheduling or a fixed failure.
    pub fn connect(&self, address: &str) -> Result<(), NetworkError> {
        self.schedule(address, true)
    }

    /// Replace retry routes for a single transport identity with explicit `peers`.
    /// Return acceptance or a fixed validation, archive or worker error.
    pub fn connect_routes(&self, peers: &[String]) -> Result<(), NetworkError> {
        self.archive
            .as_ref()
            .ok_or(NetworkError::Closed)?
            .network
            .as_ref()
            .ok_or(NetworkError::Stopped)?
            .connect_routes(peers)
    }

    /// Schedule `address` with optional `retry` and return the worker acknowledgement.
    fn schedule(&self, address: &str, retry: bool) -> Result<(), NetworkError> {
        self.archive
            .as_ref()
            .ok_or(NetworkError::Closed)?
            .network
            .as_ref()
            .ok_or(NetworkError::Stopped)?
            .dial(address, retry)
    }

    /// Wait for transport shutdown, retaining the archive. Fail only when detached.
    pub fn stop_network(&mut self) -> Result<(), NetworkError> {
        self.archive.as_mut().ok_or(NetworkError::Closed)?.network = None;
        Ok(())
    }
}
