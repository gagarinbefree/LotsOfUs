//! Exercise the public bridge without importing transport or engine types.
use lotsofus_bridge::api::enroll;

/// Check private listener lifetime, peer pinning and QUIC connectivity.
/// Return fixed failures without exposing addresses or device credentials.
#[test]
fn network_lifetime() -> Result<(), String> {
    let root = tempfile::tempdir().map_err(|_| "temp")?;
    let mut a = enroll("A".into()).ok_or("register")?;
    let mut b = enroll("B".into()).ok_or("register")?;
    assert_eq!(a.network_status().err().as_deref(), Some("ARCHIVE_CLOSED"));
    for (peer, name) in [(&mut a, "a"), (&mut b, "b")] {
        peer.confirm().ok_or("confirmation")?;
        peer.open_archive(root.path().join(name).to_string_lossy().into_owned())?;
        assert!(!peer.network_status()?.running);
        assert!(peer.dial("bad".into()).is_err());
    }
    assert_eq!(a.history_days()?, "all");
    assert_eq!(a.set_history("30".into())?.days, "30");
    assert_eq!(a.maintain_history()?.removed, "0");
    assert!(a.set_history("0".into()).is_err());
    let status = a.start_network(Some("/ip4/127.0.0.1/udp/0/quic-v1".into()))?;
    assert!(a.start_network(None).is_err());
    b.bootstrap(None, false, status.addresses.clone())?;
    assert!(b.dial("/ip4/127.0.0.1/tcp/1".into()).is_err());
    b.connect(status.addresses.first().ok_or("address")?.clone())?;
    for _ in 0..200 {
        if a.network_status()?.peers == 1 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(a.network_status()?.peers, 1);
    a.stop_network()?;
    assert!(!a.network_status()?.running);
    b.close_archive()?;
    Ok(())
}
