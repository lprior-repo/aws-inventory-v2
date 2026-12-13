//! Concurrent accounts share a queue. A refresh can cover only the seeds
//! committed before its statement started, even if more commit while it runs.
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::Mutex;

#[derive(Default)]
pub(in crate::inventory::postgres) struct Statistics {
    committed: AtomicU64,
    analyzed: Mutex<u64>,
}

impl Statistics {
    pub(super) async fn refresh<E>(
        &self,
        analyze: impl Future<Output = Result<(), E>>,
    ) -> Result<(), E> {
        let seed = self.committed.fetch_add(1, Ordering::Relaxed);
        let mut analyzed = self.analyzed.lock().await;
        if *analyzed > seed {
            return Ok(());
        }
        let covered = self.committed.load(Ordering::Relaxed);
        let result = analyze.await;
        // A failed optional refresh should not trigger serial retries by
        // already queued callers. A new seed can retry immediately.
        *analyzed = if result.is_ok() {
            covered
        } else {
            self.committed.load(Ordering::Relaxed)
        };
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[tokio::test]
    async fn a_failed_attempt_releases_waiters_and_allows_a_later_retry() {
        let stats = Statistics::default();
        let run = || {
            stats.refresh(async {
                tokio::task::yield_now().await;
                Err::<(), _>("failed")
            })
        };
        let mut first = std::pin::pin!(run());
        let mut waiting = std::pin::pin!(run());
        assert!(futures_util::poll!(&mut first).is_pending());
        assert!(futures_util::poll!(&mut waiting).is_pending());
        assert_eq!(first.await, Err("failed"));
        assert_eq!(waiting.await, Ok(()));
        assert_eq!(run().await, Err("failed"));
    }

    #[tokio::test]
    async fn only_coalesces_seeds_committed_before_the_refresh_started() {
        let stats = Statistics::default();
        let calls = Cell::new(0_u32);
        let refresh = || {
            stats.refresh(async {
                calls.set(calls.get().saturating_add(1));
                Ok::<_, ()>(())
            })
        };
        let mut first = std::pin::pin!(stats.refresh(async {
            tokio::task::yield_now().await;
            Ok::<_, ()>(())
        }));
        assert!(futures_util::poll!(&mut first).is_pending());
        let mut second = std::pin::pin!(refresh());
        let mut third = std::pin::pin!(refresh());
        assert!(futures_util::poll!(&mut second).is_pending());
        assert!(futures_util::poll!(&mut third).is_pending());
        assert_eq!(first.await, Ok(()));
        assert_eq!(second.await, Ok(()));
        assert_eq!(third.await, Ok(()));
        assert_eq!(calls.get(), 1);
        assert_eq!(stats.refresh(async { Err::<(), _>(()) }).await, Err(()));
        assert_eq!(refresh().await, Ok(()));
        assert_eq!(calls.get(), 2);
    }
}
