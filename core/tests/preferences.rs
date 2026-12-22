//! Device-local encryption uses fresh randomness and independent purposes.
use lotsofus_core::{Device, Error};

/// Check round trips and isolation after recovery. Propagate only fixed failures.
#[test]
fn local_state_is_private() -> Result<(), Error> {
    let (a, words) = Device::register("Example")?;
    let b = Device::recover(words.expose())?;
    let mut sealed = a.seal_local(b"read", b"example")?;
    assert_ne!(sealed, a.seal_local(b"read", b"example")?);
    assert_eq!(a.open_local(b"read", &sealed)?.as_slice(), b"example");
    assert!(a.open_local(b"read", &sealed[..12]).is_err());
    assert!(a.open_local(b"draft", &sealed).is_err());
    assert!(b.open_local(b"read", &sealed).is_err());
    sealed[0] ^= 1;
    assert!(a.open_local(b"read", &sealed).is_err());
    Ok(())
}
