//! Verify opt-in storage under the existing archive lock.
use lotsofus_api::v1::{NetworkError as E, Session};

/// Check public invitation round trips and reject untrusted input without persistent side effects.
/// Return any unexpected error from the isolated account or socket.
#[test]
fn invitation_preview() -> Result<(), E> {
    let dir = tempfile::tempdir().map_err(|_| E::Unavailable)?;
    let mut a = Session::register("A").map_err(|_| E::Unavailable)?;
    a.confirm().map_err(|_| E::Unavailable)?;
    let card = a.contact_card();
    let empty = a.create_invitation(&[])?;
    assert_eq!(empty, format!("lots:1:{card}"));
    assert_eq!(a.preview_invitation(&empty)?.card, card);
    a.open_archive(dir.path()).map_err(|_| E::Unavailable)?;
    let peer = a.start_network(None)?.addresses.remove(0);
    a.stop_network()?;
    let list = vec![peer.clone()];
    let text = a.create_invitation(&list)?;
    let preview = a.preview_invitation(&text)?;
    assert_eq!(preview.peers, list);
    assert_eq!(preview.account_id, lotsofus_api::v1::hex(a.account_id()));
    for invalid in [
        text.replace("lots:1:", "lots:2:"),
        format!("{text}|"),
        format!("{text}|{peer}"),
        format!("lots:1:{}", "0".repeat(322)),
        format!("{text}\n"),
        "X".repeat(1200),
    ] {
        assert!(a.preview_invitation(&invalid).is_err());
    }
    assert!(a.create_invitation(&vec![peer; 4]).is_err());
    assert!(a.saved_peers()?.is_empty());
    assert!(!a.network_status()?.running);
    Ok(())
}

/// Round-trip a trusted address, test isolation and preserve the previous revision on error.
/// Return any unexpected fixture or API failure.
#[test]
fn explicit_peer_book() -> Result<(), E> {
    let dir = tempfile::tempdir().map_err(|_| E::Unavailable)?;
    let mut a = Session::register("A").map_err(|_| E::Unavailable)?;
    let mut b = Session::register("B").map_err(|_| E::Unavailable)?;
    assert_eq!(a.saved_peers(), Err(E::Closed));
    for owner in [&mut a, &mut b] {
        owner.confirm().map_err(|_| E::Unavailable)?;
    }
    a.open_archive(dir.path()).map_err(|_| E::Unavailable)?;
    assert!(a.saved_peers()?.is_empty());
    let addr = a.start_network(None)?.addresses.remove(0);
    a.stop_network()?;
    let (_, id) = addr.rsplit_once("/p2p/").ok_or(E::Address)?;
    let alternate = format!("/ip4/127.0.0.1/udp/43210/quic-v1/p2p/{id}");
    let list = vec![addr.clone(), alternate];
    assert_eq!(a.set_saved_peers(&list)?, list);
    assert!(a.startup_peers()?.is_empty());
    assert_eq!(a.set_startup_peers(&list[1..]), Err(E::Address));
    assert_eq!(a.set_startup_peers(&list)?, list);
    assert_eq!(
        a.set_saved_peers(&[addr.clone(), "bad".into()]),
        Err(E::Address)
    );
    assert_eq!(a.set_saved_peers(&vec![addr.clone(); 33]), Err(E::Address));
    assert_eq!(a.set_saved_peers(&[addr.clone(), addr]), Err(E::Address));
    a.close_archive().map_err(|_| E::Unavailable)?;
    b.open_archive(dir.path()).map_err(|_| E::Unavailable)?;
    assert!(b.saved_peers()?.is_empty());
    b.close_archive().map_err(|_| E::Unavailable)?;
    a.open_archive(dir.path()).map_err(|_| E::Unavailable)?;
    assert_eq!(a.saved_peers()?, list);
    assert_eq!(a.startup_peers()?, list);
    assert!(!a.network_status()?.running);
    a.start_network(None)?;
    assert!(a.network_peers()?.is_empty());
    assert_eq!(a.set_saved_peers(&[]), Err(E::Running));
    a.stop_network()?;
    assert!(a.set_saved_peers(&[])?.is_empty());
    a.set_saved_peers(&list)?;
    assert!(a.startup_peers()?.is_empty());
    a.set_saved_peers(&[])?;
    assert!(a.saved_peers()?.is_empty());
    let path = dir.path().join(format!(
        "trusted-{}.peers",
        lotsofus_api::v1::hex(a.account_id())
    ));
    for damaged in [b"bad".as_slice(), &[0xff], &[b'x'; 9000]] {
        std::fs::write(&path, damaged).map_err(|_| E::Unavailable)?;
        assert_eq!(a.saved_peers(), Err(E::Unavailable));
    }
    Ok(())
}
