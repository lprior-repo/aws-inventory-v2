use crate::WriterOptions;

mod admission_clock;
mod backend;
mod barrier_race;
mod capacity;
mod chain_lane;
mod chain_progress;
mod correctness;
mod lane_admission;
mod lifecycle;
#[path = "../tests/support/mod.rs"]
mod support;
mod terminals;

use crate::{owner::Owner, producer::CommitTicket};
use backend::Controlled;
pub(crate) use backend::Mode;
use inventory_engine::inventory::BatchCommit;
use std::{sync::Arc, time::Duration};
pub(crate) use support::TestResult;

pub(crate) fn options(pages: u16) -> WriterOptions {
    WriterOptions {
        lanes: 1,
        max_batch_pages: pages,
        flush_interval_us: 1_000_000,
        ..WriterOptions::default()
    }
}

pub(crate) fn actor(
    mode: Mode,
    permits: usize,
    options: WriterOptions,
) -> TestResult<(Owner, Arc<Controlled>)> {
    let backend = Controlled::new(mode, permits);
    let owner = Owner::start(Arc::clone(&backend), options.checked()?)?;
    Ok((owner, backend))
}

async fn items(count: usize) -> TestResult<Vec<BatchCommit>> {
    support::leases("123456789012", count)
        .await?
        .into_iter()
        .enumerate()
        .map(|(index, lease)| {
            Ok(support::page(
                lease,
                i64::try_from(index)?
                    .checked_add(1)
                    .ok_or("sequence overflow")?,
            ))
        })
        .collect()
}

async fn acknowledged(tickets: Vec<CommitTicket>) -> TestResult<Vec<u64>> {
    futures_util::future::join_all(tickets.into_iter().map(CommitTicket::wait))
        .await
        .into_iter()
        .map(|result| Ok(result?.0.stats.resources_inserted))
        .collect()
}

const GRACE: Duration = Duration::from_secs(3);

#[tokio::test]
async fn account_barrier_ignores_unrelated_pending_account_work() -> TestResult {
    use crate::producer::AccountBarrier;

    let healthy = AccountBarrier::new();
    let unrelated = AccountBarrier::new();
    healthy.accepted();
    unrelated.accepted();
    let waiting = healthy
        .wait(
            tokio::time::Instant::now()
                .checked_add(Duration::from_millis(50))
                .ok_or("healthy barrier deadline overflow")?,
        )
        .await;
    healthy.settle();
    healthy
        .wait(
            tokio::time::Instant::now()
                .checked_add(Duration::from_secs(1))
                .ok_or("healthy barrier deadline overflow")?,
        )
        .await?;
    if waiting.is_ok() {
        return Err("healthy account barrier settled without its own work".into());
    }
    unrelated.settle();
    let uncertain = AccountBarrier::new();
    uncertain.accepted();
    uncertain.uncertain();
    uncertain.settle();
    if uncertain
        .wait(
            tokio::time::Instant::now()
                .checked_add(Duration::from_secs(1))
                .ok_or("uncertain barrier deadline overflow")?,
        )
        .await
        .is_ok()
    {
        return Err("accepted uncertain work was reported as settled".into());
    }
    Ok(())
}

#[test]
fn options_reject_unbounded_queues_bytes_lanes_and_waits() {
    for options in [
        WriterOptions {
            lanes: 0,
            ..WriterOptions::default()
        },
        WriterOptions {
            lanes: 5,
            ..WriterOptions::default()
        },
        WriterOptions {
            queue_pages_per_lane: 0,
            ..WriterOptions::default()
        },
        WriterOptions {
            max_batch_pages: 257,
            ..WriterOptions::default()
        },
        WriterOptions {
            max_batch_bytes: 67_108_865,
            ..WriterOptions::default()
        },
        WriterOptions {
            max_pending_bytes: 1_024,
            ..WriterOptions::default()
        },
        WriterOptions {
            flush_interval_us: 1_000_001,
            ..WriterOptions::default()
        },
        WriterOptions {
            enqueue_timeout_ms: 0,
            ..WriterOptions::default()
        },
    ] {
        assert!(options.validate().is_err());
    }
}

#[test]
fn options_json_has_defaults_and_rejects_unknown_fields() -> Result<(), Box<dyn std::error::Error>>
{
    let defaults: WriterOptions = serde_json::from_str("{}")?;
    check_eq!(defaults.lanes, 2);
    check_eq!(defaults.max_batch_pages, 32);
    check_eq!(defaults.flush_interval_us, 5_000);
    check!(serde_json::from_str::<WriterOptions>("{\"unbounded\":true}").is_err());
    defaults.validate()?;
    Ok(())
}
