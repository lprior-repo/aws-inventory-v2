//! Settle-vs-registration races on the account barrier.
//!
//! `AccountBarrier::wait` samples `accepted` between creating its lazy
//! notification and registering it on the first poll. A `settle` landing in
//! that window is missed by the waiter-list scan, so tokio's notify_waiters
//! counter snapshot plus the locked recheck at registration is what retains
//! the wake. These tests pin that contract: the deterministic reproduction
//! forces the exact window on a paused clock, and the multi-threaded stress
//! races settle against the waiter's sample on real time.
use std::{
    sync::atomic::{AtomicUsize, Ordering},
    sync::Arc,
    time::Duration,
};

use inventory_engine::inventory::StoreError;
use tokio::{
    sync::Notify,
    time::{Instant, timeout_at},
};

use super::TestResult;
use crate::producer::AccountBarrier;

struct Trial {
    outcome: Result<(), StoreError>,
    elapsed: Duration,
}

#[tokio::test(start_paused = true)]
async fn a_settle_between_lazy_construction_and_registration_is_not_lost() -> TestResult {
    let notify = Notify::new();
    let accepted = AtomicUsize::new(1);
    // wait's first step: the lazy future snapshots the notify_waiters counter.
    let notified = notify.notified();
    // The sample observes pending work, so the waiter would otherwise park.
    check!(accepted.load(Ordering::Acquire) != 0, "sample saw no pending work");
    // Settle lands after the sample and before the future is ever polled:
    // the waiter list is empty, so notify_waiters only bumps the counter.
    accepted.fetch_sub(1, Ordering::AcqRel);
    notify.notify_waiters();
    // Registration at first poll must complete the future from the counter
    // recheck instead of parking it to the deadline.
    let outcome = timeout_at(
        Instant::now()
            .checked_add(Duration::from_millis(50))
            .ok_or("barrier race deadline overflow")?,
        notified,
    )
    .await;
    check!(outcome.is_ok(), "settle between sample and registration was lost");
    check_eq!(accepted.load(Ordering::Acquire), 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_settle_after_registration_releases_the_waiter_on_the_next_poll() -> TestResult {
    let barrier = AccountBarrier::new();
    barrier.accepted();
    let start = Instant::now();
    let waiting = barrier
        .wait(
            start
                .checked_add(Duration::from_secs(60))
                .ok_or("barrier deadline overflow")?,
        );
    tokio::pin!(waiting);
    // First poll registers the notification and samples one accepted delivery.
    check!(futures_util::poll!(waiting.as_mut()).is_pending());
    // Settle lands after registration: the wake must be retained.
    barrier.settle();
    // The next poll completes immediately, far before the 60s deadline.
    check!(futures_util::poll!(waiting.as_mut()).is_ready());
    check_eq!(Instant::now().duration_since(start), Duration::ZERO);
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_account_barrier_wait_settles_promptly_when_settle_races_its_sample() -> TestResult {
    const TRIALS: usize = 240;
    const DEADLINE: Duration = Duration::from_millis(80);
    const PROMPT: Duration = Duration::from_millis(40);
    for trial in 0..TRIALS {
        let barrier = Arc::new(AccountBarrier::new());
        barrier.accepted();
        let started = Instant::now();
        let deadline = started
            .checked_add(DEADLINE)
            .ok_or("barrier race deadline overflow")?;
        let waiter_barrier = Arc::clone(&barrier);
        let waiter = tokio::spawn(async move {
            let outcome = waiter_barrier.wait(deadline).await;
            Trial {
                outcome,
                elapsed: started.elapsed(),
            }
        });
        let settler_barrier = Arc::clone(&barrier);
        let settler = tokio::spawn(async move {
            for _ in 0..(trial & 7) {
                tokio::task::yield_now().await;
            }
            settler_barrier.settle();
        });
        let (trial_result, settler_join) = tokio::join!(waiter, settler);
        let trial_result = trial_result.map_err(|error| error.to_string())?;
        settler_join.map_err(|error| error.to_string())?;
        check!(
            trial_result.outcome.is_ok(),
            "trial {trial} lost the settle wake: {:?}",
            trial_result.outcome
        );
        check!(
            trial_result.elapsed < PROMPT,
            "trial {trial} burned {:?} of its {:?} deadline",
            trial_result.elapsed,
            DEADLINE
        );
    }
    Ok(())
}