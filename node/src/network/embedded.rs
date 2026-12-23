//! A private swarm with bounded commands and no console input or output.
use super::{
    Duration, Failure, HashMap, Multiaddr, Protocol, Replica, Server, StreamExt, SwarmEvent, TOPIC,
    build, gossip, mpsc, now,
};
use std::sync::{Arc, Mutex, mpsc as reply};
use std::thread::{self, JoinHandle};

/// Path-free result of a network control operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NetworkError {
    /// An archive must be attached first.
    Closed,
    /// Stop the active listener before changing its binding.
    Running,
    /// Start a listener before connecting.
    Stopped,
    /// Unsupported endpoint or missing transport identity.
    Address,
    /// Bind failure, busy worker or unavailable transport.
    Unavailable,
}

/// Local endpoints and authenticated connection count at one instant.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct NetworkStatus {
    /// True while the listener is active.
    pub running: bool,
    /// Local addresses with the ephemeral transport ID.
    pub addresses: Vec<String>,
    /// Connected remote peer count.
    pub peers: u32,
}

/// Session-only routing controls. Each optional protocol requires explicit consent.
#[derive(Clone, Default)]
struct LaunchPlan {
    directory_local: Option<bool>,
    endpoints: Vec<Multiaddr>,
    probe: bool,
}

/// Only complete signed messages and control requests enter the background task.
enum Command {
    Refresh,
    Status(reply::Sender<NetworkStatus>),
    Activity(reply::Sender<super::activity::Activity>),
    Dial(Multiaddr, reply::Sender<bool>),
    Routes(Vec<Multiaddr>, reply::Sender<bool>),
    Publish(Vec<u8>),
}

/// Return a supported IPv4 socket parsed from `input`. Require a pinned ID and a
/// nonzero port for `remote` endpoints. Reject relays, extra protocols and DNS.
fn address(input: &str, remote: bool) -> Result<Multiaddr, NetworkError> {
    let invalid = NetworkError::Address;
    if input.len() > 256 {
        return Err(invalid);
    }
    let addr: Multiaddr = input.parse().map_err(|_| invalid)?;
    let mut parts = addr.iter();
    let Some(Protocol::Ip4(ip)) = parts.next() else {
        return Err(invalid);
    };
    let port = match parts.next() {
        Some(Protocol::Tcp(p)) => p,
        Some(Protocol::Udp(p)) if matches!(parts.next(), Some(Protocol::QuicV1)) => p,
        _ => return Err(invalid),
    };
    if ip.is_multicast()
        || ip.is_broadcast()
        || (remote
            && (ip.is_unspecified()
                || port == 0
                || !matches!(parts.next(), Some(Protocol::P2p(_)))))
        || parts.next().is_some()
    {
        return Err(invalid);
    }
    Ok(addr)
}

/// Validate a direct TCP relay endpoint in `input` for reservation.
/// Return the pinned transport address or a fixed address error.
fn relay_address(input: &str) -> Result<Multiaddr, NetworkError> {
    let addr = address(input, true)?;
    if !matches!(addr.iter().nth(1), Some(Protocol::Tcp(_))) {
        return Err(NetworkError::Address);
    }
    Ok(addr)
}

/// Parse `input` as a direct target or one circuit through the selected
/// `relays`. Return only a complete route that pins both transport IDs.
fn target(input: &str, relays: &[Multiaddr]) -> Result<Multiaddr, NetworkError> {
    if let Some((prefix, suffix)) = input.split_once("/p2p-circuit/") {
        if input.len() > 256 || !relays.contains(&relay_address(prefix)?) {
            return Err(NetworkError::Address);
        }
        let endpoint: Multiaddr = format!("/{suffix}")
            .parse()
            .map_err(|_| NetworkError::Address)?;
        if !matches!(endpoint.iter().next(), Some(Protocol::P2p(_))) || endpoint.iter().count() != 1
        {
            return Err(NetworkError::Address);
        }
        return input.parse().map_err(|_| NetworkError::Address);
    }
    address(input, true)
}

/// Snapshot of the worker owned by a single open archive. Dropping it joins the worker.
pub struct Network {
    relays: Vec<Multiaddr>,
    sender: Option<mpsc::Sender<Command>>,
    thread: Option<JoinHandle<()>>,
}

