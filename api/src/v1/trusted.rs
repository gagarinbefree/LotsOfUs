//! Offline preferences for explicitly trusted transport addresses.
use super::{NetworkError as E, Session};
use lotsofus_node::network::embedded::Network;
use std::io::{Read, Write};

/// Keep addresses local to the account and independent of contacts and journals.
impl Session {
    /// Return validated direct endpoints without starting a listener.
    /// A missing file is empty. Fail closed on damaged or unreadable preferences.
    pub fn saved_peers(&self) -> Result<Vec<String>, E> {
        let path = &self.archive.as_ref().ok_or(E::Closed)?.trusted;
        match path.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Ok(m) if m.is_file() => (),
            _ => return Err(E::Unavailable),
        }
        let mut data = String::new();
        const LIMIT: u64 = 32 * 257;
        std::fs::File::open(path)
            .and_then(|f| f.take(LIMIT + 1).read_to_string(&mut data))
            .map_err(|_| E::Unavailable)?;
        if data.len() as u64 > LIMIT || (!data.is_empty() && !data.ends_with('\n')) {
            return Err(E::Unavailable);
        }
        let peers = data.lines().map(str::to_owned).collect::<Vec<_>>();
        Network::validate_peers(&peers).map_err(|_| E::Unavailable)?;
        Ok(peers)
    }

    /// Atomically replace saved `peers` after explicit consent, returning the accepted list.
    /// Require a stopped network. Reject invalid or duplicate pins before changing the file.
    pub fn set_saved_peers(&mut self, peers: &[String]) -> Result<Vec<String>, E> {
        let archive = self.archive.as_ref().ok_or(E::Closed)?;
        if archive.network.is_some() {
            return Err(E::Running);
        }
        Network::validate_peers(peers)?;
        let path = &archive.trusted;
        let mut temp = tempfile::NamedTempFile::new_in(path.parent().ok_or(E::Unavailable)?)
            .map_err(|_| E::Unavailable)?;
        for peer in peers {
            writeln!(temp, "{peer}").map_err(|_| E::Unavailable)?;
        }
        temp.as_file().sync_all().map_err(|_| E::Unavailable)?;
        temp.persist(path).map_err(|_| E::Unavailable)?;
        Ok(peers.to_vec())
    }
}
