//! Admission deadlines on a paused tokio clock.
//!
//! The lane's stall deadline and the account barrier's settle deadline are the
//! two places this crate makes decisions from tokio time. These tests start the
//! runtime paused, so every expiry lands at an exact virtual instant and no test
//! waits on the wall clock or a database.
use std::{collections::HashMap, sync::Arc, time::Duration};

use tokio::{
    sync::{Semaphore, mpsc, oneshot},
    time::Instant,
};
use tokio_util::sync::CancellationToken;

use super::{TestResult, options};
use crate::{
    WriterOptions,
    admission::{Lane, Queued},
    error,
    producer::{AccountBarrier, Command, Shared},
    stats::Counters,
};

const STALL: Duration = Duration::from_secs(10);
const DEADLINE: Duration = Duration::from_secs(5);

fn shared(stall: Duration) -> TestResult<Shared> {
    let configured = WriterOptions {
        enqueue_timeout_ms: u64::try_from(stall.as_millis())?,
        ..options(1)
    }
    .checked()?;
    Ok(Shared {
        options: configured,
        bytes: Arc::new(Semaphore::new(configured.max_pending_bytes)),
        closing: CancellationToken::new(),
        counters: Arc::new(Counters::default()),
        account_barriers: std::sync::Mutex::new(HashMap::new()),
    })
}

fn after(start: Instant, offset: Duration) -> TestResult<Instant> {
    Ok(start
        .checked_add(offset)
        .ok_or("virtual deadline overflow")?)
}

/// Occupies one lane slot the way an enqueued command does, until dropped.
async fn hold(lane: &Lane, shared: &Shared, deadline: Instant) -> TestResult<Queued> {
    let slot = lane.reserve(shared, deadline).await?;
    let (barrier, _unused) = oneshot::channel();
    Ok(Queued::new(
        Command::Barrier(barrier),
        slot,
        lane.progress_handle(),
    ))
}

fn same_error(
    found: &inventory_engine::inventory::StoreError,
    expected: &inventory_engine::inventory::StoreError,
) -> bool {
    found.to_string() == expected.to_string()
}