/// Shut down before releasing the disk lock, including on logout and API process EOF.
impl Drop for Network {
    /// Close the command queue and wait for any active archive operation to finish.
    fn drop(&mut self) {
        self.sender.take();
        if let Some(worker) = self.thread.take() {
            let _ = worker.join();
        }
    }
}

/// Keep device keys and plaintext outside the transport runtime.
impl Network {
    /// Bind `listen` or ephemeral loopback and share `replica` with the local session.
    /// Return a running handle after the first bound address, or a startup failure.
    pub fn start(replica: Arc<Mutex<Replica>>, listen: Option<&str>) -> Result<Self, NetworkError> {
        Self::bootstrap(replica, listen, false, &[])
    }

    /// Start a worker sharing `replica` on `listen`. Enable local announcements
    /// only for `discover`. Validate all `peers` before binding. Return a live
    /// handle or a fixed failure without leaving a partially configured listener.
    pub fn bootstrap(
        replica: Arc<Mutex<Replica>>,
        listen: Option<&str>,
        discover: bool,
        peers: &[String],
    ) -> Result<Self, NetworkError> {
        Self::launch(replica, listen, discover, peers, LaunchPlan::default())
    }

    /// Validate up to 32 direct canonical `peers` with distinct addresses.
    /// Return success without dialing or a fixed address error.
    pub fn validate_peers(peers: &[String]) -> Result<(), NetworkError> {
        if peers.len() > 32 {
            return Err(NetworkError::Address);
        }
        let mut routes = std::collections::BTreeSet::new();
        for input in peers {
            let addr = address(input, true)?;
            if addr.to_string() != *input || !routes.insert(input) {
                return Err(NetworkError::Address);
            }
        }
        Ok(())
    }

    /// Reserve a circuit at pinned `endpoint` for the shared `replica` on
    /// optional `listen`. Return a worker handle or a startup failure.
    pub fn relay(
        replica: Arc<Mutex<Replica>>,
        listen: Option<&str>,
        endpoint: &str,
    ) -> Result<Self, NetworkError> {
        Self::launch(
            replica,
            listen,
            false,
            &[],
            LaunchPlan {
                endpoints: vec![relay_address(endpoint)?],
                probe: false,
                directory_local: None,
            },
        )
    }

    /// Start a temporary peer directory on `listen` for `replica` with approved `peers`.
    /// Return the worker or reject addresses outside the selected scope before dialing.
    pub fn discover(
        replica: Arc<Mutex<Replica>>,
        listen: Option<&str>,
        peers: &[String],
    ) -> Result<Self, NetworkError> {
        Self::validate_peers(peers)?;
        let bind = address(listen.unwrap_or("/ip4/127.0.0.1/tcp/0"), false)?;
        let local = matches!(bind.iter().next(),Some(Protocol::Ip4(ip)) if ip.is_loopback());
        if !matches!(bind.iter().nth(1), Some(Protocol::Tcp(_))) {
            return Err(NetworkError::Address);
        }
        for peer in peers {
            if !super::directory::permitted(&address(peer, true)?, local) {
                return Err(NetworkError::Address);
            }
        }
        Self::launch(
            replica,
            listen,
            false,
            peers,
            LaunchPlan {
                directory_local: Some(local),
                ..Default::default()
            },
        )
    }

    /// Bind `listen` for `replica` with AutoNAT and relay fallback through `peers`.
    /// Return the worker or reject a malformed, duplicate or oversized relay list.
    pub fn traverse(
        replica: Arc<Mutex<Replica>>,
        listen: Option<&str>,
        peers: &[String],
    ) -> Result<Self, NetworkError> {
        if !(1..=3).contains(&peers.len()) {
            return Err(NetworkError::Address);
        }
        Self::validate_peers(peers)?;
        Self::launch(
            replica,
            listen,
            false,
            &[],
            LaunchPlan {
                endpoints: peers
                    .iter()
                    .map(|p| relay_address(p))
                    .collect::<Result<_, _>>()?,
                probe: true,
                directory_local: None,
            },
        )
    }

