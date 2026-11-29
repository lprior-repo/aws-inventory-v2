use super::*;
use inventory_core::inventory::AccountId;
use inventory_engine::inventory::StoreError;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn flush_timer_is_measured_from_first_page_and_remains_bounded() -> TestResult {
    let page = items(1).await?.pop().ok_or("missing page")?;
    tokio::time::pause();
    let configured = WriterOptions {
        flush_interval_us: 1_000,
        ..options(32)
    };
    let (owner, backend) = actor(Mode::Success, 1, configured)?;
    let ticket = owner.producer.enqueue(page).await?;
    tokio::task::yield_now().await;
    assert!(backend.calls()?.is_empty());
    tokio::time::advance(Duration::from_micros(999)).await;
    tokio::task::yield_now().await;
    assert!(backend.calls()?.is_empty());
    tokio::time::advance(Duration::from_micros(1)).await;
    backend.started(1).await?;
    ticket.wait().await?;
    owner.drain(GRACE).await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn admission_timeout_proves_page_was_not_enqueued() -> TestResult {
    let mut pages = items(3).await?.into_iter();
    tokio::time::pause();
    let configured = WriterOptions {
        queue_pages_per_lane: 1,
        enqueue_timeout_ms: 10,
        ..options(1)
    };
    let (owner, backend) = actor(Mode::Success, 0, configured)?;
    let first = owner
        .producer
        .enqueue(pages.next().ok_or("missing page")?)
        .await?;
    backend.started(1).await?;
    let second = owner
        .producer
        .enqueue(pages.next().ok_or("missing page")?)
        .await?;
    let result = owner
        .producer
        .enqueue(pages.next().ok_or("missing page")?)
        .await;
    assert!(matches!(
        result,
        Err(StoreError::Invalid(message)) if message.ends_with("page was not enqueued")
    ));
    backend.release(2);
    assert_eq!(acknowledged(vec![first, second]).await?, vec![1, 2]);
    let stats = owner.drain(GRACE).await?;
    assert_eq!(stats.accepted_pages, 2);
    assert_eq!(stats.ambiguous_pages, 0);
    assert_eq!(stats.payload_bytes_reserved, 0);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn close_drains_accepted_pages_and_barrier_but_rejects_new_admission() -> TestResult {
    let mut pages = items(3).await?.into_iter();
    let (owner, backend) = actor(Mode::Success, 0, options(1))?;
    let producer = owner.producer.clone();
    let one = producer
        .enqueue(pages.next().ok_or("missing page")?)
        .await?;
    backend.started(1).await?;
    let two = producer
        .enqueue(pages.next().ok_or("missing page")?)
        .await?;
    let barrier = producer.flush_lane(0);
    tokio::pin!(barrier);
    assert!(futures_util::poll!(barrier.as_mut()).is_pending());
    producer.close();
    assert!(
        producer
            .enqueue(pages.next().ok_or("missing page")?)
            .await
            .is_err()
    );
    let drain = owner.drain(GRACE);
    tokio::pin!(drain);
    assert!(futures_util::poll!(drain.as_mut()).is_pending());
    backend.release(2);
    assert_eq!(acknowledged(vec![one, two]).await?, vec![1, 2]);
    barrier.await?;
    let stats = drain.await?;
    assert_eq!(stats.barriers_completed, 1);
    assert_eq!(stats.payload_bytes_reserved, 0);
    assert_eq!(backend.active(), 0);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn close_wakes_a_producer_waiting_for_lane_admission() -> TestResult {
    let mut pages = items(3).await?.into_iter();
    let (owner, backend) = actor(
        Mode::Success,
        0,
        WriterOptions {
            queue_pages_per_lane: 1,
            ..options(1)
        },
    )?;
    let producer = owner.producer.clone();
    let one = producer
        .enqueue(pages.next().ok_or("missing page")?)
        .await?;
    backend.started(1).await?;
    let two = producer
        .enqueue(pages.next().ok_or("missing page")?)
        .await?;
    let pending = producer.enqueue(pages.next().ok_or("missing page")?);
    tokio::pin!(pending);
    assert!(futures_util::poll!(pending.as_mut()).is_pending());
    producer.close();
    assert!(matches!(pending.await, Err(StoreError::Invalid(_))));
    backend.release(2);
    acknowledged(vec![one, two]).await?;
    let stats = owner.drain(GRACE).await?;
    assert_eq!(stats.accepted_pages, 2);
    assert_eq!(stats.payload_bytes_reserved, 0);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn forced_drain_aborts_joins_and_releases_all_retained_payload() -> TestResult {
    let pages = items(2).await?;
    tokio::time::pause();
    let (owner, backend) = actor(Mode::Success, 0, options(1))?;
    let producer = owner.producer.clone();
    let mut tickets = Vec::new();
    for page in pages {
        tickets.push(producer.enqueue(page).await?);
    }
    backend.started(1).await?;
    let result = owner.drain(Duration::from_millis(10)).await;
    let Err(crate::WriterError::Shutdown {
        deadline_exceeded,
        statistics,
        ..
    }) = result
    else {
        return Err("expected bounded drain failure".into());
    };
    assert!(deadline_exceeded);
    assert_eq!(statistics.aborted_pages, 2);
    assert_eq!(statistics.ambiguous_pages, 2);
    assert_eq!(statistics.payload_bytes_reserved, 0);
    assert_eq!(backend.active(), 0);
    for ticket in tickets {
        assert!(matches!(ticket.wait().await, Err(StoreError::Postgres(_))));
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cancelling_drain_aborts_owned_workers_instead_of_detaching_them() -> TestResult {
    let page = items(1).await?.pop().ok_or("missing page")?;
    let (owner, backend) = actor(Mode::Success, 0, options(1))?;
    let producer = owner.producer.clone();
    let ticket = producer.enqueue(page).await?;
    backend.started(1).await?;
    {
        let drain = owner.drain(GRACE);
        tokio::pin!(drain);
        assert!(futures_util::poll!(drain.as_mut()).is_pending());
    }
    assert!(matches!(ticket.wait().await, Err(StoreError::Postgres(_))));
    assert_eq!(backend.active(), 0);
    assert_eq!(producer.statistics().payload_bytes_reserved, 0);
    assert!(producer.shared.closing.is_cancelled());
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn dropped_owner_aborts_inflight_call_and_unblocks_ticket() -> TestResult {
    let page = items(1).await?.pop().ok_or("missing page")?;
    let (owner, backend) = actor(Mode::Success, 0, options(1))?;
    let ticket = owner.producer.enqueue(page).await?;
    backend.started(1).await?;
    drop(owner);
    assert!(matches!(ticket.wait().await, Err(StoreError::Postgres(_))));
    assert_eq!(backend.active(), 0);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn barrier_timeout_does_not_cancel_or_claim_rollback_of_inflight_commit() -> TestResult {
    let page = items(1).await?.pop().ok_or("missing page")?;
    tokio::time::pause();
    let configured = WriterOptions {
        enqueue_timeout_ms: 10,
        ..options(1)
    };
    let (owner, backend) = actor(Mode::Success, 0, configured)?;
    let ticket = owner.producer.enqueue(page).await?;
    backend.started(1).await?;
    assert!(matches!(
        owner.producer.flush_lane(0).await,
        Err(StoreError::Postgres(_))
    ));
    assert_eq!(backend.active(), 1);
    assert!(owner.producer.statistics().payload_bytes_reserved > 0);
    backend.release(1);
    ticket.wait().await?;
    assert_eq!(owner.drain(GRACE).await?.committed_pages, 1);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn account_shards_make_independent_progress_and_remain_stable() -> TestResult {
    let even = support::leases("123456789012", 1)
        .await?
        .pop()
        .ok_or("missing lease")?;
    let odd = support::leases("123456789013", 1)
        .await?
        .pop()
        .ok_or("missing lease")?;
    let (owner, backend) = actor(
        Mode::Success,
        0,
        WriterOptions {
            lanes: 2,
            ..options(1)
        },
    )?;
    assert_eq!(owner.producer.lane(&AccountId::parse("123456789012")?)?, 0);
    assert_eq!(owner.producer.lane(&AccountId::parse("123456789013")?)?, 1);
    let one = owner.producer.enqueue(support::page(even, 1)).await?;
    let two = owner.producer.enqueue(support::page(odd, 2)).await?;
    backend.started(2).await?;
    assert_eq!(backend.active(), 2);
    backend.release(2);
    assert_eq!(acknowledged(vec![one, two]).await?, vec![1, 2]);
    owner.drain(GRACE).await?;
    Ok(())
}

#[test]
fn starting_without_runtime_returns_error_without_spawning() -> TestResult {
    let backend = Controlled::new(Mode::Success, 0);
    let result = Owner::start(Arc::clone(&backend), options(1).checked()?);
    assert!(matches!(result, Err(crate::WriterError::Runtime)));
    assert!(backend.calls()?.is_empty());
    Ok(())
}