#[tokio::test(start_paused = true)]
async fn a_stalled_lane_rejects_exactly_at_the_caller_deadline() -> TestResult {
    let shared = shared(STALL)?;
    let (sender, _receiver) = mpsc::channel(1);
    let lane = Lane::new(sender);
    let start = Instant::now();
    let deadline = after(start, DEADLINE)?;
    let _held = hold(&lane, &shared, deadline).await?;

    let waiting = lane.reserve(&shared, deadline);
    tokio::pin!(waiting);
    check!(futures_util::poll!(waiting.as_mut()).is_pending());
    tokio::time::advance(DEADLINE.saturating_sub(Duration::from_millis(1))).await;
    check!(futures_util::poll!(waiting.as_mut()).is_pending());

    match waiting.await {
        Ok(_slot) => Err("a lane with no free slot admitted work".into()),
        Err(failure) => {
            check!(same_error(&failure, &error::admission_timeout()));
            check_eq!(Instant::now().duration_since(start), DEADLINE);
            Ok(())
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_freed_slot_admits_the_waiter_at_the_instant_it_frees() -> TestResult {
    let shared = shared(STALL)?;
    let (sender, _receiver) = mpsc::channel(1);
    let lane = Lane::new(sender);
    let start = Instant::now();
    let deadline = after(start, DEADLINE)?;
    let held = hold(&lane, &shared, deadline).await?;

    let waiting = lane.reserve(&shared, deadline);
    tokio::pin!(waiting);
    check!(futures_util::poll!(waiting.as_mut()).is_pending());
    tokio::time::advance(Duration::from_secs(2)).await;
    drop(held);

    let _slot = waiting.await?;
    check_eq!(Instant::now().duration_since(start), Duration::from_secs(2));
    check_eq!(lane.queued(), 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn lane_progress_moves_a_waiters_stall_deadline_past_the_caller_deadline() -> TestResult {
    let shared = shared(STALL)?;
    let (sender, _receiver) = mpsc::channel(2);
    let lane = Lane::new(sender);
    let start = Instant::now();
    let deadline = after(start, DEADLINE)?;
    let first = hold(&lane, &shared, deadline).await?;
    let _second = hold(&lane, &shared, deadline).await?;

    let earlier = lane.reserve(&shared, deadline);
    let later = lane.reserve(&shared, deadline);
    tokio::pin!(earlier);
    tokio::pin!(later);
    check!(futures_util::poll!(earlier.as_mut()).is_pending());
    check!(futures_util::poll!(later.as_mut()).is_pending());

    let progress_at = Duration::from_secs(4);
    tokio::time::advance(progress_at).await;
    drop(first);
    let std::task::Poll::Ready(admitted) = futures_util::poll!(earlier.as_mut()) else {
        return Err("the earlier waiter was not admitted when a slot freed".into());
    };
    let _earlier_slot = admitted?;
    check!(futures_util::poll!(later.as_mut()).is_pending());

    let extended = progress_at.saturating_add(STALL);
    tokio::time::advance(
        extended
            .saturating_sub(progress_at)
            .saturating_sub(Duration::from_millis(1)),
    )
    .await;
    check!(futures_util::poll!(later.as_mut()).is_pending());
    match later.await {
        Ok(_slot) => Err("a lane with no free slot admitted the later waiter".into()),
        Err(failure) => {
            check!(same_error(&failure, &error::admission_timeout()));
            check_eq!(Instant::now().duration_since(start), extended);
            Ok(())
        }
    }
}

#[tokio::test(start_paused = true)]
async fn closing_the_writer_releases_a_waiter_without_waiting_for_its_deadline() -> TestResult {
    let shared = shared(STALL)?;
    let (sender, _receiver) = mpsc::channel(1);
    let lane = Lane::new(sender);
    let start = Instant::now();
    let deadline = after(start, DEADLINE)?;
    let _held = hold(&lane, &shared, deadline).await?;

    let waiting = lane.reserve(&shared, deadline);
    tokio::pin!(waiting);
    check!(futures_util::poll!(waiting.as_mut()).is_pending());
    tokio::time::advance(Duration::from_secs(1)).await;
    shared.closing.cancel();

    match waiting.await {
        Ok(_slot) => Err("a closing writer admitted work".into()),
        Err(failure) => {
            check!(same_error(&failure, &error::closed()));
            check_eq!(Instant::now().duration_since(start), Duration::from_secs(1));
            Ok(())
        }
    }
}

#[tokio::test(start_paused = true)]
async fn an_account_barrier_settles_when_its_work_settles_and_not_before() -> TestResult {
    let barrier = AccountBarrier::new();
    barrier.accepted();
    let start = Instant::now();
    let waiting = barrier.wait(after(start, DEADLINE)?);
    tokio::pin!(waiting);
    check!(futures_util::poll!(waiting.as_mut()).is_pending());
    tokio::time::advance(Duration::from_secs(3)).await;
    check!(futures_util::poll!(waiting.as_mut()).is_pending());
    barrier.settle();

    waiting.await?;
    check_eq!(Instant::now().duration_since(start), Duration::from_secs(3));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn an_unsettled_account_barrier_reports_unknown_outcome_at_its_deadline() -> TestResult {
    let barrier = AccountBarrier::new();
    barrier.accepted();
    let start = Instant::now();

    match barrier.wait(after(start, DEADLINE)?).await {
        Ok(()) => Err("an account barrier with pending work reported settled".into()),
        Err(failure) => {
            check!(same_error(&failure, &error::unknown()));
            check_eq!(Instant::now().duration_since(start), DEADLINE);
            Ok(())
        }
    }
}