    /// Start a worker for `replica` at `listen` using optional `discover`,
    /// retry `peers` and an explicitly requested `relay`. Return the handle
    /// after binding locally or fail before leaving a worker attached.
    fn launch(
        replica: Arc<Mutex<Replica>>,
        listen: Option<&str>,
        discover: bool,
        peers: &[String],
        relay: LaunchPlan,
    ) -> Result<Self, NetworkError> {
        let addr = address(listen.unwrap_or("/ip4/127.0.0.1/tcp/0"), false)?;
        if peers.len() > 32
            || (discover
                && !matches!(addr.iter().next(),Some(Protocol::Ip4(ip)) if ip.is_unspecified()))
        {
            return Err(NetworkError::Address);
        }
        let seeds = peers
            .iter()
            .map(|s| address(s, true))
            .collect::<Result<Vec<_>, _>>()?;
        let (sender, commands) = mpsc::channel(32);
        let (tx, rx) = reply::channel();
        let via = relay.clone();
        let worker = thread::Builder::new()
            .name("lots-peer".into())
            .spawn(move || {
                if let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    let _ =
                        runtime.block_on(run(replica, addr, commands, tx, discover, seeds, via));
                }
            })
            .map_err(|_| NetworkError::Unavailable)?;
        let handle = Self {
            relays: relay.endpoints,
            sender: Some(sender),
            thread: Some(worker),
        };
        rx.recv_timeout(Duration::from_secs(5))
            .map_err(|_| NetworkError::Unavailable)?;
        Ok(handle)
    }

    /// Queue `command` without blocking a native runtime. Return a fixed error on overload.
    fn send(&self, command: Command) -> Result<(), NetworkError> {
        self.sender
            .as_ref()
            .ok_or(NetworkError::Stopped)?
            .try_send(command)
            .map_err(|_| NetworkError::Unavailable)
    }

    /// Queue a network change hint. Return success on acceptance or a fixed queue error.
    pub fn refresh(&self) -> Result<(), NetworkError> {
        self.send(Command::Refresh)
    }

    /// Return a fresh snapshot or a bounded failure if the listener has stopped responding.
    pub fn status(&self) -> Result<NetworkStatus, NetworkError> {
        let (tx, rx) = reply::channel();
        self.send(Command::Status(tx))?;
        rx.recv_timeout(Duration::from_secs(5))
            .map_err(|_| NetworkError::Unavailable)
    }

    /// Return counters and public peer states or a bounded worker failure.
    pub fn activity(&self) -> Result<super::activity::Activity, NetworkError> {
        let (tx, rx) = reply::channel();
        self.send(Command::Activity(tx))?;
        rx.recv_timeout(Duration::from_secs(5))
            .map_err(|_| NetworkError::Unavailable)
    }

    /// Schedule a connection to `endpoint`. With `retry`, keep this pin until stop.
    /// Return scheduling success or a fixed address or worker error.
    pub fn dial(&self, endpoint: &str, retry: bool) -> Result<(), NetworkError> {
        let (tx, rx) = reply::channel();
        let addr = target(endpoint, &self.relays)?;
        self.send(if retry {
            Command::Routes(vec![addr], tx)
        } else {
            Command::Dial(addr, tx)
        })?;
        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(true) => Ok(()),
            _ => Err(NetworkError::Unavailable),
        }
    }

    /// Validate one to three distinct canonical `peers` for one destination.
    /// Return acceptance or reject the entire list before replacing any retry target.
    pub fn connect_routes(&self, peers: &[String]) -> Result<(), NetworkError> {
        if !(1..=3).contains(&peers.len()) {
            return Err(NetworkError::Address);
        }
        let mut routes: Vec<Multiaddr> = Vec::new();
        for input in peers {
            let addr = target(input, &self.relays)?;
            if addr.to_string() != *input
                || routes.contains(&addr)
                || routes
                    .first()
                    .is_some_and(|first| first.iter().last() != addr.iter().last())
            {
                return Err(NetworkError::Address);
            }
            routes.push(addr);
        }
        let (tx, rx) = reply::channel();
        self.send(Command::Routes(routes, tx))?;
        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(true) => Ok(()),
            _ => Err(NetworkError::Unavailable),
        }
    }

    /// Announce committed `block` on a best-effort basis. Inventory repairs missed gossip.
    pub fn publish(&self, block: Vec<u8>) {
        let _ = self.send(Command::Publish(block));
    }
}

