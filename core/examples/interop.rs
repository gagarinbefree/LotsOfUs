//! Test-only stdin/stdout adapter for interop/compatibility.test.mjs.
use lotsofus_core::{Device, Error, inspect};
use std::io::{self, Read, Write};

/// Recreate a public synthetic account for the language compatibility test.
/// Repeat `byte` to form synthetic entropy. Return a test device or a recovery error.
fn participant(byte: u8) -> Result<Device, Error> {
    let words = bip39::Mnemonic::from_entropy(&[byte; 32]).map_err(|_| Error::InvalidPhrase)?;
    Device::recover(&words.to_string())
}

/// Validate the incoming example and emit a newly signed response.
/// Read a record from stdin and return success after writing the response, or a validation or I/O error.
fn main() -> Result<(), Error> {
    let mut alice = participant(0)?;
    alice.set_nickname("Анна")?;
    let bob = participant(255)?;
    let mut packet = Vec::new();
    io::stdin()
        .take(66000)
        .read_to_end(&mut packet)
        .map_err(|_| Error::InvalidBlock)?;
    let meta = inspect(&packet)?;
    let mut card = Vec::from(meta.journal);
    let offset = 112 + meta.nickname.len();
    card.extend_from_slice(&packet[offset..offset + 129]);
    let contact = lotsofus_core::Contact::from_card(&card)?;
    let expected = "Привет!".as_bytes();
    if meta.sender != bob.contact()
        || meta.recipient != alice.contact().id()
        || meta.nickname != "Борис"
        || alice.open(&packet)?.as_slice() != expected
        || bob.open(&packet)?.as_slice() != expected
    {
        return Err(Error::Authentication);
    }
    let first = alice.send(&contact, 1700000001, b"first")?;
    let second = alice.send(&contact, 1700000002, expected)?;
    let mut out = io::stdout().lock();
    let len = u32::try_from(first.len()).map_err(|_| Error::TooLarge)?;
    out.write_all(&len.to_be_bytes())
        .and_then(|_| out.write_all(&first))
        .and_then(|_| out.write_all(&second))
        .map_err(|_| Error::InvalidBlock)
}
