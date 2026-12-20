//! Apply local history settings without exposing disk paths or signing material.
use super::Session;
use lotsofus_core::{ArchiveError, Retention};
use lotsofus_node::network::now;

/// Public history control failures. A storage failure can require reopening the archive.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistoryError {
    /// Attach an archive before reading or changing the window.
    Closed,
    /// Expected all or a canonical positive decimal day count.
    InvalidDays,
    /// A filesystem or checkpoint operation failed.
    Unavailable,
}

/// Local result of one cleanup pass, with counters measured in whole files.
#[derive(Debug, Eq, PartialEq)]
pub struct HistoryReport {
    /// Canonical day count or all.
    pub days: String,
    /// Verified expired segments removed during this pass.
    pub removed: u64,
    /// Expired segments retained for diagnosis.
    pub preserved: u64,
}

/// Serialize policy changes with local sends and transport inserts.
impl Session {
    /// Return the current local day setting without modifying the archive, or fail if detached.
    pub fn history(&self) -> Result<String, HistoryError> {
        Ok(self
            .archive
            .as_ref()
            .ok_or(HistoryError::Closed)?
            .policy
            .to_string())
    }

    /// Persist `days` and prune verified expired files. Return cleanup counts or a
    /// fixed failure. A partial write detaches the archive and stops its network.
    pub fn set_history(&mut self, days: &str) -> Result<HistoryReport, HistoryError> {
        let policy = days.parse().map_err(|_| HistoryError::InvalidDays)?;
        self.apply_history(Some(policy))
    }

    /// Enforce the saved selection once per UTC window. Return counts for this pass
    /// or a fixed failure. Unlimited retention never prunes files.
    pub fn maintain_history(&mut self) -> Result<HistoryReport, HistoryError> {
        self.apply_history(None)
    }

    /// Apply optional `selection` under the replica lock. Return counts on success.
    /// Drop the guard before detaching on errors so worker shutdown can complete.
    fn apply_history(
        &mut self,
        selection: Option<Retention>,
    ) -> Result<HistoryReport, HistoryError> {
        let live = self.archive.as_mut().ok_or(HistoryError::Closed)?;
        let policy = selection.unwrap_or(live.policy);
        let time = now();
        let cutoff = policy.cutoff(time);
        let mut report = HistoryReport {
            days: policy.to_string(),
            removed: 0,
            preserved: 0,
        };
        if selection.is_none() && cutoff == live.cleaned {
            return Ok(report);
        }
        let result = live
            .lock()
            .map_err(|_| ArchiveError::Corrupt)
            .and_then(|mut replica| {
                let stats = replica.set_history(policy, time)?;
                let state = self.device.reconcile(replica.archive())?;
                Ok((stats, state))
            });
        let Ok((stats, state)) = result else {
            self.archive = None;
            return Err(HistoryError::Unavailable);
        };
        live.policy = policy;
        live.cleaned = cutoff;
        live.state = state;
        report.removed = stats.removed as u64;
        report.preserved = stats.preserved as u64;
        Ok(report)
    }
}
