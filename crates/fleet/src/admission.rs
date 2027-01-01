use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use tokio_util::sync::CancellationToken;

use crate::RunFailure;

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct CredentialRefreshStats {
    pub admitted: u64,
    pub active: usize,
    pub peak: usize,
}

pub(crate) struct CredentialRefreshTracker {
    admitted: AtomicU64,
    active: AtomicUsize,
    peak: AtomicUsize,
}

impl CredentialRefreshTracker {
    pub(crate) fn new() -> Self {
        Self {
            admitted: AtomicU64::new(0),
            active: AtomicUsize::new(0),
            peak: AtomicUsize::new(0),
        }
    }

    pub(crate) fn track(
        &self,
        cancel: &CancellationToken,
    ) -> Result<CredentialRefreshPermit<'_>, RunFailure> {
        if cancel.is_cancelled() {
            return Err(cancelled());
        }
        self.admitted.fetch_add(1, Ordering::Relaxed);
        let active = self
            .active
            .fetch_add(1, Ordering::Relaxed)
            .saturating_add(1);
        self.peak.fetch_max(active, Ordering::Relaxed);
        Ok(CredentialRefreshPermit { tracker: self })
    }

    pub(crate) fn statistics(&self) -> CredentialRefreshStats {
        CredentialRefreshStats {
            admitted: self.admitted.load(Ordering::Relaxed),
            active: self.active.load(Ordering::Relaxed),
            peak: self.peak.load(Ordering::Relaxed),
        }
    }
}

pub(crate) struct CredentialRefreshPermit<'a> {
    tracker: &'a CredentialRefreshTracker,
}

impl Drop for CredentialRefreshPermit<'_> {
    fn drop(&mut self) {
        self.tracker.active.fetch_sub(1, Ordering::Relaxed);
    }
}

fn cancelled() -> RunFailure {
    RunFailure {
        outcome: inventory_fleet_core::Outcome::Cancelled,
        code: "credential_cancelled",
    }
}

#[cfg(test)]
mod tests {
    use super::CredentialRefreshTracker;
    use std::sync::Arc;
    use tokio::{sync::Barrier, task::JoinSet};
    use tokio_util::sync::CancellationToken;

    const REFRESHES: usize = 8;

    #[tokio::test]
    async fn concurrent_fake_refreshes_have_no_local_cap() -> Result<(), Box<dyn std::error::Error>>
    {
        let tracker = Arc::new(CredentialRefreshTracker::new());
        let barrier = Arc::new(Barrier::new(REFRESHES));
        let cancel = CancellationToken::new();
        let mut tasks = JoinSet::new();
        (0..REFRESHES).for_each(|_| {
            let tracker_copy = Arc::clone(&tracker);
            let barrier_copy = Arc::clone(&barrier);
            let cancel_copy = cancel.clone();
            drop(tasks.spawn(async move {
                fake_source(&tracker_copy, &barrier_copy, &cancel_copy).await
            }));
        });
        while let Some(result) = tasks.join_next().await {
            result??;
        }
        let stats = tracker.statistics();
        assert_eq!(stats.admitted, u64::try_from(REFRESHES)?);
        assert_eq!(stats.active, 0);
        assert_eq!(stats.peak, REFRESHES);
        Ok(())
    }

    #[tokio::test]
    async fn cancelled_refresh_is_not_admitted() -> Result<(), Box<dyn std::error::Error>> {
        let tracker = CredentialRefreshTracker::new();
        let cancel = CancellationToken::new();
        cancel.cancel();
        assert!(tracker.track(&cancel).is_err());
        let stats = tracker.statistics();
        assert_eq!(stats.admitted, 0);
        assert_eq!(stats.active, 0);
        assert_eq!(stats.peak, 0);
        Ok(())
    }

    async fn fake_source(
        tracker: &CredentialRefreshTracker,
        barrier: &Barrier,
        cancel: &CancellationToken,
    ) -> Result<(), crate::RunFailure> {
        let _refresh = tracker.track(cancel)?;
        barrier.wait().await;
        Ok(())
    }
}

#[cfg(test)]
mod invariant_tests;
