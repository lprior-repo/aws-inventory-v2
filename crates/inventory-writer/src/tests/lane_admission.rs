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
    assert!(idle.payload_bytes()? <= third.payload_bytes()?);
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
    let first = owner.producer.enqueue(first).await?;
    backend.started(1).await?;
    let second = owner.producer.enqueue(second).await?;
    {
        let waiting = owner.producer.enqueue(third);
        tokio::pin!(waiting);
        assert!(futures_util::poll!(waiting.as_mut()).is_pending());
        let idle_ack = tokio::time::timeout(Duration::from_millis(10), async {
            owner.producer.enqueue(idle).await?.wait().await
        })
        .await??;
        assert_eq!(idle_ack.0.stats.resources_inserted, 4);
        assert_eq!(backend.durable()?, vec![4]);
        assert_eq!(backend.active(), 1);
        assert_eq!(
            owner.producer.statistics().payload_bytes_reserved,
            u64::try_from(retained)?
        );
    }
    backend.release(1);
    assert_eq!(acknowledged(vec![first, second]).await?, vec![1, 2]);
    let stats = owner.drain(GRACE).await?;
    assert_eq!(stats.accepted_pages, 3);
    assert_eq!(stats.committed_pages, 3);
    assert_eq!(stats.payload_bytes_reserved, 0);
    assert_eq!(stats.queued_commands, 0);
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
    assert!(futures_util::poll!(unaccepted.as_mut()).is_pending());
    backend.release(1);
    accepted.wait().await?;
    // Intentionally retain, but never poll, the waiting producer during drain.
    // A channel Permit held across the byte wait would keep recv() open here.
    let report = owner.drain(Duration::from_millis(10)).await?;
    assert_eq!((report.accepted_pages, report.committed_pages), (1, 1));
    assert_eq!(report.queued_commands, 0);
    assert!(unaccepted.await.is_err());
    assert_eq!(producer.statistics().payload_bytes_reserved, 0);
    Ok(())
}
