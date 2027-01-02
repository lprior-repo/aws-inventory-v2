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

use super::*;
use inventory_core::inventory::ScopeOutcome;
use inventory_core::inventory::page_charge::PageChargeError;
use inventory_engine::inventory::PageAdmissionError;
use inventory_engine::inventory::{BatchCounts, ScopeFinish, StoreError, WorkCommit};

fn finish(item: BatchCommit) -> ScopeFinish {
    ScopeFinish {
        lease: item.page.lease,
        outcome: ScopeOutcome::Inaccessible,
        observed_at_ms: item.page.observed_at_ms,
        detail: Some("AccessDenied".into()),
        carry_forward: None,
    }
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn mixed_work_has_one_durable_batch_ordered_typed_acks_and_separate_counters() -> TestResult {
    let mut inputs = items(4).await?.into_iter();
    let (owner, backend) = actor(Mode::Success, 0, options(4))?;
    let producer = owner.producer.clone();
    let first = producer
        .enqueue(inputs.next().ok_or("page absent")?)
        .await?;
    let second = producer
        .enqueue_finish(finish(inputs.next().ok_or("finish absent")?))
        .await?;
    let third = producer
        .enqueue_finish(finish(inputs.next().ok_or("finish absent")?))
        .await?;
    let fourth = producer
        .enqueue(inputs.next().ok_or("page absent")?)
        .await?;
    backend.started(1).await?;
    let waiting = async {
        Ok::<_, Box<dyn std::error::Error>>((
            first.wait().await?,
            second.wait().await?,
            third.wait().await?,
            fourth.wait().await?,
        ))
    };
    tokio::pin!(waiting);
    check!(futures_util::poll!(waiting.as_mut()).is_pending());
    check!(backend.durable()?.is_empty());
    backend.release(1);
    let (resolved_first, resolved_second, resolved_third, resolved_fourth) = waiting.await?;
    check_eq!(
        [
            resolved_first.0.stats.resources_inserted,
            resolved_second.resources_inserted,
            resolved_third.resources_inserted,
            resolved_fourth.0.stats.resources_inserted
        ],
        [1, 2, 3, 4]
    );
    check_eq!(
        backend.calls()?.first().ok_or("call absent")?.sequences,
        [1, 2, 3, 4]
    );
    let stats = owner.drain(GRACE).await?;
    check_eq!((stats.accepted_pages, stats.committed_pages), (2, 2));
    check_eq!((stats.accepted_finishes, stats.committed_finishes), (2, 2));
    check_eq!((stats.max_batch_pages, stats.max_batch_items), (2, 4));
    check_eq!(
        (
            stats.successful_batches,
            stats.barriers_completed,
            stats.payload_bytes_reserved
        ),
        (1, 0, 0)
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn page_and_finish_split_at_the_batch_byte_limit() -> TestResult {
    let mut inputs = items(2).await?.into_iter();
    let page = inputs.next().ok_or("page absent")?;
    let mut terminal = finish(inputs.next().ok_or("finish absent")?);
    terminal.detail = Some("x".repeat(1_024));
    let cap = u64::try_from(page.payload_bytes()?.max(terminal.payload_bytes()?))?;
    let (owner, backend) = actor(
        Mode::Success,
        2,
        WriterOptions {
            max_batch_bytes: cap,
            ..options(4)
        },
    )?;
    let resolved_page = owner.producer.enqueue(page).await?;
    let resolved_terminal = owner.producer.enqueue_finish(terminal).await?;
    check_eq!(resolved_page.wait().await?.0.stats.resources_inserted, 1);
    check_eq!(resolved_terminal.wait().await?.resources_inserted, 2);
    check_eq!(
        backend
            .calls()?
            .into_iter()
            .map(|call| call.sequences)
            .collect::<Vec<_>>(),
        [vec![1], vec![2]]
    );
    let stats = owner.drain(GRACE).await?;
    check_eq!(stats.max_batch_bytes, cap);
    check_eq!(
        (stats.successful_batches, stats.payload_bytes_reserved),
        (2, 0)
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn rejected_terminal_isolated_without_losing_valid_page_or_finish() -> TestResult {
    for mode in [Mode::Stale(2), Mode::Invalid(2)] {
        let mut inputs = items(3).await?.into_iter();
        let (owner, backend) = actor(mode, 4, options(3))?;
        let first = owner
            .producer
            .enqueue(inputs.next().ok_or("page absent")?)
            .await?;
        let rejected = owner
            .producer
            .enqueue_finish(finish(inputs.next().ok_or("finish absent")?))
            .await?;
        let last = owner
            .producer
            .enqueue_finish(finish(inputs.next().ok_or("finish absent")?))
            .await?;
        check_eq!(first.wait().await?.0.stats.resources_inserted, 1);
        check!(rejected.wait().await.is_err());
        check_eq!(last.wait().await?.resources_inserted, 3);
        check_eq!(backend.durable()?, [1, 3]);
        check_eq!(
            backend
                .calls()?
                .iter()
                .map(|call| call.sequences.clone())
                .collect::<Vec<_>>(),
            [vec![1, 2, 3], vec![1], vec![2], vec![3]]
        );
        let stats = owner.drain(GRACE).await?;
        check_eq!((stats.committed_pages, stats.rejected_pages), (1, 0));
        check_eq!(
            (
                stats.committed_finishes,
                stats.rejected_finishes,
                stats.ambiguous_finishes
            ),
            (1, 1, 0)
        );
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn ambiguous_terminal_batch_is_never_replayed_or_acknowledged_as_rejected() -> TestResult {
    let inputs = items(3).await?;
    let (owner, backend) = actor(Mode::Ambiguous, 4, options(3))?;
    let mut tickets = Vec::new();
    for item in inputs {
        tickets.push(owner.producer.enqueue_finish(finish(item)).await?);
    }
    for ticket in tickets {
        check!(matches!(ticket.wait().await, Err(StoreError::Postgres(_))));
    }
    check_eq!(backend.calls()?.len(), 1);
    check_eq!(backend.durable()?, [1, 2, 3]);
    let stats = owner.drain(GRACE).await?;
    check_eq!(
        (
            stats.ambiguous_finishes,
            stats.rejected_finishes,
            stats.committed_finishes
        ),
        (3, 0, 0)
    );
    check_eq!(
        (
            stats.fallback_batches,
            stats.accepted_pages,
            stats.payload_bytes_reserved
        ),
        (0, 0, 0)
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn wrong_ack_kind_closes_admission_and_is_ambiguous_for_every_input() -> TestResult {
    let mut inputs = items(2).await?.into_iter();
    let (owner, backend) = actor(Mode::WrongKind, 1, options(2))?;
    let page = owner
        .producer
        .enqueue(inputs.next().ok_or("page absent")?)
        .await?;
    let terminal = owner
        .producer
        .enqueue_finish(finish(inputs.next().ok_or("finish absent")?))
        .await?;
    check!(matches!(page.wait().await, Err(StoreError::Postgres(_))));
    check!(matches!(
        terminal.wait().await,
        Err(StoreError::Postgres(_))
    ));
    check_eq!(backend.calls()?.len(), 1);
    let Err(crate::WriterError::Shutdown {
        statistics,
        failed_workers: 1,
        ..
    }) = owner.drain(GRACE).await
    else {
        return Err("incorrect backend kind did not fail the worker".into());
    };
    check_eq!(
        (statistics.ambiguous_pages, statistics.ambiguous_finishes),
        (1, 1)
    );
    check_eq!(
        (statistics.committed_pages, statistics.committed_finishes),
        (0, 0)
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn canceled_terminal_receiver_retains_payload_until_the_owned_commit_finishes() -> TestResult
{
    let mut inputs = items(2).await?.into_iter();
    let mut first = finish(inputs.next().ok_or("finish absent")?);
    first.detail = Some("x".repeat(768));
    let bytes = first.payload_bytes()?;
    let mut next = finish(inputs.next().ok_or("finish absent")?);
    next.detail = Some("y".repeat(768));
    let (owner, backend) = actor(
        Mode::Success,
        0,
        WriterOptions {
            max_batch_bytes: 1_024,
            max_pending_bytes: 1_024,
            ..options(1)
        },
    )?;
    let ticket = owner.producer.enqueue_finish(first).await?;
    backend.started(1).await?;
    drop(ticket);
    {
        let waiting = owner.producer.enqueue_finish(next);
        tokio::pin!(waiting);
        check!(futures_util::poll!(waiting.as_mut()).is_pending());
        let reserved = owner.producer.statistics().payload_bytes_reserved;
        check!(reserved >= u64::try_from(bytes)?);
        check!(reserved <= 1_024);
    }
    check_eq!(
        owner.producer.statistics().payload_bytes_reserved,
        u64::try_from(bytes)?
    );
    backend.release(1);
    owner.producer.flush_lane(0).await?;
    let stats = owner.drain(GRACE).await?;
    check_eq!((stats.accepted_finishes, stats.committed_finishes), (1, 1));
    check_eq!(
        (
            stats.acknowledgement_receivers_dropped,
            stats.payload_bytes_reserved
        ),
        (1, 0)
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn terminal_utf8_detail_and_item_count_bounds_are_atomic_before_admission() -> TestResult {
    let mut inputs = items(2).await?.into_iter();
    let (owner, backend) = actor(Mode::Success, 1, options(1))?;
    let mut invalid = finish(inputs.next().ok_or("finish absent")?);
    invalid.detail = Some("é".repeat(513));
    check!(matches!(
        owner.producer.enqueue_finish(invalid).await,
        Err(StoreError::Invalid(_))
    ));
    check!(backend.calls()?.is_empty());
    let mut valid = finish(inputs.next().ok_or("finish absent")?);
    let base = valid
        .payload_bytes()?
        .checked_sub(valid.detail.as_ref().ok_or("detail absent")?.len())
        .ok_or("base underflow")?;
    valid.detail = Some("é".repeat(512));
    check_eq!(
        valid.payload_bytes()?,
        base.checked_add(1_024).ok_or("size overflow")?
    );
    let item = WorkCommit::Finish(valid);
    let mut half = BatchCounts::default();
    for _ in 0..128 {
        half.try_add_work(&item)?;
    }
    let mut counts = half;
    counts.try_merge(&half)?;
    check_eq!(counts.items(), 256);
    let before = counts;
    let mut extra = BatchCounts::default();
    extra.try_add_work(&item)?;
    check!(matches!(
        counts.try_merge(&extra),
        Err(StoreError::PageAdmission(PageAdmissionError::Charge(
            PageChargeError::PayloadLimit
        )))
    ));
    check_eq!(counts, before);
    let WorkCommit::Finish(finish_valid) = item else {
        return Err("fixture kind changed".into());
    };
    owner
        .producer
        .enqueue_finish(finish_valid)
        .await?
        .wait()
        .await?;
    let stats = owner.drain(GRACE).await?;
    check_eq!((stats.accepted_finishes, stats.accepted_pages), (1, 0));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn forced_shutdown_settles_terminal_obligations_and_releases_every_permit() -> TestResult {
    let inputs = items(2).await?;
    tokio::time::pause();
    let (owner, backend) = actor(Mode::Success, 0, options(1))?;
    let mut tickets = Vec::new();
    for item in inputs {
        tickets.push(owner.producer.enqueue_finish(finish(item)).await?);
    }
    backend.started(1).await?;
    let Err(crate::WriterError::Shutdown {
        deadline_exceeded: true,
        statistics,
        ..
    }) = owner.drain(Duration::from_millis(10)).await
    else {
        return Err("terminal drain did not report bounded timeout".into());
    };
    check_eq!(
        (statistics.aborted_finishes, statistics.ambiguous_finishes),
        (2, 2)
    );
    check_eq!(
        (statistics.aborted_pages, statistics.payload_bytes_reserved),
        (0, 0)
    );
    check_eq!(backend.active(), 0);
    for ticket in tickets {
        check!(matches!(ticket.wait().await, Err(StoreError::Postgres(_))));
    }
    Ok(())
}
