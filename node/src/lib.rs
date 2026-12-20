//! Shared headless transport for the command line and Client API.
/// Bounded libp2p streams.
mod codec;
/// Transport and live command loop.
pub mod network;
use lotsofus_core::ArchiveError;
use std::{io::Read, path::Path};

/// Read at most one byte beyond the maximum signed message size.
/// Return signed bytes read from `input` or reject oversize or unreadable files.
pub fn read_block(input: &Path) -> Result<Vec<u8>, ArchiveError> {
    let mut bytes = Vec::new();
    std::fs::File::open(input)?
        .take(65967)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}
