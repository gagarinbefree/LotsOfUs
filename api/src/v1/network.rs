//! Control a private swarm through the same account session as local messages.
use super::Session;
use lotsofus_node::network::embedded::Network;
pub use lotsofus_node::network::embedded::{NetworkError, NetworkStatus};

/// Expose explicit network lifecycle without leaking engine or libp2p types.
impl Session {
    /// Start a listener at optional IPv4 multiaddress `listen`, defaulting to loopback.
    /// Return bound addresses or an error. Leave the session offline on startup failure.
    pub fn start_network(&mut self, listen: Option<&str>) -> Result<NetworkStatus, NetworkError> {
        let live = self.archive.as_mut().ok_or(NetworkError::Closed)?;
        if live.network.is_some() {
            return Err(NetworkError::Running);
        }
        let network = Network::start(live.replica.clone(), listen)?;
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

    /// Queue a dial to pinned `address`. Return success on scheduling or a fixed failure.
    pub fn dial(&self, address: &str) -> Result<(), NetworkError> {
        self.schedule(address, false)
    }

    /// Keep a pinned `address` until stop. Return success on scheduling or a fixed failure.
    pub fn connect(&self, address: &str) -> Result<(), NetworkError> {
        self.schedule(address, true)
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
