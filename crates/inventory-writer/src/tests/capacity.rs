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

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cancelled_ack_receiver_does_not_release_inflight_payload() -> TestResult {
    let mut pages = items(2).await?.into_iter();
    let mut first = pages.next().ok_or("missing page")?;
    first.page.next_token = Some(vec![7; 900]);
    let first_bytes = first.payload_bytes()?;
    let mut second = pages.next().ok_or("missing page")?;
    second.page.next_token = Some(vec![8; 900]);
    let configured = WriterOptions {
        max_batch_bytes: 1_024,
        max_pending_bytes: 1_024,
        ..options(1)
    };
    let (owner, backend) = actor(Mode::Success, 0, configured)?;
    let ticket = owner.producer.enqueue(first).await?;
    backend.started(1).await?;
    drop(ticket);
    {
        let waiting = owner.producer.enqueue(second);
        tokio::pin!(waiting);
        check!(futures_util::poll!(waiting.as_mut()).is_pending());
        let reserved = owner.producer.statistics().payload_bytes_reserved;
        check!(reserved >= u64::try_from(first_bytes)?);
        check!(reserved <= 1_024);
    }
    check_eq!(
        owner.producer.statistics().payload_bytes_reserved,
        u64::try_from(first_bytes)?
    );
    backend.release(1);
    owner.producer.flush_lane(0).await?;
    let stats = owner.drain(GRACE).await?;
    check_eq!(stats.accepted_pages, 1);
    check_eq!(stats.committed_pages, 1);
    check_eq!(stats.acknowledgement_receivers_dropped, 1);
    check_eq!(stats.payload_bytes_reserved, 0);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn a_full_queue_waiter_never_reserves_global_payload_bytes() -> TestResult {
    let mut pages = items(3).await?.into_iter();
    let first = pages.next().ok_or("missing page")?;
    let second = pages.next().ok_or("missing page")?;
    let third = pages.next().ok_or("missing page")?;
    let retained = first
        .payload_bytes()?
        .checked_add(second.payload_bytes()?)
        .ok_or("byte overflow")?;
    let configured = WriterOptions {
        queue_pages_per_lane: 1,
        ..options(1)
    };
    let (owner, backend) = actor(Mode::Success, 0, configured)?;
    let one = owner.producer.enqueue(first).await?;
    backend.started(1).await?;
    let two = owner.producer.enqueue(second).await?;
    {
        let pending = owner.producer.enqueue(third);
        tokio::pin!(pending);
        check!(futures_util::poll!(pending.as_mut()).is_pending());
        check_eq!(
            owner.producer.statistics().payload_bytes_reserved,
            u64::try_from(retained)?
        );
    }
    check_eq!(
        owner.producer.statistics().payload_bytes_reserved,
        u64::try_from(retained)?
    );
    backend.release(2);
    check_eq!(acknowledged(vec![one, two]).await?, vec![1, 2]);
    let stats = owner.drain(GRACE).await?;
    check_eq!(stats.accepted_pages, 2);
    check_eq!(stats.payload_bytes_reserved, 0);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn payload_limit_flushes_before_oversized_combination() -> TestResult {
    let pages = items(3).await?;
    let configured = WriterOptions {
        max_batch_bytes: 1_024,
        ..options(32)
    };
    let (owner, backend) = actor(Mode::Success, 3, configured)?;
    let mut tickets = Vec::new();
    for mut page in pages {
        page.page.next_token = Some(vec![1; 700]);
        tickets.push(owner.producer.enqueue(page).await?);
    }
    owner.producer.flush_lane(0).await?;
    acknowledged(tickets).await?;
    check!(
        backend
            .calls()?
            .iter()
            .all(|call| call.bytes <= 1_024 && call.sequences.len() == 1)
    );
    let stats = owner.drain(GRACE).await?;
    check_eq!(stats.commit_attempts, 3);
    check!(stats.max_batch_bytes <= 1_024);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn shared_child_row_bound_splits_batches_without_rejecting_valid_pages() -> TestResult {
    let pages = items(2).await?;
    let child = support::work("123456789012", 99)?;
    let (owner, backend) = actor(Mode::Success, 2, options(32))?;
    let mut tickets = Vec::new();
    for mut page in pages {
        page.page.children = vec![child.clone(); 6_000];
        tickets.push(owner.producer.enqueue(page).await?);
    }
    owner.producer.flush_lane(0).await?;
    check_eq!(acknowledged(tickets).await?, vec![1, 2]);
    check_eq!(backend.calls()?.len(), 2);
    check_eq!(owner.drain(GRACE).await?.rejected_pages, 0);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn duplicate_scope_is_not_placed_twice_in_one_atomic_batch() -> TestResult {
    let lease = support::leases("123456789012", 1)
        .await?
        .pop()
        .ok_or("missing lease")?;
    let (owner, backend) = actor(Mode::Success, 2, options(32))?;
    let one = owner
        .producer
        .enqueue(support::page(lease.clone(), 1))
        .await?;
    let two = owner.producer.enqueue(support::page(lease, 2)).await?;
    owner.producer.flush_lane(0).await?;
    check_eq!(acknowledged(vec![one, two]).await?, vec![1, 2]);
    check_eq!(backend.calls()?.len(), 2);
    owner.drain(GRACE).await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn oversized_or_invalid_keep_page_is_rejected_before_admission() -> TestResult {
    let mut pages = items(2).await?;
    let (owner, backend) = actor(
        Mode::Success,
        0,
        WriterOptions {
            max_batch_bytes: 1_024,
            ..options(32)
        },
    )?;
    let mut oversized = pages.pop().ok_or("missing page")?;
    oversized.page.next_token = Some(vec![0; 1_024]);
    check!(owner.producer.enqueue(oversized).await.is_err());
    let mut bad_keep = pages.pop().ok_or("missing page")?;
    bad_keep.keep_ms = Some(0);
    check!(owner.producer.enqueue(bad_keep).await.is_err());
    check!(backend.calls()?.is_empty());
    check_eq!(owner.drain(GRACE).await?.accepted_pages, 0);
    Ok(())
}
