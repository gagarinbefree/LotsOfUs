//! Offline preferences for explicitly trusted transport addresses.
use super::{NetworkError as E, Session};
use lotsofus_node::network::embedded::Network;
use std::io::{Read, Write};

/// Public contact data and untrusted routes. Only the device card is authenticated.
pub struct Invitation {
    /// Canonical public contact card for a separate consent step.
    pub card: String,
    /// Account identifier authenticated by the signed card.
    pub account_id: String,
    /// Unverified route suggestions. Never automatically save or dial these.
    pub peers: Vec<String>,
}

/// Check the number and canonical form of suggested `peers`. Return an address error on failure.
fn validate_routes(peers: &[String]) -> Result<(), E> {
    if peers.len() > 3 || peers.iter().any(|p| p.len() > 256) {
        return Err(E::Address);
    }
    Network::validate_peers(peers)
}

/// Create and inspect offline invitations without consulting the local address book.
impl Session {
    /// Return a v1 invitation containing this device card and explicitly supplied `peers`.
    /// Fail on noncanonical, excessive or repeated suggestions. No listener is required.
    pub fn create_invitation(&self, peers: &[String]) -> Result<String, E> {
        validate_routes(peers)?;
        let mut text = format!("lots:1:{}", self.contact_card());
        for peer in peers {
            text.push('|');
            text.push_str(peer);
        }
        Ok(text)
    }

    /// Parse `text` and return a verified card and untrusted suggestions, or an address error.
    /// No account, archive, peer list or socket is changed.
    pub fn preview_invitation(&self, text: &str) -> Result<Invitation, E> {
        if text.len() > 1100 {
            return Err(E::Address);
        }
        let mut parts = text.strip_prefix("lots:1:").ok_or(E::Address)?.split('|');
        let card = parts.next().ok_or(E::Address)?;
        if card.len() != 322 || card.bytes().any(|b| b.is_ascii_uppercase()) {
            return Err(E::Address);
        }
        let peers = parts.map(str::to_owned).collect::<Vec<_>>();
        validate_routes(&peers)?;
        let account_id = super::verify_card(card).map_err(|_| E::Address)?;
        Ok(Invitation {
            card: card.to_owned(),
            account_id,
            peers,
        })
    }
}

/// Separate startup consent is authenticated with this journal's local key.
const STARTUP: &str = "startup-v1";
/// Maximum length of a newline-delimited book of 32 pinned endpoints.
const BOOK_LIMIT: usize = 32 * 257;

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

    /// Return the approved book only while every saved address still matches.
    /// Missing consent is empty. Fail closed on archive or authentication errors.
    pub fn startup_peers(&self) -> Result<Vec<String>, E> {
        self.archive.as_ref().ok_or(E::Closed)?;
        let grant = self
            .load_local(STARTUP, BOOK_LIMIT)
            .map_err(|_| E::Unavailable)?;
        if grant.is_empty() {
            return Ok(Vec::new());
        }
        let saved = self.saved_peers()?;
        if saved.join("\n").as_bytes() == grant.as_slice() {
            Ok(saved)
        } else {
            Ok(Vec::new())
        }
    }

    /// Approve exactly the reviewed saved `peers` or revoke with an empty list.
    /// Return the grant after persistence or a fixed archive, network or address error.
    pub fn set_startup_peers(&mut self, peers: &[String]) -> Result<Vec<String>, E> {
        if self.archive.as_ref().ok_or(E::Closed)?.network.is_some() {
            return Err(E::Running);
        }
        if !peers.is_empty() && peers != self.saved_peers()? {
            return Err(E::Address);
        }
        self.save_local(STARTUP, peers.join("\n").as_bytes(), BOOK_LIMIT)
            .map_err(|_| E::Unavailable)?;
        Ok(peers.to_vec())
    }

    /// Atomically replace saved `peers` after explicit consent, returning the accepted list.
    /// Require a stopped network. Reject invalid or duplicate pins before changing the file.
    pub fn set_saved_peers(&mut self, peers: &[String]) -> Result<Vec<String>, E> {
        let archive = self.archive.as_ref().ok_or(E::Closed)?;
        if archive.network.is_some() {
            return Err(E::Running);
        }
        Network::validate_peers(peers)?;
        let path = archive.trusted.clone();
        // Revoke first so a crash cannot authorize a replacement list.
        self.set_startup_peers(&[])?;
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
