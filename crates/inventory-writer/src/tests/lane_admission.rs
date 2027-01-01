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

fn padded(mut page: BatchCommit) -> BatchCommit {
    page.page.next_token = Some(vec![7; 700]);
    page
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn a_full_lane_cannot_reserve_bytes_needed_by_an_idle_lane() -> TestResult {
    let mut busy = items(3).await?.into_iter().map(padded);
    let first = busy.next().ok_or("first page missing")?;
    let second = busy.next().ok_or("second page missing")?;
    let third = busy.next().ok_or("third page missing")?;
    let retained = first
        .payload_bytes()?
        .checked_add(second.payload_bytes()?)
        .ok_or("byte overflow")?;
    let capacity = retained
        .checked_add(third.payload_bytes()?)
        .ok_or("byte overflow")?;
    let idle = padded(support::page(
        support::leases("123456789013", 1)
            .await?
            .pop()
            .ok_or("idle lease missing")?,
        4,
    ));
    check!(idle.payload_bytes()? <= third.payload_bytes()?);
    tokio::time::pause();
    let (owner, backend) = actor(
        Mode::BlockSequence(1),
        0,
        WriterOptions {
            lanes: 2,
            queue_pages_per_lane: 1,
            max_batch_pages: 1,
            max_batch_bytes: 1_024,
            max_pending_bytes: u64::try_from(capacity)?,
            flush_interval_us: 0,
            ..WriterOptions::default()
        },
    )?;
    let resolved_first = owner.producer.enqueue(first).await?;
    backend.started(1).await?;
    let resolved_second = owner.producer.enqueue(second).await?;
    {
        let waiting = owner.producer.enqueue(third);
        tokio::pin!(waiting);
        check!(futures_util::poll!(waiting.as_mut()).is_pending());
        let idle_ack = tokio::time::timeout(Duration::from_millis(10), async {
            owner.producer.enqueue(idle).await?.wait().await
        })
        .await??;
        check_eq!(idle_ack.0.stats.resources_inserted, 4);
        check_eq!(backend.durable()?, vec![4]);
        check_eq!(backend.active(), 1);
        check_eq!(
            owner.producer.statistics().payload_bytes_reserved,
            u64::try_from(retained)?
        );
    }
    backend.release(1);
    check_eq!(
        acknowledged(vec![resolved_first, resolved_second]).await?,
        vec![1, 2]
    );
    let stats = owner.drain(GRACE).await?;
    check_eq!(stats.accepted_pages, 3);
    check_eq!(stats.committed_pages, 3);
    check_eq!(stats.payload_bytes_reserved, 0);
    check_eq!(stats.queued_commands, 0);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn drain_does_not_wait_for_an_unpolled_unaccepted_byte_waiter() -> TestResult {
    let mut pages = items(2).await?.into_iter().map(padded);
    let first = pages.next().ok_or("first page missing")?;
    let second = pages.next().ok_or("second page missing")?;
    tokio::time::pause();
    let (owner, backend) = actor(
        Mode::Success,
        0,
        WriterOptions {
            queue_pages_per_lane: 1,
            max_batch_pages: 1,
            max_batch_bytes: 1_024,
            max_pending_bytes: 1_024,
            ..WriterOptions::default()
        },
    )?;
    let producer = owner.producer.clone();
    let accepted = producer.enqueue(first).await?;
    backend.started(1).await?;
    let unaccepted = producer.enqueue(second);
    tokio::pin!(unaccepted);
    check!(futures_util::poll!(unaccepted.as_mut()).is_pending());
    backend.release(1);
    accepted.wait().await?;
    let report = owner.drain(Duration::from_millis(10)).await?;
    check_eq!((report.accepted_pages, report.committed_pages), (1, 1));
    check_eq!(report.queued_commands, 0);
    check!(unaccepted.await.is_err());
    check_eq!(producer.statistics().payload_bytes_reserved, 0);
    Ok(())
}
