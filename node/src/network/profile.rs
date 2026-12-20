//! Private transport state for explicitly configured archive nodes.
use super::{Failure, Options, remote};
use libp2p::identity::Keypair;
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};
use zeroize::Zeroizing;

/// Read at most `limit` bytes of a regular local `path`. Return a wiping buffer
/// or reject links, unexpected file types and oversized inputs before decoding.
fn read(path: &Path, limit: u64) -> Result<Zeroizing<Vec<u8>>, Failure> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.len() > limit {
        return Err("invalid node file".into());
    }
    let mut data = Zeroizing::new(Vec::new());
    File::open(path)?.take(limit + 1).read_to_end(&mut data)?;
    if data.len() as u64 > limit {
        return Err("node file changed".into());
    }
    Ok(data)
}

/// Apply version 1 settings from `path` to `opts`. Reject unknown, repeated
/// singleton and unpinned settings before opening or modifying any archive.
pub(super) fn configure(opts: &mut Options, path: &Path) -> Result<(), Failure> {
    let bytes = read(path, 65536)?;
    let mut bound = false;
    for line in std::str::from_utf8(&bytes)?.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, value) = line.split_once('=').ok_or("missing value")?;
        match name {
            "listen" if !bound => {
                opts.listen = value.parse()?;
                bound = true;
            }
            "history" if opts.history.is_none() => opts.history = Some(value.parse()?),
            "peer" if opts.peers.len() < 32 => opts.peers.push(remote(value)?),
            _ => return Err("invalid profile".into()),
        }
    }
    opts.persistent = true;
    Ok(())
}

/// Load the node key under the locked private `root` or create it once.
/// Return the transport identity. Never replace an unreadable or damaged key.
pub(super) fn identity(root: &Path) -> Result<Keypair, Failure> {
    let path = root.join("transport.key");
    if path.try_exists()? {
        let bytes = read(&path, 256)?;
        return Ok(Keypair::from_protobuf_encoding(&bytes)?);
    }
    let key = Keypair::generate_ed25519();
    let bytes = Zeroizing::new(key.to_protobuf_encoding()?);
    let mut options = File::options();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.write(true).create_new(true).open(path)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    Ok(key)
}
