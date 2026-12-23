//! In-memory Kademlia routing for one explicitly approved session.
use super::{Multiaddr, PeerId, Protocol, StreamProtocol};
use libp2p::{
    core::{Endpoint, transport::PortUse},
    kad,
    swarm::{
        ConnectionDenied, ConnectionId, FromSwarm, NetworkBehaviour, THandler, THandlerInEvent,
        THandlerOutEvent, ToSwarm,
    },
};
use std::task::{Context, Poll};

/// Keep directory traffic separate from unrelated libp2p networks.
const NAME: &str = "/lotsofus/kad/1.0.0";

/// Allow direct IPv4 TCP routes in `address` for exactly one scope.
/// Restrict `local` sessions to loopback. Exclude private and special-use ranges elsewhere.
pub(super) fn permitted(address: &Multiaddr, local: bool) -> bool {
    let mut parts = address.iter();
    let (Some(Protocol::Ip4(ip)), Some(Protocol::Tcp(port))) = (parts.next(), parts.next()) else {
        return false;
    };
    if port == 0 || !matches!(parts.next(), None | Some(Protocol::P2p(_))) || parts.next().is_some()
    {
        return false;
    }
    if local {
        return ip.is_loopback();
    }
    let [a, b, c, _] = ip.octets();
    !(ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_documentation()
        || a == 0
        || a >= 224
        || matches!(
            (a, b, c),
            (100, 64..=127, _) | (192, 0, 0) | (192, 88, 99) | (198, 18..=19, _)
        ))
}

/// Keep both query referrals and the routing table within the approved address scope.
pub(super) struct Directory {
    inner: kad::Behaviour<kad::store::MemoryStore>,
    local: bool,
}

impl Directory {
    /// Return a peer-only directory for transport `id` and loopback scope `local`.
    pub(super) fn new(id: PeerId, local: bool) -> Self {
        let mut config = kad::Config::new(StreamProtocol::new(NAME));
        config
            .set_record_filtering(kad::StoreInserts::FilterBoth)
            .set_kbucket_inserts(kad::BucketInserts::Manual)
            .set_replication_interval(None)
            .set_publication_interval(None)
            .set_provider_publication_interval(None);
        let mut inner = kad::Behaviour::with_config(id, kad::store::MemoryStore::new(id), config);
        inner.set_mode(Some(kad::Mode::Server));
        Self { inner, local }
    }

    /// Return whether `address` can be announced or dialed by this directory.
    pub(super) fn allows(&self, address: &Multiaddr) -> bool {
        permitted(address, self.local)
    }

    /// Add verified transport `peer` with its scoped Identify `info` to the routing table.
    pub(super) fn learn(&mut self, peer: PeerId, info: libp2p::identify::Info) {
        if !info.protocols.iter().any(|p| p.as_ref() == NAME) {
            return;
        }
        for address in info
            .listen_addrs
            .into_iter()
            .filter(|a| permitted(a, self.local))
            .take(3)
        {
            self.inner.add_address(&peer, address);
        }
    }
}

/// Filter untrusted addresses before handing candidates to the TCP transport.
impl NetworkBehaviour for Directory {
    type ConnectionHandler =
        <kad::Behaviour<kad::store::MemoryStore> as NetworkBehaviour>::ConnectionHandler;
    type ToSwarm = kad::Event;

    /// Return the inbound handler for authenticated `peer` on connection `id` between `local` and `remote`, or deny it.
    fn handle_established_inbound_connection(
        &mut self,
        id: ConnectionId,
        peer: PeerId,
        local: &Multiaddr,
        remote: &Multiaddr,
    ) -> Result<THandler<Self>, ConnectionDenied> {
        self.inner
            .handle_established_inbound_connection(id, peer, local, remote)
    }

    /// Restrict candidate routes for `peer` on `id` to the selected scope.
    /// Forward caller `addresses` and transport `role`, propagating any connection denial.
    fn handle_pending_outbound_connection(
        &mut self,
        id: ConnectionId,
        peer: Option<PeerId>,
        addresses: &[Multiaddr],
        role: Endpoint,
    ) -> Result<Vec<Multiaddr>, ConnectionDenied> {
        let mut candidates = self
            .inner
            .handle_pending_outbound_connection(id, peer, addresses, role)?;
        candidates.retain(|route| self.allows(route));
        candidates.truncate(3);
        Ok(candidates)
    }

    /// Return the handler for `peer` at `addr` with connection `id`, transport `role` and `port` reuse policy, or a denial.
    fn handle_established_outbound_connection(
        &mut self,
        id: ConnectionId,
        peer: PeerId,
        addr: &Multiaddr,
        role: Endpoint,
        port: PortUse,
    ) -> Result<THandler<Self>, ConnectionDenied> {
        self.inner
            .handle_established_outbound_connection(id, peer, addr, role, port)
    }

    /// Supply lifecycle `event` to the directory without advertising unrelated interfaces.
    fn on_swarm_event(&mut self, event: FromSwarm<'_>) {
        if let FromSwarm::NewListenAddr(e) = &event
            && !self.allows(e.addr)
        {
            return;
        }
        self.inner.on_swarm_event(event);
    }

    /// Dispatch protocol `event` for authenticated `peer` and connection `id`.
    fn on_connection_handler_event(
        &mut self,
        peer: PeerId,
        id: ConnectionId,
        event: THandlerOutEvent<Self>,
    ) {
        self.inner.on_connection_handler_event(peer, id, event);
    }

    /// Use task context `cx` to return the next routing action or register a wakeup.
    fn poll(
        &mut self,
        cx: &mut Context<'_>,
    ) -> Poll<ToSwarm<Self::ToSwarm, THandlerInEvent<Self>>> {
        self.inner.poll(cx)
    }
}
