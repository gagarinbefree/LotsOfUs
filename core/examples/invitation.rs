//! Bidirectional interop adapter restricted to the two synthetic test identities.
use lotsofus_core::{Device, Error};
use std::io::{self, Read, Write};

/// Restore a public test device from repeated entropy byte `value` or return an identity error.
fn fixture(value: u8) -> Result<Device, Error> {
    let words = bip39::Mnemonic::from_entropy(&[value; 32]).map_err(|_| Error::InvalidPhrase)?;
    Device::recover(&words.to_string())
}

/// Read Bob's binary invitation for Alice and emit a fresh one in reverse.
/// Return an error for malformed input, a different sender or I/O failure.
fn main() -> Result<(), Error> {
    let alice = fixture(0)?;
    let bob = fixture(255)?;
    let mut packet = Vec::new();
    io::stdin()
        .take(274)
        .read_to_end(&mut packet)
        .map_err(|_| Error::Authentication)?;
    let card = alice.open_invitation(&packet)?;
    if lotsofus_core::Contact::from_card(&card)? != bob.contact() {
        return Err(Error::Authentication);
    }
    io::stdout()
        .write_all(&alice.seal_invitation(&bob.contact())?)
        .map_err(|_| Error::Authentication)
}
