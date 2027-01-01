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
    check!(backend.calls()?.is_empty());
    tokio::time::advance(Duration::from_micros(999)).await;
    tokio::task::yield_now().await;
    check!(backend.calls()?.is_empty());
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
    check!(matches!(
        result,
        Err(StoreError::Invalid(message)) if message.ends_with("page was not enqueued")
    ));
    backend.release(2);
    check_eq!(acknowledged(vec![first, second]).await?, vec![1, 2]);
    let stats = owner.drain(GRACE).await?;
    check_eq!(stats.accepted_pages, 2);
    check_eq!(stats.ambiguous_pages, 0);
    check_eq!(stats.payload_bytes_reserved, 0);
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
    check!(futures_util::poll!(barrier.as_mut()).is_pending());
    producer.close();
    check!(
        producer
            .enqueue(pages.next().ok_or("missing page")?)
            .await
            .is_err()
    );
    let drain = owner.drain(GRACE);
    tokio::pin!(drain);
    check!(futures_util::poll!(drain.as_mut()).is_pending());
    backend.release(2);
    check_eq!(acknowledged(vec![one, two]).await?, vec![1, 2]);
    barrier.await?;
    let stats = drain.await?;
    check_eq!(stats.barriers_completed, 1);
    check_eq!(stats.payload_bytes_reserved, 0);
    check_eq!(backend.active(), 0);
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
    check!(futures_util::poll!(pending.as_mut()).is_pending());
    producer.close();
    check!(matches!(pending.await, Err(StoreError::Invalid(_))));
    backend.release(2);
    acknowledged(vec![one, two]).await?;
    let stats = owner.drain(GRACE).await?;
    check_eq!(stats.accepted_pages, 2);
    check_eq!(stats.payload_bytes_reserved, 0);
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
    check!(deadline_exceeded);
    check_eq!(statistics.aborted_pages, 2);
    check_eq!(statistics.ambiguous_pages, 2);
    check_eq!(statistics.payload_bytes_reserved, 0);
    check_eq!(backend.active(), 0);
    for ticket in tickets {
        check!(matches!(ticket.wait().await, Err(StoreError::Postgres(_))));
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
        check!(futures_util::poll!(drain.as_mut()).is_pending());
    }
    check!(matches!(ticket.wait().await, Err(StoreError::Postgres(_))));
    check_eq!(backend.active(), 0);
    check_eq!(producer.statistics().payload_bytes_reserved, 0);
    check!(producer.shared.closing.is_cancelled());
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
    check!(matches!(ticket.wait().await, Err(StoreError::Postgres(_))));
    check_eq!(backend.active(), 0);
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
    check!(matches!(
        owner.producer.flush_lane(0).await,
        Err(StoreError::Postgres(_))
    ));
    check_eq!(backend.active(), 1);
    check!(owner.producer.statistics().payload_bytes_reserved > 0);
    backend.release(1);
    ticket.wait().await?;
    check_eq!(owner.drain(GRACE).await?.committed_pages, 1);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn one_account_scopes_progress_on_independent_lanes() -> TestResult {
    let (owner, backend) = actor(
        Mode::Success,
        0,
        WriterOptions {
            lanes: 2,
            ..options(1)
        },
    )?;
    let mut leases = support::leases("123456789012", 8).await?;
    let first = leases.pop().ok_or("missing lease")?;
    let lane = owner.producer.lane(first.scope())?;
    let mut other = None;
    for lease in leases {
        if owner.producer.lane(lease.scope())? != lane {
            other = Some(lease);
            break;
        }
    }
    let resolved_other = other.ok_or("every scope of the account shares one lane")?;
    let one = owner.producer.enqueue(support::page(first, 1)).await?;
    let two = owner
        .producer
        .enqueue(support::page(resolved_other, 2))
        .await?;
    backend.started(2).await?;
    check_eq!(backend.active(), 2);
    backend.release(2);
    check_eq!(acknowledged(vec![one, two]).await?, vec![1, 2]);
    owner.drain(GRACE).await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn account_barrier_completes_while_an_unrelated_writer_lane_is_blocked() -> TestResult {
    use crate::producer::AccountBarrier;

    let (owner, backend) = actor(
        Mode::BlockSequence(1),
        0,
        WriterOptions {
            lanes: 2,
            ..options(1)
        },
    )?;
    let blocked = support::leases("123456789012", 1)
        .await?
        .pop()
        .ok_or("missing blocked lease")?;
    let blocked_lane = owner.producer.lane(blocked.scope())?;
    let mut healthy = None;
    for lease in support::leases("210987654321", 8).await? {
        if owner.producer.lane(lease.scope())? != blocked_lane {
            healthy = Some(lease);
            break;
        }
    }
    let resolved_healthy = healthy.ok_or("missing healthy lease on an independent lane")?;
    let blocked_barrier = Arc::new(AccountBarrier::new());
    let healthy_barrier = Arc::new(AccountBarrier::new());
    let blocked_ticket = owner
        .producer
        .enqueue_page_tracked(support::page(blocked, 1), Arc::clone(&blocked_barrier))
        .await?;
    backend.started(1).await?;
    let healthy_ticket = owner
        .producer
        .enqueue_page_tracked(
            support::page(resolved_healthy, 2),
            Arc::clone(&healthy_barrier),
        )
        .await?;
    let healthy_ack = tokio::time::timeout(GRACE, healthy_ticket.wait()).await??;
    check_eq!(healthy_ack.0.stats.resources_inserted, 2);
    owner.producer.flush_account(&healthy_barrier).await?;
    check_eq!(backend.active(), 1);
    check_eq!(backend.durable()?, vec![2]);
    check!(
        tokio::time::timeout(
            Duration::from_millis(10),
            owner.producer.flush_account(&blocked_barrier),
        )
        .await
        .is_err()
    );
    backend.release(1);
    blocked_ticket.wait().await?;
    owner.producer.flush_account(&blocked_barrier).await?;
    check_eq!(owner.drain(GRACE).await?.committed_pages, 2);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn raw_submission_reuses_live_account_tracker() -> TestResult {
    let (owner, backend) = actor(Mode::BlockSequence(1), 0, options(1))?;
    let lease = support::leases("123456789012", 1)
        .await?
        .pop()
        .ok_or("missing lease")?;
    let account = lease.scope().account().clone();
    let ticket = owner.producer.enqueue(support::page(lease, 1)).await?;
    backend.started(1).await?;
    let tracker = owner.producer.account_barrier(&account);
    let reused = owner.producer.account_barrier(&account);
    check!(Arc::ptr_eq(&tracker, &reused));
    check!(
        tokio::time::timeout(
            Duration::from_millis(20),
            owner.producer.flush_account(&tracker),
        )
        .await
        .is_err()
    );
    backend.release(1);
    ticket.wait().await?;
    owner.producer.flush_account(&reused).await?;
    check_eq!(backend.durable()?, vec![1]);
    owner.drain(GRACE).await?;
    Ok(())
}

#[test]
fn starting_without_runtime_returns_error_without_spawning() -> TestResult {
    let backend = Controlled::new(Mode::Success, 0);
    let result = Owner::start(Arc::clone(&backend), options(1).checked()?);
    check!(matches!(result, Err(crate::WriterError::Runtime)));
    check!(backend.calls()?.is_empty());
    Ok(())
}