/// Remember validated `routes` for one transport ID in `pins` for this `server`.
/// Return false for self or a full list. A failed initial dial remains retryable.
fn pin(server: &mut Server, pins: &mut Vec<Multiaddr>, routes: Vec<Multiaddr>) -> bool {
    let Some(Protocol::P2p(id)) = routes.first().and_then(|a| a.iter().last()) else {
        return false;
    };
    if &id == server.swarm.local_peer_id() {
        return false;
    }
    let other = |p: &Multiaddr| p.iter().last() != Some(Protocol::P2p(id));
    if pins.iter().filter(|p| other(p)).count() + routes.len() > 32 {
        return false;
    }
    pins.retain(other);
    pins.extend_from_slice(&routes);
    server.rotation.remove(&id);
    server.dial_routes(&routes, false);
    true
}

/// Track one outstanding reservation without dropping established data connections.
#[derive(Default)]
struct Reservation {
    listener: Option<libp2p::core::transport::ListenerId>,
    next: usize,
    waiting: Option<tokio::time::Instant>,
    probe: Option<libp2p::PeerId>,
}

impl Reservation {
    /// Start one reservation on `server` using the next approved entry from `pool`.
    /// Leave failed attempts idle until the next timer tick.
    fn request(&mut self, server: &mut Server, pool: &[Multiaddr]) {
        let Some(via) = pool.get(self.next) else {
            return;
        };
        self.next = (self.next + 1) % pool.len();
        if let Some(probe) = server.swarm.behaviour_mut().probe.as_mut()
            && let Some(Protocol::P2p(id)) = via.iter().last()
        {
            if let Some(previous) = self.probe.replace(id) {
                probe.remove_server(&previous);
            }
            probe.add_server(id, Some(via.clone()));
        }
        self.listener = server
            .swarm
            .listen_on(via.clone().with(Protocol::P2pCircuit))
            .ok();
        self.waiting = Some(tokio::time::Instant::now());
    }

    /// Retire a stalled listener on `server` and rotate through the approved `pool`.
    /// Keep a successful reservation until the transport closes it.
    fn maintain(&mut self, server: &mut Server, pool: &[Multiaddr]) {
        if self
            .waiting
            .is_some_and(|start| start.elapsed() >= Duration::from_secs(10))
            && let Some(id) = self.listener.take()
        {
            server.swarm.remove_listener(id);
        }
        if self.listener.is_none() {
            self.request(server, pool);
        }
    }
}

