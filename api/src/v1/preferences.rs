//! Device-local files protected independently of the replicated journals.
use super::{MessageError as E, Session};
use std::io::{Read, Write};
use zeroize::Zeroizing;

/// Protect local settings in the locked archive. Only internal constants select the purpose.
impl Session {
    /// Resolve the file for `purpose` and this device or return a closed archive error.
    fn local_path(&self, purpose: &str) -> Result<std::path::PathBuf, E> {
        let root = self
            .archive
            .as_ref()
            .ok_or(E::Closed)?
            .contacts
            .parent()
            .ok_or(E::Unavailable)?;
        Ok(root.join(format!(
            "{}-{}.local",
            purpose,
            super::hex(self.journal_id())
        )))
    }

    /// Return authenticated contents for `purpose`, empty if absent. Reject links,
    /// excessive sizes above `limit` bytes of plaintext, or any authentication failure.
    pub(super) fn load_local(&self, purpose: &str, limit: usize) -> Result<Zeroizing<Vec<u8>>, E> {
        let path = self.local_path(purpose)?;
        match path.symlink_metadata() {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Zeroizing::new(Vec::new()));
            }
            Ok(meta) if meta.is_file() => (),
            _ => return Err(E::Unavailable),
        }
        let mut data = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(limit as u64 + 41).read_to_end(&mut data))
            .map_err(|_| E::Unavailable)?;
        if data.len() > limit + 40 {
            return Err(E::Unavailable);
        }
        self.device
            .open_local(purpose.as_bytes(), &data)
            .map_err(|_| E::Unavailable)
    }

    /// Atomically replace validated `purpose` data with encrypted `bytes` up to
    /// `limit` bytes. Return success after sync and replacement or a storage error.
    pub(super) fn save_local(
        &mut self,
        purpose: &str,
        bytes: &[u8],
        limit: usize,
    ) -> Result<(), E> {
        if bytes.len() > limit {
            return Err(E::Unavailable);
        }
        let path = self.local_path(purpose)?;
        let sealed = self
            .device
            .seal_local(purpose.as_bytes(), bytes)
            .map_err(|_| E::Unavailable)?;
        let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or(E::Unavailable)?)
            .map_err(|_| E::Unavailable)?;
        tmp.write_all(&sealed).map_err(|_| E::Unavailable)?;
        tmp.as_file().sync_all().map_err(|_| E::Unavailable)?;
        tmp.persist(path).map_err(|_| E::Unavailable)?;
        Ok(())
    }
}
