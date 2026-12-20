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

/// Only complete signed messages and control requests enter the background task.
enum Command {
    Status(reply::Sender<NetworkStatus>),
    Dial(Multiaddr, reply::Sender<bool>),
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

/// Snapshot of the worker owned by a single open archive. Dropping it joins the worker.
pub struct Network {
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
        let addr = address(listen.unwrap_or("/ip4/127.0.0.1/tcp/0"), false)?;
        let (sender, commands) = mpsc::channel(32);
        let (tx, rx) = reply::channel();
        let worker = thread::Builder::new()
            .name("lots-peer".into())
            .spawn(move || {
                if let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    let _ = runtime.block_on(run(replica, addr, commands, tx));
                }
            })
            .map_err(|_| NetworkError::Unavailable)?;
        let handle = Self {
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

    /// Return a fresh snapshot or a bounded failure if the listener has stopped responding.
    pub fn status(&self) -> Result<NetworkStatus, NetworkError> {
        let (tx, rx) = reply::channel();
        self.send(Command::Status(tx))?;
        rx.recv_timeout(Duration::from_secs(5))
            .map_err(|_| NetworkError::Unavailable)
    }

    /// Schedule one connection to `endpoint`. Success only acknowledges scheduling.
    pub fn dial(&self, endpoint: &str) -> Result<(), NetworkError> {
        let (tx, rx) = reply::channel();
        self.send(Command::Dial(address(endpoint, true)?, tx))?;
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

/// Drive `commands` and authenticated traffic for shared `replica`. Bind `addr` and
/// signal `ready` after the first listener event. Return on shutdown or a fatal fault.
async fn run(
    replica: Arc<Mutex<Replica>>,
    addr: Multiaddr,
    mut commands: mpsc::Receiver<Command>,
    ready: reply::Sender<()>,
) -> Result<(), Failure> {
    let mut server = Server {
        swarm: build(false)?,
        console: false,
        active: HashMap::new(),
    };
    server.swarm.listen_on(addr)?;
    let mut ready = Some(ready);
    let mut timer = tokio::time::interval(Duration::from_secs(10));
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            command=commands.recv()=>match command {
                None=>return Ok(()),
                Some(Command::Status(tx))=>{
                    let swarm=&server.swarm;
                    let addresses=swarm.listeners().map(|addr|format!("{addr}/p2p/{}",swarm.local_peer_id())).collect();
                    let _=tx.send(NetworkStatus{running:true,addresses,peers:swarm.connected_peers().count() as u32});
                }
                Some(Command::Dial(addr,tx))=>{let _=tx.send(server.swarm.dial(addr).is_ok());}
                Some(Command::Publish(block))=>{let _=server.swarm.behaviour_mut().live.publish(gossip::IdentTopic::new(TOPIC),block);}
            },
            event=server.swarm.select_next_some()=>{
                if matches!(event,SwarmEvent::NewListenAddr{..}) && let Some(tx)=ready.take(){let _=tx.send(());}
                let mut disk=replica.lock().map_err(|_|"archive unavailable")?;
                disk.refresh_window(now());
                server.event(&mut disk,event)?;
            }
            _=timer.tick()=>server.tick(&[]),
        }
    }
}
