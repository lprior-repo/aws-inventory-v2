use std::{
    collections::HashMap,
    sync::{Arc, Mutex, atomic::Ordering},
    time::Duration,
};

use futures_util::FutureExt;
use inventory_engine::inventory::StoreError;
use tokio::{
    sync::{Semaphore, mpsc, oneshot},
    time::Instant,
};
use tokio_util::sync::CancellationToken;

use super::{Lane, Queued};
use crate::{
    WriterOptions,
    producer::{Command, Shared},
    stats::Counters,
};

fn make_shared() -> Result<Shared, Box<dyn std::error::Error>> {
    let configured = WriterOptions::default().checked()?;
    Ok(Shared {
        options: configured,
        bytes: Arc::new(Semaphore::new(configured.max_pending_bytes)),
        closing: CancellationToken::new(),
        counters: Arc::new(Counters::default()),
        account_barriers: Mutex::new(HashMap::new()),
    })
}

type TestResult = Result<(), Box<dyn std::error::Error>>;
const CLOSED: &str = "group writer is not accepting work";

fn deadline() -> Result<Instant, Box<dyn std::error::Error>> {
    Instant::now()
        .checked_add(Duration::from_secs(5))
        .ok_or_else(|| "deadline overflow".into())
}

fn barrier_command() -> Command {
    let (sender, _receiver) = oneshot::channel();
    Command::Barrier(sender)
}

fn run_case(case: impl std::future::Future<Output = TestResult>) -> TestResult {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()?
        .block_on(case)
}

#[test]
fn closed_receiver_rejects_both_reservation_paths() -> TestResult {
    run_case(async {
        let shared = make_shared()?;
        let (sender, receiver) = mpsc::channel(1);
        let lane = Lane::new(sender);
        drop(receiver);
        assert!(matches!(
            lane.reserve(&shared, deadline()?).now_or_never(),
            Some(Err(StoreError::Invalid(CLOSED)))
        ));
        assert!(matches!(lane.try_slot(), Err(StoreError::Invalid(CLOSED))));
        assert_eq!(lane.slots.available_permits(), 1);
        assert_eq!(lane.queued(), 0);
        Ok(())
    })
}

#[test]
fn full_lane_times_out_only_at_deadline_and_recovers_capacity() -> TestResult {
    run_case(async {
        let shared = make_shared()?;
        let (sender, _receiver) = mpsc::channel(1);
        let lane = Lane::new(sender);
        let end = deadline()?;
        let held = lane
            .reserve(&shared, end)
            .now_or_never()
            .ok_or("initial reservation pending")??;
        let mut waiting = Box::pin(lane.reserve(&shared, end));
        assert!(futures_util::poll!(waiting.as_mut()).is_pending());
        tokio::time::advance(Duration::from_millis(4999)).await;
        assert!(futures_util::poll!(waiting.as_mut()).is_pending());
        let outcome = tokio::time::timeout(Duration::from_secs(1), waiting).await?;
        assert_eq!(Instant::now(), end);
        assert!(matches!(
            outcome,
            Err(StoreError::Invalid(
                "group writer admission deadline exceeded; page was not enqueued"
            ))
        ));
        assert_eq!(lane.slots.available_permits(), 0);
        drop(held);
        assert_eq!(lane.slots.available_permits(), 1);
        Ok(())
    })
}

#[test]
fn unsent_channel_permit_counts_until_released() -> TestResult {
    let (sender, _receiver) = mpsc::channel(1);
    let lane = Lane::new(sender);
    let first = lane.try_slot()?;
    assert_eq!(lane.queued(), 1);
    assert!(matches!(
        lane.try_slot(),
        Err(StoreError::Invalid(
            "writer lane reservation invariant failed; work was not enqueued"
        ))
    ));
    drop(first);
    assert_eq!(lane.queued(), 0);
    drop(lane.try_slot()?);
    assert_eq!(lane.queued(), 0);
    Ok(())
}

#[test]
fn dequeue_frees_channel_but_only_consuming_or_dropping_releases_admission() -> TestResult {
    run_case(async {
        let shared = make_shared()?;
        let (sender, mut receiver) = mpsc::channel(2);
        let lane = Lane::new(sender);
        let progress = lane.progress_handle();
        assert_eq!(progress.generation.load(Ordering::Acquire), 0);
        for (queued, remaining) in [(1, 1), (2, 0)] {
            let slot = lane
                .reserve(&shared, deadline()?)
                .now_or_never()
                .ok_or("free slot pending")??;
            let item = Queued::new(barrier_command(), slot, Arc::clone(&progress));
            lane.try_slot()?.send(item);
            assert_eq!(lane.queued(), queued);
            assert_eq!(lane.slots.available_permits(), remaining);
            assert_eq!(progress.generation.load(Ordering::Acquire), 0);
        }
        let first = receiver.try_recv()?;
        assert_eq!(lane.queued(), 1);
        let second = receiver.try_recv()?;
        assert_eq!(lane.queued(), 0);
        assert_eq!(lane.slots.available_permits(), 0);
        assert_eq!(progress.generation.load(Ordering::Acquire), 0);
        drop(first);
        assert_eq!(progress.generation.load(Ordering::Acquire), 1);
        assert_eq!(lane.slots.available_permits(), 1);
        let command = second.into_command();
        assert_eq!(progress.generation.load(Ordering::Acquire), 2);
        assert_eq!(lane.slots.available_permits(), 2);
        assert!(matches!(command, Command::Barrier(_)));
        Ok(())
    })
}

#[test]
fn cancellation_wins_over_a_simultaneously_released_slot() -> TestResult {
    run_case(async {
        let shared = make_shared()?;
        let (sender, _receiver) = mpsc::channel(1);
        let lane = Lane::new(sender);
        let held = lane
            .reserve(&shared, deadline()?)
            .now_or_never()
            .ok_or("initial reservation pending")??;
        let mut waiting = Box::pin(lane.reserve(&shared, deadline()?));
        assert!(futures_util::poll!(waiting.as_mut()).is_pending());
        drop(held);
        shared.closing.cancel();
        assert!(matches!(
            waiting.now_or_never(),
            Some(Err(StoreError::Invalid(CLOSED)))
        ));
        assert_eq!(lane.slots.available_permits(), 1);
        assert_eq!(lane.queued(), 0);
        Ok(())
    })
}
