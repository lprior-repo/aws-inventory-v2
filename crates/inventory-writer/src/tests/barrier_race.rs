#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use std::{
    sync::Arc,
    sync::atomic::{AtomicUsize, Ordering},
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

    let notified = notify.notified();

    check!(
        accepted.load(Ordering::Acquire) != 0,
        "sample saw no pending work"
    );

    accepted.fetch_sub(1, Ordering::AcqRel);
    notify.notify_waiters();

    let outcome = timeout_at(
        Instant::now()
            .checked_add(Duration::from_millis(50))
            .ok_or("barrier race deadline overflow")?,
        notified,
    )
    .await;
    check!(
        outcome.is_ok(),
        "settle between sample and registration was lost"
    );
    check_eq!(accepted.load(Ordering::Acquire), 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_settle_after_registration_releases_the_waiter_on_the_next_poll() -> TestResult {
    let barrier = AccountBarrier::new();
    barrier.accepted();
    let start = Instant::now();
    let waiting = barrier.wait(
        start
            .checked_add(Duration::from_secs(60))
            .ok_or("barrier deadline overflow")?,
    );
    tokio::pin!(waiting);

    check!(futures_util::poll!(waiting.as_mut()).is_pending());

    barrier.settle();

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
        let owned_trial_result = trial_result.map_err(|error| error.to_string())?;
        settler_join.map_err(|error| error.to_string())?;
        check!(
            owned_trial_result.outcome.is_ok(),
            "trial {trial} lost the settle wake: {:?}",
            owned_trial_result.outcome
        );
        check!(
            owned_trial_result.elapsed < PROMPT,
            "trial {trial} burned {:?} of its {:?} deadline",
            owned_trial_result.elapsed,
            DEADLINE
        );
    }
    Ok(())
}
