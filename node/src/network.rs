//! Opt-in libp2p adapter shared by the console's local and LAN modes.
/// Public diagnostics scoped to a running worker.
pub mod activity;
/// Independent Circuit Relay v2 process.
pub mod circuit;
/// Explicit transport-only Kademlia discovery.
mod directory;
/// Lifecycle for clients sharing a locked archive with the swarm.
pub mod embedded;
/// Explicit opt-in to a stable transport identity and local bootstrap configuration.
mod profile;
use crate::codec::Codec;
use futures::StreamExt;
use libp2p::{
    Multiaddr, PeerId, StreamProtocol, Swarm, SwarmBuilder, connection_limits, gossipsub as gossip,
    mdns,
    multiaddr::Protocol,
    noise, request_response as rr,
    swarm::{NetworkBehaviour, SwarmEvent, behaviour::toggle::Toggle},
    tcp, yamux,
};
use lotsofus_core::{
    Cleanup, DiskArchive, Insert, Retention,
    sync::{PROTOCOL, Pull, Replica, SyncError, TOPIC},
};
use std::{
    collections::HashMap,
    error::Error,
    ffi::OsString,
    io::{self, BufRead},
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::mpsc;

/// Keep all untrusted error details inside the adapter.
type Failure = Box<dyn Error + Send + Sync>;

/// Restrict network activity to listeners and bootstrap peers explicitly selected by the operator.
struct Options {
    persistent: bool,
    listen: Multiaddr,
    peers: Vec<Multiaddr>,
    discover: bool,
    history: Option<Retention>,
}

/// Parse a complete remote address and pin the expected transport identity.
/// Return the parsed peer address from `value` or reject an absent or invalid peer identifier.
fn remote(value: &str) -> Result<Multiaddr, Failure> {
    let addr: Multiaddr = value.parse()?;
    if addr.iter().any(|p| p == Protocol::P2pCircuit)
        || !matches!(addr.iter().last(), Some(Protocol::P2p(_)))
    {
        return Err("missing peer id".into());
    }
    Ok(addr)
}

/// Default to an ephemeral loopback port with no local advertisements.
/// Return listener, history and peer options parsed from `args` or a usage error.
fn options(args: &[OsString]) -> Result<Options, Failure> {
    let mut config = Options {
        persistent: false,
        listen: "/ip4/127.0.0.1/tcp/0".parse()?,
        peers: Vec::new(),
        discover: false,
        history: None,
    };
    let mut args = args
        .iter()
        .map(|arg| arg.to_str().ok_or("invalid argument"));
    while let Some(arg) = args.next() {
        match arg? {
            "--config" if !config.persistent => profile::configure(
                &mut config,
                Path::new(args.next().ok_or("missing config")??),
            )?,
            "--listen" => config.listen = args.next().ok_or("missing address")??.parse()?,
            "--peer" => config
                .peers
                .push(remote(args.next().ok_or("missing peer")??)?),
            "--history" if config.history.is_none() => {
                config.history = Some(args.next().ok_or("missing history")??.parse()?)
            }
            "--mdns" => config.discover = true,
            _ => return Err("unknown option".into()),
        }
    }
    Ok(config)
}

/// Combine bounded request-response, live announcements and optional multicast discovery.
#[derive(NetworkBehaviour)]
struct Behaviour {
    // Derive calls handlers in field order. Reject excess connections before the
    // request-response handler remembers a path that will never receive a close event.
    limits: connection_limits::Behaviour,
    routes: libp2p::relay::client::Behaviour,
    identify: Toggle<libp2p::identify::Behaviour>,
    upgrade: Toggle<libp2p::dcutr::Behaviour>,
    probe: Toggle<libp2p::autonat::Behaviour>,
    directory: Toggle<directory::Directory>,
    sync: rr::Behaviour<Codec>,
    live: gossip::Behaviour,
    discovery: Toggle<mdns::tokio::Behaviour>,
}

/// Reject unrelated local endpoints and keep directory mode separate from classic listeners.
/// Return a setup error if the transport cannot start.
#[tokio::test]
async fn directory_scope() -> Result<(), Failure> {
    assert!(build(false)?.behaviour().directory.as_ref().is_none());
    for (input, public, local) in [
        ("/ip4/127.0.0.1/tcp/9", false, true),
        ("/ip4/10.1.1.1/tcp/9", false, false),
        ("/ip4/169.254.1.1/tcp/9", false, false),
        ("/ip4/100.64.1.1/tcp/9", false, false),
        ("/ip4/192.0.2.1/tcp/9", false, false),
        ("/ip4/8.8.8.8/tcp/9", true, false),
        ("/ip4/8.8.8.8/tcp/0", false, false),
        ("/ip4/8.8.8.8/tcp/9/p2p-circuit", false, false),
    ] {
        let addr = input.parse()?;
        assert_eq!(directory::permitted(&addr, false), public);
        assert_eq!(directory::permitted(&addr, true), local);
    }
    Ok(())
}

/// Check that a plain listener and a legacy relay never start reachability probes.
/// Return a setup error when a test swarm cannot be built.
#[tokio::test]
async fn explicit_probes_only() -> Result<(), Failure> {
    assert!(build(false)?.behaviour().probe.as_ref().is_none());
    for enabled in [false, true] {
        let transport = build_with(
            false,
            libp2p::identity::Keypair::generate_ed25519(),
            true,
            enabled,
            None,
        )?;
        assert_eq!(transport.behaviour().probe.as_ref().is_some(), enabled);
        assert!(transport.behaviour().upgrade.as_ref().is_some());
    }
    Ok(())
}

/// Generate a new transport identity per start, independent of message signing keys.
/// Use `discover` to enable local discovery. Return the configured swarm or a setup error.
fn build(discover: bool) -> Result<Swarm<Behaviour>, Failure> {
    build_with(
        discover,
        libp2p::identity::Keypair::generate_ed25519(),
        false,
        false,
        None,
    )
}

/// Bind transport credentials from `identity` and enable mDNS only for `discover`.
/// Enable Identify and DCUtR for `traversal` and AutoNAT only with extra `probe` consent.
/// Use `directory_local` for optional loopback or public discovery. Return an idle swarm or a setup failure.
fn build_with(
    discover: bool,
    identity: libp2p::identity::Keypair,
    traversal: bool,
    probe: bool,
    directory_local: Option<bool>,
) -> Result<Swarm<Behaviour>, Failure> {
    let mut swarm = SwarmBuilder::with_existing_identity(identity)
        .with_tokio()
        .with_tcp(
            tcp::Config::default().nodelay(true),
            noise::Config::new,
            yamux::Config::default,
        )?
        .with_quic()
        .with_relay_client(noise::Config::new, yamux::Config::default)?
        .with_behaviour(|key, routes| -> Result<Behaviour, Failure> {
            let config = gossip::ConfigBuilder::default()
                .validation_mode(gossip::ValidationMode::Anonymous)
                .validate_messages()
                .message_id_fn(|msg| {
                    gossip::MessageId::from(blake3::hash(&msg.data).as_bytes().to_vec())
                })
                .max_transmit_size(70_000)
                .build()?;
            let live = gossip::Behaviour::new(gossip::MessageAuthenticity::Anonymous, config)?;
            let sync = rr::Behaviour::new(
                [(StreamProtocol::new(PROTOCOL), rr::ProtocolSupport::Full)],
                rr::Config::default()
                    .with_request_timeout(Duration::from_secs(10))
                    .with_max_concurrent_streams(8),
            );
            let discovery = discover
                .then(|| {
                    mdns::tokio::Behaviour::new(mdns::Config::default(), key.public().to_peer_id())
                })
                .transpose()?
                .into();
            let limits = connection_limits::Behaviour::new(
                connection_limits::ConnectionLimits::default()
                    .with_max_established(Some(32))
                    .with_max_pending_incoming(Some(16))
                    .with_max_established_per_peer(Some(if traversal { 2 } else { 1 })),
            );
            Ok(Behaviour {
                limits,
                routes,
                probe: probe.then(|| circuit::reachability(key, false)).into(),
                directory: directory_local
                    .map(|local| directory::Directory::new(key.public().to_peer_id(), local))
                    .into(),
                identify: (traversal || directory_local.is_some())
                    .then(|| circuit::identification(key))
                    .into(),
                upgrade: traversal
                    .then(|| libp2p::dcutr::Behaviour::new(key.public().to_peer_id()))
                    .into(),
                sync,
                live,
                discovery,
            })
        })?
        .with_swarm_config(|cfg| cfg.with_idle_connection_timeout(Duration::from_secs(60)))
        .build();
    swarm
        .behaviour_mut()
        .live
        .subscribe(&gossip::IdentTopic::new(TOPIC))?;
    Ok(swarm)
}

/// Use the local clock for every inbound record, independent of peer timestamps.
/// Return local Unix time in seconds, falling back to zero before the epoch.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Persistent rotation and a small burst budget for one explicitly approved identity.
#[derive(Default)]
struct RouteOrder {
    /// Offset to use for the next ordered dial.
    next: usize,
    /// Approved route index of the last outbound connection. Never store a learned address.
    candidate: Option<(libp2p::swarm::ConnectionId, usize)>,
    /// First expedited attempt in this ten-second window and attempts already used.
    window: Option<(std::time::Instant, usize)>,
}

impl RouteOrder {
    /// Remember the position of authenticated outbound `address` for `peer` on
    /// `connection` only if it matches one of the approved `pins` exactly.
    fn established(
        &mut self,
        peer: PeerId,
        connection: libp2p::swarm::ConnectionId,
        address: &Multiaddr,
        pins: &[Multiaddr],
    ) {
        self.candidate = pins
            .iter()
            .filter(|pin| pin.iter().last() == Some(Protocol::P2p(peer)))
            .position(|pin| pin == address)
            .map(|index| (connection, index));
    }

    /// Prefer the route after a successful sync on `connection`. Skip it after a timeout.
    fn outcome(&mut self, connection: libp2p::swarm::ConnectionId, success: bool) {
        if let Some((id, index)) = self.candidate
            && id == connection
        {
            self.next = index + usize::from(!success);
        }
    }

    /// Spend one extra dial for `count` candidate routes at `now`. Return false
    /// for single paths and after at most two quick retries in ten seconds.
    fn allow_search(&mut self, count: usize, now: std::time::Instant) -> bool {
        if count < 2 {
            return false;
        }
        let (start, used) = self.window.get_or_insert((now, 0));
        if now.duration_since(*start) >= Duration::from_secs(10) {
            *start = now;
            *used = 0;
        }
        if *used >= (count - 1).min(2) {
            return false;
        }
        *used += 1;
        true
    }
}

/// Remember a bounded comparison state per connected peer.
enum InventoryCheck {
    /// Digest of the first page and number of deferred tails.
    Paged(blake3::Hash, u8),
    /// Digest of a complete inventory and whether the next timer may skip a probe.
    Complete(blake3::Hash, bool),
}

/// Maintain one bounded pull cursor per connected peer.
struct Server {
    /// Live mDNS candidates owned only by the elected dialer.
    nearby: HashMap<PeerId, Multiaddr>,
    swarm: Swarm<Behaviour>,
    /// Transport labels for live connections only. Keep both paths during an upgrade.
    paths: HashMap<libp2p::swarm::ConnectionId, (PeerId, &'static str)>,

    /// Lifetime counters without archived identities or addresses.
    metrics: activity::Activity,
    /// First-page digest and consecutive skipped tails per live peer.
    heads: HashMap<PeerId, InventoryCheck>,
    /// Next preferred route for each explicitly configured multi-route identity.
    rotation: HashMap<PeerId, RouteOrder>,
    active: HashMap<PeerId, (rr::OutboundRequestId, Pull)>,
    console: bool,
}

/// Keep packet validation in the core and route only verified records through the swarm.
impl Server {
    /// Output public counters without printing addresses of remote peers or message contents.
    /// Print a local status summary of `replica` without returning data.
    fn report(&self, replica: &Replica) {
        if self.console {
            println!("indexed={}", replica.count());
        }
    }

    /// Discard pre-change requests and start a fresh comparison with every connected peer.
    /// For `replica` publish the cleanup counters in `stats` and reset comparison state in place.
    fn history_changed(&mut self, stats: Cleanup, replica: &Replica) {
        self.active.clear();
        self.heads.clear();
        println!(
            "history={} removed={} preserved={}",
            replica.history(),
            stats.removed,
            stats.preserved
        );
        self.report(replica);
        self.tick(&[], false);
    }

    /// Keep a slower peer's outstanding request until it finishes or times out.
    /// Start a comparison with `peer` when no request is pending. Results arrive as events.
    fn refresh(&mut self, peer: PeerId) {
        if !self.active.contains_key(&peer) {
            let pull = Pull::default();
            self.send(peer, pull.request(), pull);
        }
    }

    /// Correlate responses with both the transport identity and local request number.
    /// Queue request `bytes` for `peer` and save `pull` until its response arrives.
    fn send(&mut self, peer: PeerId, bytes: Vec<u8>, pull: Pull) {
        self.metrics.statistics.sent_bytes += bytes.len() as u64;
        let id = self.swarm.behaviour_mut().sync.send_request(&peer, bytes);
        self.active.insert(peer, (id, pull));
    }

    /// Never apply a stale response after a reconnect or a failed exchange.
    /// Remove and return the session for `peer` and request `id`, or none for an unrelated reply.
    fn take(&mut self, peer: PeerId, id: rr::OutboundRequestId) -> Option<Pull> {
        if self.active.get(&peer)?.0 != id {
            return None;
        }
        self.active.remove(&peer).map(|(_, pull)| pull)
    }

    /// Discard the matching pull for `peer` and request `id`. Return whether
    /// `error` timed out on a current request to a retry target in `pins`.
    fn failed_request(
        &mut self,
        peer: PeerId,
        id: rr::OutboundRequestId,
        error: &rr::OutboundFailure,
        pins: &[Multiaddr],
    ) -> bool {
        if self.take(peer, id).is_none() {
            return false;
        }
        self.heads.remove(&peer);
        let timeout = matches!(error, rr::OutboundFailure::Timeout);
        self.metrics.statistics.last_error = Some(if timeout { "timeout" } else { "request" });
        timeout
            && pins
                .iter()
                .any(|addr| addr.iter().last() == Some(Protocol::P2p(peer)))
    }

    /// Remember the verified first `page` from `peer`. Return true only if
    /// `next` continues an unchanged inventory and fewer than five tails were skipped.
    fn defer_tail(&mut self, peer: PeerId, page: &[u8], next: &[u8]) -> bool {
        let digest = blake3::hash(page);
        if next.first() == Some(&0)
            && let Some(InventoryCheck::Paged(previous, skipped)) = self.heads.get_mut(&peer)
            && *previous == digest
            && *skipped < 5
        {
            *skipped += 1;
            return true;
        }
        self.heads.insert(peer, InventoryCheck::Paged(digest, 0));
        false
    }

    /// Serve requests and progress each inbound page independently.
    /// Handle the request or reply for `replica` in `event` and update pending sessions in place.
    /// Use `pins` to distinguish retry targets from one-shot connections.
    fn exchange(
        &mut self,
        replica: &mut Replica,
        event: rr::Event<Vec<u8>, Vec<u8>>,
        pins: &[Multiaddr],
    ) {
        match event {
            rr::Event::Message {
                peer,
                message,
                connection_id,
            } => match message {
                rr::Message::Request {
                    request, channel, ..
                } => {
                    self.metrics.statistics.received_bytes += request.len() as u64;
                    if let Ok(reply) = replica.answer(&request) {
                        let bytes = reply.len() as u64;
                        let block = reply.first() == Some(&3);
                        if self
                            .swarm
                            .behaviour_mut()
                            .sync
                            .send_response(channel, reply)
                            .is_ok()
                        {
                            self.metrics.statistics.sent_bytes += bytes;
                            self.metrics.statistics.sent_blocks += u64::from(block);
                        }
                    }
                }
                rr::Message::Response {
                    request_id,
                    response,
                } => {
                    self.metrics.statistics.received_bytes += response.len() as u64;
                    if let Some(mut pull) = self.take(peer, request_id) {
                        let before = replica.count();
                        let initial = response.first() == Some(&2) && pull.request() == [0];
                        if response == [4] {
                            self.heads.remove(&peer);
                        }
                        match pull.advance(&response, replica, now()) {
                            Ok(Some(bytes)) => {
                                if !initial || !self.defer_tail(peer, &response, &bytes) {
                                    self.send(peer, bytes, pull);
                                }
                            }
                            Ok(None) => {
                                if initial {
                                    let digest = blake3::hash(&response);
                                    let same = matches!(self.heads.get(&peer),Some(InventoryCheck::Complete(last,_)) if *last==digest);
                                    self.heads
                                        .insert(peer, InventoryCheck::Complete(digest, same));
                                }
                                if let Some(order) = self.rotation.get_mut(&peer) {
                                    order.outcome(connection_id, true);
                                }
                                self.metrics.sync.last_success = Some(now());
                                if self.console {
                                    println!("synced");
                                }
                            }
                            Err(_) => {
                                self.heads.remove(&peer);
                                self.metrics.statistics.last_error = Some("sync");
                                if self.console {
                                    eprintln!("sync rejected");
                                }
                            }
                        }
                        if replica.count() > before {
                            self.metrics.statistics.received_blocks += 1;
                            self.report(replica);
                        }
                    }
                }
            },
            rr::Event::OutboundFailure {
                peer,
                request_id,
                connection_id,
                error,
            } if self.failed_request(peer, request_id, &error, pins) => {
                if let Some(order) = self.rotation.get_mut(&peer) {
                    order.outcome(connection_id, false);
                }
                // A silent path can remain established and block the next pinned dial.
                self.swarm.close_connection(connection_id);
            }
            _ => {}
        }
    }

    /// Validate signatures, time and chain links before allowing gossip forwarding.
    /// Process a gossip `event`, updating `replica` only for valid announcements.
    fn live(&mut self, replica: &mut Replica, event: gossip::Event) {
        if self.console
            && let gossip::Event::Subscribed { ref topic, .. } = event
            && *topic == gossip::IdentTopic::new(TOPIC).hash()
        {
            println!("subscribed");
        }
        if let gossip::Event::Message {
            message_id,
            propagation_source,
            message,
        } = event
        {
            self.metrics.statistics.received_bytes += message.data.len() as u64;
            let verdict = match replica.accept(&message.data, now()) {
                Ok(Insert::Stored) => {
                    self.metrics.statistics.received_blocks += 1;
                    if self.console {
                        println!("live");
                    }
                    self.report(replica);
                    gossip::MessageAcceptance::Accept
                }
                Ok(Insert::Duplicate) => gossip::MessageAcceptance::Accept,
                Err(SyncError::Expired) => gossip::MessageAcceptance::Ignore,
                _ => gossip::MessageAcceptance::Reject,
            };
            self.swarm
                .behaviour_mut()
                .live
                .report_message_validation_result(&message_id, &propagation_source, verdict);
        }
    }

    /// React to peer discovery, authenticated connections, and transport-specific events.
    /// Dispatch the swarm `event` for `replica` and return success or a fatal network error.
    /// Pass the current retry addresses in `pins` to the sync handler.
    fn event(
        &mut self,
        replica: &mut Replica,
        event: SwarmEvent<BehaviourEvent>,
        pins: &[Multiaddr],
    ) -> Result<(), Failure> {
        match event {
            SwarmEvent::NewListenAddr { address, .. } if self.console => {
                println!("listening {address}/p2p/{}", self.swarm.local_peer_id())
            }
            SwarmEvent::ListenerClosed { .. } => return Err("listener closed".into()),
            SwarmEvent::ConnectionEstablished {
                peer_id,
                connection_id,
                endpoint,
                ..
            } => {
                let route = if endpoint.is_relayed() {
                    "relay"
                } else if endpoint
                    .get_remote_address()
                    .iter()
                    .any(|p| p == Protocol::QuicV1)
                {
                    "quic"
                } else {
                    "tcp"
                };
                if endpoint.is_dialer()
                    && let Some(order) = self.rotation.get_mut(&peer_id)
                {
                    order.established(peer_id, connection_id, endpoint.get_remote_address(), pins);
                }
                self.paths.insert(connection_id, (peer_id, route));
                if self.console {
                    println!("connected");
                }
                self.refresh(peer_id);
            }
            SwarmEvent::ConnectionClosed {
                peer_id,
                num_established,
                connection_id,
                ..
            } => {
                self.paths.remove(&connection_id);
                if num_established == 0 {
                    self.active.remove(&peer_id);
                    self.heads.remove(&peer_id);
                    self.search_routes(peer_id, pins);
                }
            }
            SwarmEvent::Behaviour(BehaviourEvent::Directory(event)) => {
                let _ = event;
            }
            SwarmEvent::Behaviour(BehaviourEvent::Identify(
                libp2p::identify::Event::Received { peer_id, info, .. },
            )) => {
                if let Some(directory) = self.swarm.behaviour_mut().directory.as_mut() {
                    directory.learn(peer_id, info);
                }
            }
            SwarmEvent::Behaviour(BehaviourEvent::Probe(event)) => {
                let _ = event;
            }
            SwarmEvent::Behaviour(BehaviourEvent::Routes(event)) => {
                let _ = event;
            }
            SwarmEvent::Behaviour(BehaviourEvent::Upgrade(event)) => {
                let _ = event;
            }
            SwarmEvent::Behaviour(BehaviourEvent::Sync(event)) => {
                self.exchange(replica, event, pins)
            }
            SwarmEvent::Behaviour(BehaviourEvent::Live(event)) => self.live(replica, event),
            SwarmEvent::Behaviour(BehaviourEvent::Discovery(mdns::Event::Discovered(peers))) => {
                for (id, address) in peers {
                    // Simultaneous TCP dials may lose both connections to the one-per-peer limit.
                    if !address.iter().any(|p| p == Protocol::P2pCircuit)
                        && self.swarm.local_peer_id() < &id
                        && (self.nearby.len() < 32 || self.nearby.contains_key(&id))
                        && let Ok(addr) = address.with_p2p(id)
                    {
                        self.nearby.insert(id, addr.clone());
                        self.dial_pinned(id, vec![addr]);
                    }
                }
            }
            SwarmEvent::Behaviour(BehaviourEvent::Discovery(mdns::Event::Expired(peers))) => {
                for (id, address) in peers {
                    if let Ok(expired) = address.with_p2p(id)
                        && self.nearby.get(&id) == Some(&expired)
                    {
                        self.nearby.remove(&id);
                    }
                }
            }
            SwarmEvent::OutgoingConnectionError { peer_id, error, .. } => {
                if let Some(peer) = peer_id
                    && matches!(error, libp2p::swarm::DialError::WrongPeerId { .. })
                {
                    self.search_routes(peer, pins);
                }
                self.metrics.statistics.last_error = Some("dial");
                if self.console {
                    eprintln!("connection failed");
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Handle operator actions locally. No remote protocol accepts filenames or shell commands.
    /// Run one console `line` for `replica` and return success or a local command error.
    fn command(&mut self, replica: &mut Replica, line: &str) -> Result<(), Failure> {
        if let Some(path) = line.strip_prefix("import ") {
            let block = super::read_block(Path::new(path))?;
            match replica.accept(&block, now())? {
                Insert::Stored => {
                    let _ = self
                        .swarm
                        .behaviour_mut()
                        .live
                        .publish(gossip::IdentTopic::new(TOPIC), block);
                    self.report(replica);
                }
                Insert::Duplicate => println!("duplicate"),
                Insert::Conflict => println!("conflict"),
            }
        } else if let Some(addr) = line.strip_prefix("dial ") {
            self.swarm.dial(remote(addr)?)?;
        } else if line == "history" {
            println!("history={}", replica.history());
        } else if line == "stats" {
            println!(
                "peers={} indexed={} history={}",
                self.swarm.connected_peers().count(),
                replica.count(),
                replica.history()
            );
        } else if line == "status" {
            self.report(replica);
        } else {
            return Err("unknown command".into());
        }
        Ok(())
    }

    /// Try the next approved path to `peer` after a lost connection or identity
    /// mismatch. Only current `pins` qualify. The ordinary timer remains the fallback.
    fn search_routes(&mut self, peer: PeerId, pins: &[Multiaddr]) {
        let Some(order) = self.rotation.get_mut(&peer) else {
            return;
        };
        let routes: Vec<_> = pins
            .iter()
            .filter(|address| address.iter().last() == Some(Protocol::P2p(peer)))
            .cloned()
            .collect();
        if order.allow_search(routes.len(), std::time::Instant::now()) {
            self.dial_routes(&routes, true);
        }
    }

    /// Dial only the supplied `routes` for `peer` when disconnected and idle.
    /// Return true when a new attempt was scheduled.
    fn dial_pinned(&mut self, peer: PeerId, routes: Vec<Multiaddr>) -> bool {
        use libp2p::swarm::dial_opts::{DialOpts, PeerCondition};
        let opts = DialOpts::peer_id(peer)
            .condition(PeerCondition::DisconnectedAndNotDialing)
            // Avoid reusing a TCP tuple still in TIME_WAIT after an active close.
            .allocate_new_port()
            .override_dial_concurrency_factor(std::num::NonZeroU8::MIN)
            .addresses(routes)
            .build();
        self.swarm.dial(opts).is_ok()
    }

    /// Try only explicit `peers`, grouped by pinned identity. Count scheduled
    /// attempts when `retry` is true. Rotate the first route after each new dial.
    fn dial_routes(&mut self, peers: &[Multiaddr], retry: bool) {
        let mut groups = std::collections::BTreeMap::<PeerId, Vec<Multiaddr>>::new();
        for addr in peers {
            if let Some(Protocol::P2p(peer)) = addr.iter().last() {
                let group = groups.entry(peer).or_default();
                if !group.contains(addr) {
                    group.push(addr.clone());
                }
            }
        }
        for (peer, mut routes) in groups {
            let count = routes.len();
            let start = self.rotation.get(&peer).map_or(0, |order| order.next) % count;
            routes.rotate_left(start);
            if self.dial_pinned(peer, routes) {
                self.metrics.statistics.retries += u64::from(retry);
                if count > 1 {
                    self.rotation.entry(peer).or_default().next = (start + 1) % count;
                }
            }
        }
    }

    /// Consume at most one quiet timer slot for `peer` after two identical,
    /// complete inventories. Return true when the next comparison is due.
    fn probe_due(&mut self, peer: PeerId) -> bool {
        if let Some(InventoryCheck::Complete(_, skip)) = self.heads.get_mut(&peer) {
            return !std::mem::take(skip);
        }
        true
    }

    /// Periodic comparison repairs lost announcements and redials configured bootstrap addresses.
    /// Retry `peers` and schedule comparisons. Only a `periodic` timer may skip a quiet peer.
    fn tick(&mut self, peers: &[Multiaddr], periodic: bool) {
        self.dial_routes(peers, true);
        for (id, addr) in self.nearby.clone() {
            self.dial_pinned(id, vec![addr]);
        }
        for id in self.swarm.connected_peers().copied().collect::<Vec<_>>() {
            if !periodic || self.probe_due(id) {
                self.refresh(id);
            }
        }
    }
}

/// Read local commands on a dedicated thread so EOF never stops a background listener.
/// Return the receiver of console lines from a dedicated input thread.
fn commands() -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel(16);
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if tx.blocking_send(line).is_err() {
                break;
            }
        }
    });
    rx
}

/// Run until Ctrl+C, a local quit command or a fatal listener error.
/// Open archive `root` with CLI options `args`. Resolve on shutdown or propagate startup and transport errors.
#[tokio::main(worker_threads = 2)]
pub async fn serve(root: &Path, args: &[OsString]) -> Result<(), Failure> {
    let opts = options(args)?;
    let archive = DiskArchive::open(root)?;
    let report = archive.report();
    if report.rejected + report.conflicts + report.incomplete > 0 {
        eprintln!("archive needs inspection");
    }
    let mut swarm = if opts.persistent {
        build_with(opts.discover, profile::identity(root)?, false, false, None)?
    } else {
        build(opts.discover)?
    };
    swarm.listen_on(opts.listen)?;
    let (mut replica, stats) = Replica::resume(archive, opts.history, now())?;
    if stats.removed > 0 || stats.preserved > 0 {
        eprintln!(
            "history={} removed={} preserved={}",
            replica.history(),
            stats.removed,
            stats.preserved
        );
    }
    let mut server = Server {
        console: true,
        swarm,
        nearby: HashMap::new(),
        rotation: HashMap::new(),
        heads: HashMap::new(),
        active: HashMap::new(),
        paths: HashMap::new(),
        metrics: activity::Activity::default(),
    };
    let mut input = commands();
    let mut interval = tokio::time::interval(Duration::from_secs(10));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let signal = tokio::signal::ctrl_c();
    tokio::pin!(signal);
    loop {
        if let Some(stats) = replica.rollover(now())? {
            server.history_changed(stats, &replica);
        }
        tokio::select! {
            event=server.swarm.select_next_some()=>server.event(&mut replica,event,&opts.peers)?,
            _=interval.tick()=>{
                server.tick(&opts.peers,true);
                if opts.persistent {server.command(&mut replica,"stats")?;}
            },
            Some(line)=input.recv()=>{
                if line=="quit" {break;}
                if let Some(value)=line.strip_prefix("history ") {
                    match value.parse::<Retention>(){
                        Ok(policy)=>{
                            let stats=replica.set_history(policy,now())?;
                            server.history_changed(stats,&replica);
                        }
                        Err(_)=>eprintln!("expected a positive day count or all"),
                    }
                } else if server.command(&mut replica,&line).is_err(){eprintln!("command rejected");}
            }
            _=&mut signal=>break,
        }
    }
    drop(server);
    println!("stopped");
    Ok(())
}

/// Cover discovery policy without advertising a real LAN presence during tests.
#[cfg(test)]
mod tests {
    use super::*;

    /// Feed an authenticated peer's response into the live adapter for each
    /// outstanding request from `server` to `peer`, reading `source` into `local`.
    /// Return the number of exchanges or a fixture failure.
    fn compare(
        server: &mut Server,
        peer: PeerId,
        source: &Replica,
        local: &mut Replica,
    ) -> Result<usize, Failure> {
        server.refresh(peer);
        let mut count = 0;
        while let Some((request_id, pull)) = server.active.get(&peer) {
            let response = source.answer(&pull.request())?;
            let request_id = *request_id;
            server.exchange(
                local,
                rr::Event::Message {
                    peer,
                    connection_id: libp2p::swarm::ConnectionId::new_unchecked(1),
                    message: rr::Message::Response {
                        request_id,
                        response,
                    },
                },
                &[],
            );
            count += 1;
            assert!(count < 50);
        }
        Ok(count)
    }

    /// Check that five short probes cannot hide an older arrival indefinitely.
    /// Return any fixture error after checking new heads and late backfill.
    #[tokio::test]
    async fn bounded_idle_comparisons() -> Result<(), Failure> {
        use lotsofus_core::Device;
        let left = tempfile::tempdir()?;
        let right = tempfile::tempdir()?;
        let mut source = Replica::new(DiskArchive::open(left.path())?);
        let mut local = Replica::new(DiskArchive::open(right.path())?);
        let (mut owner, _) = Device::register("A")?;
        let (mut second, _) = Device::register("B")?;
        for n in 2..=18 {
            source.accept(&owner.send(&second.contact(), n, b"test")?, 100)?;
        }
        let peer = PeerId::random();
        let mut server = Server {
            swarm: build(false)?,
            console: false,
            nearby: HashMap::new(),
            rotation: HashMap::new(),
            heads: HashMap::new(),
            active: HashMap::new(),
            paths: HashMap::new(),
            metrics: activity::Activity::default(),
        };
        let empty = tempfile::tempdir()?;
        let quiet = Replica::new(DiskArchive::open(empty.path())?);
        assert_eq!(compare(&mut server, peer, &quiet, &mut local)?, 1);
        assert!(server.probe_due(peer));
        assert_eq!(compare(&mut server, peer, &quiet, &mut local)?, 1);
        let mut probes = 0;
        for _ in 0..6 {
            if server.probe_due(peer) {
                probes += compare(&mut server, peer, &quiet, &mut local)?;
            }
        }
        assert_eq!(probes, 3);
        assert!(!server.probe_due(peer));
        assert!(server.probe_due(peer));

        assert_eq!(compare(&mut server, peer, &source, &mut local)?, 19);
        source.accept(&second.send(&owner.contact(), 1, b"old")?, 100)?;
        for _ in 0..5 {
            assert_eq!(compare(&mut server, peer, &source, &mut local)?, 1);
            assert_eq!(local.count(), 17);
        }
        assert_eq!(compare(&mut server, peer, &source, &mut local)?, 3);
        assert_eq!(local.count(), 18);
        source.accept(&owner.send(&second.contact(), 19, b"new")?, 100)?;
        assert_eq!(compare(&mut server, peer, &source, &mut local)?, 3);
        assert_eq!(local.count(), 19);
        assert_eq!(compare(&mut server, peer, &source, &mut local)?, 1);
        server.history_changed(Cleanup::default(), &local);
        assert_eq!(compare(&mut server, peer, &source, &mut local)?, 2);
        Ok(())
    }

    /// A rejected connection must never reserve a sync handler. Return setup errors
    /// or success after verifying that the peer has no usable request channel.
    #[tokio::test]
    async fn refused_connection_leaves_no_sync_handler() -> Result<(), Failure> {
        let mut swarm = build(false)?;
        let behaviour = swarm.behaviour_mut();
        behaviour.limits = connection_limits::Behaviour::new(
            connection_limits::ConnectionLimits::default().with_max_established_per_peer(Some(0)),
        );
        let peer = PeerId::random();
        let address: Multiaddr = "/ip4/127.0.0.1/tcp/4100".parse()?;
        assert!(
            behaviour
                .handle_established_inbound_connection(
                    libp2p::swarm::ConnectionId::new_unchecked(1),
                    peer,
                    &address,
                    &address,
                )
                .is_err()
        );
        assert!(!behaviour.sync.is_connected(&peer));
        Ok(())
    }

    /// Verify that sync success applies only to the same authenticated pinned
    /// connection. Return setup errors or success after checking timeout rotation.
    #[test]
    fn prefer_exact_approved_connection() -> Result<(), Failure> {
        use libp2p::swarm::ConnectionId;
        let peer = PeerId::random();
        let other = PeerId::random();
        let addr: Multiaddr = "/ip4/127.0.0.1/tcp/1".parse()?;
        let backup: Multiaddr = "/ip4/127.0.0.1/tcp/2".parse()?;
        let pins = [
            addr.clone().with(Protocol::P2p(other)),
            addr.clone().with(Protocol::P2p(peer)),
            backup.with(Protocol::P2p(peer)),
        ];
        let id = ConnectionId::new_unchecked(1);
        let mut order = RouteOrder::default();
        order.established(peer, id, &pins[2], &pins);
        order.outcome(ConnectionId::new_unchecked(2), true);
        assert_eq!(order.next, 0);
        order.outcome(id, true);
        assert_eq!(order.next, 1);
        order.outcome(id, false);
        assert_eq!(order.next, 2);
        order.established(peer, id, &addr, &pins);
        order.outcome(id, true);
        assert_eq!(order.next, 2);
        Ok(())
    }

    /// Verify that a candidate search has a bounded budget even with immediate failures.
    /// Rapid failures must not keep the worker busy or affect another identity.
    #[test]
    fn bounded_route_search() {
        let start = std::time::Instant::now();
        let mut order = RouteOrder::default();
        assert!(!order.allow_search(1, start));
        assert!(order.allow_search(2, start));
        assert!(!order.allow_search(2, start + Duration::from_secs(9)));
        assert!(order.allow_search(2, start + Duration::from_secs(10)));
        let mut other = RouteOrder::default();
        assert!(other.allow_search(32, start));
        assert!(other.allow_search(32, start));
        assert!(!other.allow_search(32, start));
    }

    /// Check that only a current timeout for a pinned peer can retire its path.
    /// Return setup errors or success after checking stale failures and one-shot dials.
    #[tokio::test]
    async fn timeout_requires_current_pin() -> Result<(), Failure> {
        let mut server = Server {
            swarm: build(false)?,
            console: false,
            nearby: HashMap::new(),
            rotation: HashMap::new(),
            heads: HashMap::new(),
            active: HashMap::new(),
            paths: HashMap::new(),
            metrics: activity::Activity::default(),
        };
        let peer = PeerId::random();
        let addr: Multiaddr = "/ip4/127.0.0.1/tcp/1".parse()?;
        let pin = [addr.clone().with(Protocol::P2p(peer))];
        let other = [addr.with(Protocol::P2p(PeerId::random()))];
        let timeout = rr::OutboundFailure::Timeout;
        for pins in [&[][..], &other[..]] {
            server.refresh(peer);
            let id = server.active[&peer].0;
            assert!(!server.failed_request(peer, id, &timeout, pins));
            assert!(server.active.is_empty());
        }
        server.refresh(peer);
        let old = server.active[&peer].0;
        assert!(!server.failed_request(peer, old, &rr::OutboundFailure::ConnectionClosed, &pin));
        server.refresh(peer);
        let current = server.active[&peer].0;
        assert_ne!(old, current);
        assert!(!server.failed_request(peer, old, &timeout, &pin));
        assert!(server.failed_request(peer, current, &timeout, &pin));
        assert!(server.active.is_empty());
        Ok(())
    }

    /// Only explicit opt-in enables mDNS, and discovered peers use their expected identity.
    /// Return success after the assertions or propagate the fixture or operation error.
    #[tokio::test]
    async fn discovery_is_opt_in() -> Result<(), Failure> {
        assert!(!options(&[])?.discover);
        assert!(options(&["--mdns".into()])?.discover);
        let dir = tempfile::tempdir()?;
        let mut replica = Replica::new(DiskArchive::open(dir.path())?);
        let mut server = Server {
            swarm: build(false)?,
            console: true,
            nearby: HashMap::new(),
            rotation: HashMap::new(),
            heads: HashMap::new(),
            active: HashMap::new(),
            paths: HashMap::new(),
            metrics: activity::Activity::default(),
        };
        let remote = PeerId::random();
        let endpoints = vec![(remote, "/ip4/127.0.0.1/tcp/1".parse()?)];
        server.event(
            &mut replica,
            SwarmEvent::Behaviour(BehaviourEvent::Discovery(mdns::Event::Discovered(
                endpoints,
            ))),
            &[],
        )?;
        let elected = server.swarm.local_peer_id() < &remote;
        assert_eq!(server.nearby.len(), usize::from(elected));
        server.tick(&[], true);
        server.event(
            &mut replica,
            SwarmEvent::Behaviour(BehaviourEvent::Discovery(mdns::Event::Expired(vec![(
                remote,
                "/ip4/127.0.0.1/tcp/1".parse()?,
            )]))),
            &[],
        )?;
        assert!(server.nearby.is_empty());
        assert!(server.command(&mut replica, "import").is_err());
        assert!(server.command(&mut replica, "dial invalid").is_err());
        Ok(())
    }
}
