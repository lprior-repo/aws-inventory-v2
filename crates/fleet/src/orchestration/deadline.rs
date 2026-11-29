//! One owned observer per active account keeps cancellation live while borrowed
//! scoped CPU workers join. It owns tokens only, never account or catalog data.
use super::{Duration, RunFailure};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tokio_util::sync::CancellationToken;

pub(super) struct Observer {
    stop: CancellationToken,
    expired: Arc<AtomicBool>,
    deadline: tokio::time::Instant,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl Observer {
    pub(super) fn start(cancel: CancellationToken, timeout: Duration) -> Result<Self, RunFailure> {
        let deadline = tokio::time::Instant::now()
            .checked_add(timeout)
            .ok_or(RunFailure::failed("account_deadline_overflow"))?;
        let stop = CancellationToken::new();
        let stopped = stop.clone();
        let expired = Arc::new(AtomicBool::new(false));
        let elapsed = Arc::clone(&expired);
        let task = tokio::spawn(async move {
            tokio::select! {
                biased;
                () = stopped.cancelled() => {},
                () = tokio::time::sleep_until(deadline) => {
                    elapsed.store(true, Ordering::Release);
                    cancel.cancel();
                },
            }
        });
        Ok(Self {
            stop,
            expired,
            deadline,
            task: Some(task),
        })
    }

    pub(super) async fn stop(mut self) -> Result<bool, RunFailure> {
        let expired =
            self.expired.load(Ordering::Acquire) || tokio::time::Instant::now() >= self.deadline;
        self.stop.cancel();
        if let Some(task) = self.task.as_mut() {
            task.await.map_err(|error| {
                if error.is_panic() {
                    RunFailure::failed("account_deadline_observer_panicked")
                } else {
                    RunFailure::failed("account_deadline_observer_cancelled")
                }
            })?;
        }
        drop(self.task.take());
        Ok(expired)
    }
}

impl Drop for Observer {
    fn drop(&mut self) {
        self.stop.cancel();
        if let Some(task) = &self.task {
            task.abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn deadline_cancels_without_polling_the_account_future() -> Result<(), RunFailure> {
        let cancel = CancellationToken::new();
        let observer = Observer::start(cancel.clone(), Duration::from_secs(2))?;
        tokio::time::advance(Duration::from_secs(2)).await;
        cancel.cancelled().await;
        assert!(observer.stop().await?);
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn completed_account_stops_and_joins_the_observer() -> Result<(), RunFailure> {
        let cancel = CancellationToken::new();
        let observer = Observer::start(cancel.clone(), Duration::from_secs(2))?;
        assert!(!observer.stop().await?);
        tokio::time::advance(Duration::from_secs(3)).await;
        assert!(!cancel.is_cancelled());
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn dropped_owner_aborts_its_observer() -> Result<(), RunFailure> {
        let cancel = CancellationToken::new();
        let observer = Observer::start(cancel.clone(), Duration::from_secs(2))?;
        drop(observer);
        tokio::task::yield_now().await;
        tokio::time::advance(Duration::from_secs(3)).await;
        assert!(!cancel.is_cancelled());
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn observer_cleanup_does_not_expire_already_settled_work() -> Result<(), RunFailure> {
        let observer = Observer::start(CancellationToken::new(), Duration::from_secs(2))?;
        let stopping = observer.stop();
        tokio::pin!(stopping);
        assert!(matches!(
            futures_util::poll!(&mut stopping),
            std::task::Poll::Pending
        ));
        tokio::time::advance(Duration::from_secs(3)).await;
        assert!(!stopping.await?);
        Ok(())
    }

    #[test]
    fn caller_cancellation_takes_priority_over_timeout_and_keeps_ambiguous_cleanup() {
        use inventory_fleet_core::Outcome;
        let failure = RunFailure {
            outcome: Outcome::Cancelled,
            code: "shutdown_deadline_leases_may_remain",
        };
        let result = super::super::observed_result(Err(failure), true, true);
        assert!(matches!(
            result,
            Err(RunFailure {
                outcome: Outcome::Cancelled,
                code: "shutdown_deadline_leases_may_remain",
            })
        ));
        let result = super::super::observed_result(Err(failure), false, true);
        assert!(matches!(
            result,
            Err(RunFailure {
                outcome: Outcome::TimedOut,
                code: "shutdown_deadline_leases_may_remain",
            })
        ));
        let result = super::super::observed_result(
            Err(RunFailure::failed("shutdown_deadline_leases_may_remain")),
            false,
            false,
        );
        assert!(matches!(
            result,
            Err(RunFailure {
                outcome: Outcome::Failed,
                code: "shutdown_deadline_leases_may_remain",
            })
        ));
    }

    #[tokio::test]
    async fn selected_cancellation_drain_keeps_the_inner_cleanup_diagnostic() {
        use inventory_fleet_core::Outcome;
        for outcome in [Outcome::Cancelled, Outcome::TimedOut] {
            let cancel = CancellationToken::new();
            let work = std::future::ready(Err(RunFailure::failed(
                "shutdown_deadline_leases_may_remain",
            )));
            let result = super::super::drain(work, &cancel, Duration::from_secs(1), outcome).await;
            assert!(matches!(result, Err(failure)
                if failure.outcome == outcome && failure.code == "shutdown_deadline_leases_may_remain"));
            assert!(cancel.is_cancelled());
        }
    }
}
