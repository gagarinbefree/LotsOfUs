//! Exchange a real LOT segment with the independent JavaScript test peer.
use lotsofus_core::{Archive, ArchiveError, Device, DiskArchive, Error, inspect};
use std::io::{self, Read, Write};

/// Read a public fixture, append a signed reply, then return both records as one segment.
/// Read stdin and return success after writing the LOT segment to stdout, or an archive error.
fn main() -> Result<(), ArchiveError> {
    let dir = tempfile::tempdir()?;
    let history = dir.path().join("history");
    std::fs::create_dir(&history)?;
    let segment = history.join("2023-11-14.0001.lot");
    let mut input = Vec::new();
    io::stdin().take(66000).read_to_end(&mut input)?;
    std::fs::write(&segment, &input)?;
    let mut archive = DiskArchive::open(dir.path())?;
    if archive.report().indexed != 1 {
        return Err(ArchiveError::Corrupt);
    }
    let words = bip39::Mnemonic::from_entropy(&[0; 32]).map_err(|_| Error::InvalidPhrase)?;
    let mut alice = Device::recover(&words.to_string())?;
    alice.set_nickname("Анна")?;
    let block = input.get(8..).ok_or(ArchiveError::Corrupt)?;
    let incoming = inspect(block)?;
    let indexed = archive.range(incoming.journal, 1..=1, 1)?;
    if indexed.first().map(Vec::as_slice) != Some(block)
        || alice.open(block)?.as_slice() != "Привет!".as_bytes()
    {
        return Err(ArchiveError::Corrupt);
    }
    let reply = alice.send(&incoming.sender, 1700000001, "Привет!".as_bytes())?;
    archive.store(&reply)?;
    drop(archive);
    io::stdout().write_all(&std::fs::read(segment)?)?;
    Ok(())
}
