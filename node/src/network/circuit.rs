//! Dedicated, explicitly enabled Circuit Relay v2 service without archive exchange.
use super::{
    Failure, Multiaddr, Path, Protocol, StreamExt, SwarmBuilder, SwarmEvent, commands, noise,
    profile, tcp, yamux,
};
use libp2p::{autonat, identify, relay, swarm::NetworkBehaviour};

/// Only transport identification and bounded reservations are available here.
#[derive(NetworkBehaviour)]
struct Routing {
    relay: relay::Behaviour,
    identify: identify::Behaviour,
    probe: autonat::Behaviour,
}

/// Return a bounded AutoNAT service for a relay or a client with transport key `key`.
/// Only `server` accepts dial-back requests. Clients register approved probes explicitly.
pub(super) fn reachability(key: &libp2p::identity::Keypair, server: bool) -> autonat::Behaviour {
    autonat::Behaviour::new(
        key.public().to_peer_id(),
        autonat::Config {
            use_connected: false,
            only_global_ips: true,
            throttle_clients_global_max: if server { 12 } else { 0 },
            throttle_clients_peer_max: 1,
            max_peer_addresses: 4,
            ..Default::default()
        },
    )
}

/// Return a minimal Identify exchange for `key`. Remote observations supply
/// DCUtR candidates without advertising every private local interface.
pub(super) fn identification(key: &libp2p::identity::Keypair) -> identify::Behaviour {
    identify::Behaviour::new(
        identify::Config::new("/lotsofus/transport/1".into(), key.public())
            .with_hide_listen_addrs(true)
            .with_cache_size(0),
    )
}

/// Serve an operator-selected TCP `listen` address, using `root` for the
/// transport key only. Exit on local quit, Ctrl+C or fatal listener failure.
/// Return errors without logging addresses of connecting peers.
#[tokio::main(worker_threads = 2)]
pub async fn serve(root: &Path, listen: &str) -> Result<(), Failure> {
    let addr: Multiaddr = listen.parse()?;
    let mut parts = addr.iter();
    if !matches!(parts.next(),Some(Protocol::Ip4(ip)) if !ip.is_multicast() && !ip.is_broadcast())
        || !matches!(parts.next(), Some(Protocol::Tcp(_)))
        || parts.next().is_some()
    {
        return Err("invalid relay bind".into());
    }
    std::fs::create_dir_all(root)?;
    let guard = std::fs::File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join(".lot-archive.lock"))?;
    guard.try_lock()?;
    let mut swarm = SwarmBuilder::with_existing_identity(profile::identity(root)?)
        .with_tokio()
        .with_tcp(
            tcp::Config::default().nodelay(true),
            noise::Config::new,
            yamux::Config::default,
        )?
        .with_behaviour(|key| Routing {
            relay: relay::Behaviour::new(
                key.public().to_peer_id(),
                relay::Config {
                    max_reservations: 32,
                    max_circuits: 32,
                    ..Default::default()
                },
            ),
            identify: identification(key),
            probe: reachability(key, true),
        })?
        .with_swarm_config(|cfg| {
            cfg.with_idle_connection_timeout(std::time::Duration::from_secs(60))
        })
        .build();
    swarm.listen_on(addr)?;
    let mut input = commands();
    let signal = tokio::signal::ctrl_c();
    tokio::pin!(signal);
    loop {
        tokio::select! {
            event=swarm.select_next_some()=>match event{
                SwarmEvent::NewListenAddr{address,..}=>{
                    println!("listening {address}/p2p/{}",swarm.local_peer_id());
                    swarm.add_external_address(address);
                }
                SwarmEvent::Behaviour(RoutingEvent::Probe(event))=>{let _=event;},
                SwarmEvent::ListenerClosed{..}=>return Err("relay stopped".into()),
                SwarmEvent::Behaviour(RoutingEvent::Relay(relay::Event::CircuitReqAccepted{..}))=>println!("circuit"),
                SwarmEvent::Behaviour(RoutingEvent::Identify(event))=>drop(event),
                _=>{}
            },
            Some(line)=input.recv()=>if line=="quit"{break;},
            _=&mut signal=>break,
        }
    }
    println!("stopped");
    Ok(())
}
