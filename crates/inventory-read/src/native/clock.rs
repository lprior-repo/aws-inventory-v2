use std::{future::Future, time::Duration};

use tokio::time::{Instant, timeout_at};

use super::NativeReadError;

/// The single absolute deadline a native snapshot lives by.
///
/// Opening the snapshot and every later read on it share this deadline, so a
/// sequence of reads cannot extend a snapshot past `max_snapshot_age`, and a read
/// that never answers fails with `SnapshotExpired` instead of hanging.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SnapshotClock {
    deadline: Instant,
}

impl SnapshotClock {
    pub(crate) fn start(max_age: Duration) -> Result<Self, NativeReadError> {
        Instant::now()
            .checked_add(max_age)
            .map(|deadline| Self { deadline })
            .ok_or(NativeReadError::Options)
    }

    pub(crate) fn expired(&self) -> bool {
        Instant::now() >= self.deadline
    }

    pub(crate) async fn bound<F: Future>(&self, work: F) -> Result<F::Output, NativeReadError> {
        timeout_at(self.deadline, work)
            .await
            .map_err(|_| NativeReadError::SnapshotExpired)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::time::{Instant, sleep};

    use super::{NativeReadError, SnapshotClock};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    const AGE: Duration = Duration::from_secs(5);

    fn elapsed(start: Instant) -> Duration {
        Instant::now().duration_since(start)
    }

    #[tokio::test(start_paused = true)]
    async fn reads_share_one_absolute_deadline_instead_of_a_budget_per_read() -> TestResult {
        let start = Instant::now();
        let clock = SnapshotClock::start(AGE)?;

        let first = clock.bound(async {
            sleep(Duration::from_secs(3)).await;
            7_u8
        });
        assert_eq!(first.await?, 7);
        assert_eq!(elapsed(start), Duration::from_secs(3));

        let second = clock.bound(sleep(Duration::from_secs(3))).await;
        assert!(matches!(second, Err(NativeReadError::SnapshotExpired)));
        assert_eq!(elapsed(start), AGE);
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn a_read_that_never_answers_fails_at_the_deadline_instead_of_hanging() -> TestResult {
        let start = Instant::now();
        let clock = SnapshotClock::start(AGE)?;

        let stalled = clock.bound(std::future::pending::<()>()).await;
        assert!(matches!(stalled, Err(NativeReadError::SnapshotExpired)));
        assert_eq!(elapsed(start), AGE);
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn the_snapshot_expires_exactly_at_its_age() -> TestResult {
        let clock = SnapshotClock::start(AGE)?;
        tokio::time::advance(AGE.saturating_sub(Duration::from_millis(1))).await;
        assert!(!clock.expired());
        tokio::time::advance(Duration::from_millis(1)).await;
        assert!(clock.expired());
        let late = clock.bound(sleep(Duration::from_millis(1))).await;
        assert!(matches!(late, Err(NativeReadError::SnapshotExpired)));
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn an_unrepresentable_age_is_rejected_as_bad_options() {
        assert!(matches!(
            SnapshotClock::start(Duration::MAX),
            Err(NativeReadError::Options)
        ));
    }
}
