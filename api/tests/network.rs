//! Exercise real sockets through the public API without exposing any credentials.
use lotsofus_api::v1::{NetworkError as E, Session, hex};

/// Check consent, strict endpoint parsing, catch-up, publication and lock release.
/// Return a fixed classification on unexpected failure.
#[test]
fn two_peers() -> Result<(), E> {
    let dir = tempfile::tempdir().map_err(|_| E::Unavailable)?;
    let mut a = Session::register("A").map_err(|_| E::Unavailable)?;
    let mut b = Session::register("B").map_err(|_| E::Unavailable)?;
    assert_eq!(a.start_network(None), Err(E::Closed));
    assert_eq!(a.stop_network(), Err(E::Closed));
    assert_eq!(a.refresh_network(), Err(E::Closed));
    for (peer, name) in [(&mut a, "a"), (&mut b, "b")] {
        peer.confirm().map_err(|_| E::Unavailable)?;
        peer.open_archive(&dir.path().join(name))
            .map_err(|_| E::Unavailable)?;
        assert!(!peer.network_status()?.running);
        assert_eq!(peer.refresh_network(), Err(E::Stopped));
        assert_eq!(peer.dial("unknown"), Err(E::Stopped));
    }
    for bad in [
        "/ip4/224.0.0.1/tcp/0",
        "/ip6/::1/tcp/0",
        "/ip4/127.0.0.1/udp/0",
        "/ip4/127.0.0.1/tcp/0/ws",
        &"x".repeat(257),
    ] {
        assert_eq!(a.start_network(Some(bad)), Err(E::Address));
    }
    assert_eq!(a.bootstrap(None, true, &[]), Err(E::Address));
    assert_eq!(a.bootstrap(None, false, &["bad".into()]), Err(E::Address));
    assert_eq!(
        a.bootstrap(None, false, &vec![String::new(); 33]),
        Err(E::Address)
    );
    let status = a.start_network(Some("/ip4/127.0.0.1/udp/0/quic-v1"))?;
    let addr = status.addresses.first().ok_or(E::Unavailable)?;
    assert!(a.start_network(None).is_err());
    let owner = hex(a.account_id());
    let card = b.contact_card();
    a.send_message(&card, "offline", None)
        .map_err(|_| E::Unavailable)?;
    b.bootstrap(None, false, std::slice::from_ref(addr))?;
    assert_eq!(b.dial("/ip4/127.0.0.1/tcp/1"), Err(E::Address));
    assert_eq!(a.connect(addr), Err(E::Unavailable));
    assert_eq!(b.connect_routes(&[]), Err(E::Address));
    assert_eq!(
        b.connect_routes(&[addr.clone(), addr.clone()]),
        Err(E::Address)
    );
    let tcp = format!(
        "/ip4/127.0.0.1/tcp/1/p2p/{}",
        addr.rsplit('/').next().ok_or(E::Address)?
    );
    b.connect_routes(&[tcp, addr.clone()])?;

    b.connect(addr)?;
    b.connect(addr)?;
    for expected in [1, 2] {
        b.refresh_network()?;
        b.refresh_network()?;
        if expected == 2 {
            a.send_message(&card, "online", None)
                .map_err(|_| E::Unavailable)?;
        }
        let mut count = 0;
        for _ in 0..400 {
            count = b
                .list_messages(&owner, None, 10)
                .map_err(|_| E::Unavailable)?
                .len();
            if count == expected {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(count, expected);
    }
    assert_eq!(a.network_status()?.peers, 1);
    let incoming = b.network_statistics()?;
    assert_eq!(incoming.connected, 1);
    assert_eq!(incoming.waiting, 0);
    assert!(incoming.received_blocks >= 2 && incoming.received_bytes > 0);
    assert!(a.network_statistics()?.sent_bytes > 0);
    let peers = b.network_peers()?;
    assert_eq!(peers.len(), 1);
    assert!(peers[0].connected && peers[0].pinned);
    assert_eq!(peers[0].routes, ["quic"]);
    assert!(addr.ends_with(&peers[0].id));
    a.stop_network()?;
    a.stop_network()?;
    assert!(!a.network_status()?.running);
    assert_eq!(a.network_statistics()?.connected, 0);
    assert!(a.network_peers()?.is_empty());
    assert!(!a.sync_status()?.running);
    assert_eq!(b.relay(None, addr), Err(E::Running));
    b.stop_network()?;
    assert_eq!(b.relay(None, addr), Err(E::Address));
    let endpoint = b.start_network(None)?.addresses.remove(0);
    assert_eq!(a.traverse(None, &[]), Err(E::Address));
    assert_eq!(a.traverse(None, &["bad".into()]), Err(E::Address));
    assert!(a.traverse(None, std::slice::from_ref(&endpoint))?.running);
    assert_eq!(
        a.traverse(None, std::slice::from_ref(&endpoint)),
        Err(E::Running)
    );
    a.stop_network()?;

    let other = endpoint.replace("/ip4/127.0.0.1/", "/ip4/127.0.0.2/");
    assert_eq!(
        a.traverse(None, &[endpoint.clone(), endpoint.clone()]),
        Err(E::Address)
    );
    assert_eq!(
        a.traverse(None, &[endpoint.clone(), other.clone(), "bad".into()]),
        Err(E::Address)
    );
    assert_eq!(
        a.traverse(None, &vec![endpoint.clone(); 4]),
        Err(E::Address)
    );
    assert!(a.traverse(None, &[endpoint.clone(), other])?.running);
    a.stop_network()?;

    assert_eq!(a.discover(None, &["bad".into()]), Err(E::Address));
    assert_eq!(
        a.discover(
            None,
            &[endpoint.replace("/ip4/127.0.0.1/", "/ip4/10.0.0.1/")]
        ),
        Err(E::Address)
    );
    assert!(a.discover(None, std::slice::from_ref(&endpoint))?.running);
    assert_eq!(a.discover(None, &[]), Err(E::Running));
    a.stop_network()?;

    assert!(a.relay(None, &endpoint)?.running);
    a.stop_network()?;
    b.close_archive().map_err(|_| E::Unavailable)?;
    assert_eq!(b.network_status(), Err(E::Closed));
    assert_eq!(
        b.open_archive(&dir.path().join("b"))
            .map_err(|_| E::Unavailable)?
            .indexed,
        2
    );
    Ok(())
}
