use super::{ApiExecutor, SweepError, SweepSummary};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::Notify;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Running { active: usize },
    Done,
}

pub(in crate::execution::draining) struct Activity {
    state: Mutex<State>,
    changed: Notify,
    generation: AtomicU64,
    capacity: usize,
}

impl Activity {
    pub(super) fn new(workers: usize) -> Self {
        Self {
            state: Mutex::new(if workers == 0 {
                State::Done
            } else {
                State::Running { active: workers }
            }),
            changed: Notify::new(),
            generation: AtomicU64::new(0),
            capacity: workers,
        }
    }

    pub(in crate::execution::draining) fn page_committed(&self) {
        self.generation.fetch_add(1, Ordering::Release);
        self.changed.notify_waiters();
    }

    pub(in crate::execution::draining) fn work_generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    pub(super) async fn settle(
        &self,
        executor: &ApiExecutor,
        work: impl Future<Output = Result<SweepSummary, SweepError>>,
    ) -> Result<(SweepSummary, bool), SweepError> {
        let changed = self.changed.notified();
        tokio::pin!(changed);
        changed.as_mut().enable();
        // Register before the final queue lookup. Otherwise a sibling could
        // commit children between an empty lookup and registering this waiter.
        let summary = work.await?;
        if self.leave()? {
            self.changed.notify_waiters();
            return Ok((summary, false));
        }
        tokio::select! {
            biased;
            () = executor.cancelled() => return Err(inventory_engine::limiter::ApiError::Cancelled.into()),
            () = &mut changed => {},
        }
        self.reenter().map(|again| (summary, again))
    }

    #[cfg(test)]
    async fn wait_for_work(&self, executor: &ApiExecutor) -> Result<bool, SweepError> {
        self.settle(executor, std::future::ready(Ok(SweepSummary::default())))
            .await
            .map(|(_, again)| again)
    }

    fn leave(&self) -> Result<bool, SweepError> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| SweepError::Operation("account worker activity lock poisoned"))?;
        let next = match *state {
            State::Running { active: 1 } => State::Done,
            State::Running { active } if active > 1 => State::Running {
                active: active
                    .checked_sub(1)
                    .ok_or(SweepError::Operation("account worker activity underflow"))?,
            },
            State::Running { .. } | State::Done => {
                return Err(SweepError::Operation("account worker activity underflow"));
            }
        };
        *state = next;
        Ok(matches!(next, State::Done))
    }

    fn reenter(&self) -> Result<bool, SweepError> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| SweepError::Operation("account worker activity lock poisoned"))?;
        let State::Running { active } = *state else {
            return Ok(false);
        };
        let active = active
            .checked_add(1)
            .filter(|active| *active <= self.capacity)
            .ok_or(SweepError::Operation("account worker activity overflow"))?;
        *state = State::Running { active };
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_engine::limiter::ExecutorConfig;
    use std::task::Poll;

    #[test]
    fn page_commit_increments_work_generation() {
        let activity = Activity::new(1);
        assert_eq!(activity.work_generation(), 0);
        activity.page_committed();
        assert_eq!(activity.work_generation(), 1);
        activity.page_committed();
        assert_eq!(activity.work_generation(), 2);
    }

    #[tokio::test]
    async fn idle_workers_rejoin_when_one_parent_releases_children()
    -> Result<(), Box<dyn std::error::Error>> {
        let activity = Activity::new(4);
        let executor = ApiExecutor::new(ExecutorConfig::default())?;
        let first = activity.wait_for_work(&executor);
        let second = activity.wait_for_work(&executor);
        let third = activity.wait_for_work(&executor);
        tokio::pin!(first, second, third);
        assert!(matches!(futures_util::poll!(&mut first), Poll::Pending));
        assert!(matches!(futures_util::poll!(&mut second), Poll::Pending));
        assert!(matches!(futures_util::poll!(&mut third), Poll::Pending));
        activity.page_committed();
        assert!(first.await?);
        assert!(second.await?);
        assert!(third.await?);
        let state = activity.state.lock().map_err(|_| "activity poisoned")?;
        assert_eq!(*state, State::Running { active: 4 });
        Ok(())
    }

    #[tokio::test]
    async fn collective_quiescence_releases_all_idle_workers()
    -> Result<(), Box<dyn std::error::Error>> {
        let activity = Activity::new(2);
        let executor = ApiExecutor::new(ExecutorConfig::default())?;
        let first = activity.wait_for_work(&executor);
        tokio::pin!(first);
        assert!(matches!(futures_util::poll!(&mut first), Poll::Pending));
        assert!(!activity.wait_for_work(&executor).await?);
        assert!(!first.await?);
        Ok(())
    }

    #[tokio::test]
    async fn cancellation_releases_idle_workers_without_a_page_notification()
    -> Result<(), Box<dyn std::error::Error>> {
        let activity = Activity::new(2);
        let executor = ApiExecutor::new(ExecutorConfig::default())?;
        let idle = activity.wait_for_work(&executor);
        tokio::pin!(idle);
        assert!(matches!(futures_util::poll!(&mut idle), Poll::Pending));
        executor.cancel();
        assert!(idle.await.is_err());
        Ok(())
    }

    #[tokio::test]
    async fn child_commit_during_the_last_empty_claim_is_not_lost()
    -> Result<(), Box<dyn std::error::Error>> {
        let activity = Activity::new(2);
        let executor = ApiExecutor::new(ExecutorConfig::default())?;
        let work = async {
            activity.page_committed();
            Ok(SweepSummary::default())
        };
        let next = activity.settle(&executor, work);
        tokio::pin!(next);
        assert!(matches!(
            futures_util::poll!(&mut next),
            Poll::Ready(Ok((_, true)))
        ));
        Ok(())
    }
}
