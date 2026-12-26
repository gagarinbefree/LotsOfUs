//! Check recipient scope with disposable accounts and no archive or network.
use lotsofus_core::{Device, Error};

/// Check reuse, recovery, wrong accounts, tampering and strict length.
/// Return setup errors without printing a phrase or payload.
#[test]
fn private_invitation_scope() -> Result<(), Error> {
    let (issuer, _) = Device::register("Issuer")?;
    let (reader, words) = Device::register("Reader")?;
    let restored = Device::recover(words.expose())?;
    let mut packet = issuer.seal_invitation(&reader.contact())?;
    assert_eq!(packet.len(), 273);
    assert!(packet != issuer.seal_invitation(&reader.contact())?);
    assert!(issuer.open_invitation(&packet).is_err());
    for account in [&reader, &reader, &restored] {
        assert!(account.open_invitation(&packet)? == issuer.contact_card());
    }
    for end in 0..packet.len() {
        assert!(reader.open_invitation(&packet[..end]).is_err());
    }
    for offset in [0, 31, 32, 192, 193, 272] {
        packet[offset] ^= 1;
        assert!(reader.open_invitation(&packet).is_err());
        packet[offset] ^= 1;
    }
    packet.push(0);
    assert!(reader.open_invitation(&packet).is_err());
    Ok(())
}
