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
    producer::{AccountBarrier, Command, Producer, Shared},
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

async fn hold(lane: &Lane, shared: &Shared, deadline: Instant) -> TestResult<Queued> {
    let slot = lane.reserve(shared, deadline).await?;
    let (barrier, _unused) = oneshot::channel();
    Ok(Queued::new(
        Command::Barrier(barrier),
        slot,
        lane.progress_handle(),
    ))
}

fn flush_producer() -> TestResult<(Producer, mpsc::Receiver<Queued>)> {
    let configured = WriterOptions {
        queue_pages_per_lane: 1,
        enqueue_timeout_ms: u64::try_from(STALL.as_millis())?,
        ..options(1)
    }
    .checked()?;
    let bytes = Arc::new(Semaphore::new(configured.max_pending_bytes));
    let shared = Arc::new(Shared {
        options: configured,
        bytes,
        closing: CancellationToken::new(),
        counters: Arc::new(Counters::default()),
        account_barriers: std::sync::Mutex::new(HashMap::new()),
    });
    let (sender, receiver) = mpsc::channel(shared.options.queue_pages);
    Ok((
        Producer {
            shared,
            lanes: Arc::from(vec![Lane::new(sender)]),
        },
        receiver,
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
async fn a_flush_outlives_its_deadline_while_its_lane_keeps_moving() -> TestResult {
    let shared = Arc::new(shared(STALL)?);
    let (sender, mut receiver) = mpsc::channel(3);
    let lane = Lane::new(sender);
    let start = Instant::now();
    let first = hold(&lane, &shared, after(start, STALL)?).await?;
    let second = hold(&lane, &shared, after(start, STALL)?).await?;
    let producer = crate::producer::Producer {
        shared,
        lanes: Arc::from([lane]),
    };

    let flush = producer.flush_lane(0);
    tokio::pin!(flush);
    check!(futures_util::poll!(flush.as_mut()).is_pending());
    tokio::time::advance(Duration::from_secs(9)).await;
    drop(first);
    check!(futures_util::poll!(flush.as_mut()).is_pending());
    tokio::time::advance(Duration::from_secs(9)).await;
    drop(second);
    check!(futures_util::poll!(flush.as_mut()).is_pending());

    let queued = receiver.try_recv()?;
    let Command::Barrier(acknowledge) = queued.into_command() else {
        return Err("the flush did not enqueue a barrier".into());
    };
    acknowledge
        .send(())
        .map_err(|()| "the flush stopped waiting while its lane was moving")?;
    flush.await?;
    check_eq!(
        Instant::now().duration_since(start),
        Duration::from_secs(18)
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_flush_on_a_stalled_lane_reports_an_unknown_outcome() -> TestResult {
    let shared = Arc::new(shared(STALL)?);
    let (sender, _receiver) = mpsc::channel(1);
    let producer = crate::producer::Producer {
        shared,
        lanes: Arc::from([Lane::new(sender)]),
    };
    let start = Instant::now();

    match producer.flush_lane(0).await {
        Ok(()) => Err("a flush with no acknowledgement reported success".into()),
        Err(failure) => {
            check!(same_error(&failure, &error::unknown()));
            check_eq!(Instant::now().duration_since(start), STALL);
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

#[tokio::test(start_paused = true)]
async fn a_late_barrier_reply_is_not_killed_by_the_admission_deadline() -> TestResult {
    let (producer, mut receiver) = flush_producer()?;
    let start = Instant::now();
    let lane = producer.lanes.first().ok_or("missing writer lane")?;
    let held = hold(lane, &producer.shared, after(start, STALL)?).await?;
    let flush = producer.flush_lane(0);
    tokio::pin!(flush);
    check!(futures_util::poll!(flush.as_mut()).is_pending());
    let admission_at = Duration::from_secs(4);
    tokio::time::advance(admission_at).await;
    drop(held);
    check!(futures_util::poll!(flush.as_mut()).is_pending());
    let queued = receiver.try_recv().map_err(|_| "the flush barrier was not enqueued")?;
    let Command::Barrier(reply) = queued.into_command() else {
        return Err("the enqueued command was not a barrier".into());
    };
    let reply_at = admission_at.saturating_add(Duration::from_secs(8));
    tokio::time::advance(reply_at.saturating_sub(admission_at)).await;
    check!(futures_util::poll!(flush.as_mut()).is_pending());
    reply.send(()).map_err(|_| "the flush waiter was no longer waiting for the barrier")?;
    flush.await?;
    check_eq!(Instant::now().duration_since(start), reply_at);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn an_unanswered_barrier_reports_unknown_at_its_own_deadline() -> TestResult {
    let (producer, _receiver) = flush_producer()?;
    let start = Instant::now();
    let flush = producer.flush_lane(0);
    tokio::pin!(flush);
    check!(futures_util::poll!(flush.as_mut()).is_pending());
    tokio::time::advance(STALL.saturating_sub(Duration::from_millis(1))).await;
    check!(futures_util::poll!(flush.as_mut()).is_pending());
    match flush.await {
        Ok(()) => Err("an unanswered lane barrier reported success".into()),
        Err(failure) => {
            check!(same_error(&failure, &error::unknown()));
            check_eq!(Instant::now().duration_since(start), STALL);
            Ok(())
        }
    }
}
