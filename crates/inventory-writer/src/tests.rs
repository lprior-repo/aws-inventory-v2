use crate::WriterOptions;

mod backend;
mod capacity;
mod correctness;
mod lane_admission;
mod lifecycle;
#[path = "../tests/support/mod.rs"]
mod support;
mod terminals;

use crate::{owner::Owner, producer::CommitTicket};
use backend::{Controlled, Mode};
use inventory_engine::inventory::BatchCommit;
use std::{sync::Arc, time::Duration};
use support::TestResult;

fn options(pages: u16) -> WriterOptions {
    WriterOptions {
        lanes: 1,
        max_batch_pages: pages,
        flush_interval_us: 1_000_000,
        ..WriterOptions::default()
    }
}

fn actor(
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
    assert_eq!(defaults.lanes, 2);
    assert_eq!(defaults.max_batch_pages, 32);
    assert_eq!(defaults.flush_interval_us, 1_000);
    assert!(serde_json::from_str::<WriterOptions>("{\"unbounded\":true}").is_err());
    defaults.validate()?;
    Ok(())
}

#[test]
fn deployment_profile_200_parses_and_preserves_bounded_admission() -> TestResult {
    let options: WriterOptions = serde_json::from_str(include_str!(
        "../../../deploy/fleet-writer-options-200.json"
    ))?;
    options.validate()?;
    assert_eq!(options.lanes, 2);
    assert_eq!(options.queue_pages_per_lane, 256);
    assert_eq!(options.max_batch_pages, 200);
    assert_eq!(options.max_batch_bytes, 67_108_864);
    assert_eq!(options.max_pending_bytes, 268_435_456);
    assert_eq!(options.flush_interval_us, 1_000);
    assert_eq!(options.enqueue_timeout_ms, 30_000);
    Ok(())
}