/// Drive `commands` and authenticated traffic for shared `replica`. Bind `addr` and
/// use `discover` for local discovery, retry `seeds` and signal `ready` after the first listener event. Return on shutdown or a fatal fault.
/// Use `plan` to reserve a circuit and optionally probe the selected endpoint.
async fn run(
    replica: Arc<Mutex<Replica>>,
    addr: Multiaddr,
    mut commands: mpsc::Receiver<Command>,
    ready: reply::Sender<()>,
    discover: bool,
    seeds: Vec<Multiaddr>,
    plan: LaunchPlan,
) -> Result<(), Failure> {
    let relays = plan.endpoints;
    let mut server = Server {
        swarm: if !relays.is_empty() || plan.directory_local.is_some() {
            super::build_with(
                false,
                libp2p::identity::Keypair::generate_ed25519(),
                !relays.is_empty(),
                plan.probe,
                plan.directory_local,
            )?
        } else {
            build(discover)?
        },
        console: false,
        nearby: HashMap::new(),
        rotation: HashMap::new(),
        heads: HashMap::new(),
        active: HashMap::new(),
        paths: HashMap::new(),
        metrics: super::activity::Activity::default(),
    };
    let local = server.swarm.listen_on(addr)?;
    let mut reservation = Reservation::default();
    reservation.request(&mut server, &relays);
    let mut window = None;
    let mut pins = seeds;
    let mut next_hint = tokio::time::Instant::now();
    if pins
        .iter()
        .any(|a| a.iter().last() == Some(Protocol::P2p(*server.swarm.local_peer_id())))
    {
        return Err("invalid bootstrap".into());
    }
    server.dial_routes(&pins, false);
    let mut ready = Some(ready);
    let mut timer = tokio::time::interval(Duration::from_secs(10));
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            command=commands.recv()=>match command {
                None=>return Ok(()),
                Some(Command::Refresh)=>{
                    let now = tokio::time::Instant::now();
                    if now >= next_hint {
                        next_hint = now + Duration::from_secs(2);
                        server.tick(&pins,false);
                    }
                }

                Some(Command::Activity(tx))=>{let _=tx.send(server.activity(&pins));}
                Some(Command::Status(tx))=>{
                    let swarm=&server.swarm;
                    let verified=swarm.behaviour().probe.as_ref().and_then(libp2p::autonat::Behaviour::public_address);
                    let addresses=swarm.listeners().chain(verified.filter(|a|!swarm.listeners().any(|b|b==*a))).filter_map(|addr|{
                        let full=addr.clone().with_p2p(*swarm.local_peer_id()).ok()?.to_string();
                        target(&full,&relays).ok().map(|_|full)
                    }).collect();
                    let _=tx.send(NetworkStatus{running:true,addresses,peers:swarm.connected_peers().count() as u32});
                }
                Some(Command::Dial(addr, tx)) => {
                    let _ = tx.send(server.swarm.dial(addr).is_ok());
                }
                Some(Command::Routes(routes, tx)) => {
                    let _ = tx.send(pin(&mut server, &mut pins, routes));
                }
                Some(Command::Publish(block))=>{
                    let bytes=block.len() as u64;
                    if server.swarm.behaviour_mut().live.publish(gossip::IdentTopic::new(TOPIC),block).is_ok(){
                        server.metrics.statistics.sent_bytes+=bytes;
                        server.metrics.statistics.sent_blocks+=1;
                    }
                }
            },
            event=server.swarm.select_next_some()=>{
                if let SwarmEvent::NewListenAddr{address,..}=&event
                    && server.swarm.behaviour().directory.as_ref().is_some_and(|d|d.allows(address)){
                    server.swarm.add_external_address(address.clone());
                }
                if let SwarmEvent::ExpiredListenAddr{address,..}=&event && plan.directory_local.is_some(){
                    server.swarm.remove_external_address(address);
                }
                if matches!(event,SwarmEvent::NewListenAddr{listener_id,..} if listener_id==local) && let Some(tx)=ready.take(){let _=tx.send(());}
                if let SwarmEvent::NewListenAddr{listener_id,..}=&event
                    && Some(*listener_id)==reservation.listener {
                    reservation.waiting=None;
                }
                if let SwarmEvent::ListenerClosed{listener_id,..}=&event
                    && *listener_id!=local {
                    if Some(*listener_id)==reservation.listener {
                        reservation.listener=None;
                    }
                    continue;
                }
                let mut disk=replica.lock().map_err(|_|"archive unavailable")?;
                let time = now();
                disk.refresh_window(time);
                let current = disk.history().cutoff(time);
                if window.replace(current).is_some_and(|previous| previous != current) {
                    // Ignore replies for the old window. Restart all connected cursors.
                    server.active.clear();
                    server.heads.clear();
                    server.tick(&[],false);
                }
                server.event(&mut disk,event,&pins)?;
            }
            _ = timer.tick() => {
                reservation.maintain(&mut server,&relays);
                server.tick(&pins,true);
            },
        }
    }
}

/// Exercise duplicate requests before the swarm has polled its first dial.
/// Return success once both pins and the retry tick share one pending connection.
#[tokio::test]
async fn concurrent_pins() -> Result<(), Failure> {
    let mut server = Server {
        swarm: build(false)?,
        console: false,
        nearby: HashMap::new(),
        rotation: HashMap::new(),
        heads: HashMap::new(),
        active: HashMap::new(),
        paths: HashMap::new(),
        metrics: super::activity::Activity::default(),
    };
    let mut pins = Vec::new();
    let addr: Multiaddr = "/ip4/127.0.0.1/udp/12345/quic-v1".parse()?;
    let peer = addr.with(Protocol::P2p(libp2p::PeerId::random()));
    assert!(pin(&mut server, &mut pins, vec![peer.clone()]));
    assert!(pin(&mut server, &mut pins, vec![peer]));
    server.tick(&pins, false);
    assert_eq!(pins.len(), 1);
    let info = server.swarm.network_info();
    assert_eq!(info.connection_counters().num_pending_outgoing(), 1);
    Ok(())
}
