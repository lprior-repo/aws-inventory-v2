use super::*;
use inventory_engine::inventory::StoreError;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn acknowledgements_and_fifo_barrier_wait_for_durable_batch() -> TestResult {
    let pages = items(3).await?;
    let (owner, backend) = actor(Mode::Success, 0, options(4))?;
    let producer = owner.producer.clone();
    let mut tickets = Vec::new();
    for page in pages {
        tickets.push(producer.enqueue(page).await?);
    }
    let flush = producer.flush_lane(0);
    tokio::pin!(flush);
    assert!(futures_util::poll!(flush.as_mut()).is_pending());
    backend.started(1).await?;
    let acknowledgements = acknowledged(tickets);
    tokio::pin!(acknowledgements);
    assert!(futures_util::poll!(acknowledgements.as_mut()).is_pending());
    assert!(backend.durable()?.is_empty());
    assert_eq!(producer.statistics().committed_pages, 0);
    backend.release(1);
    assert_eq!(acknowledgements.await?, vec![1, 2, 3]);
    flush.await?;
    let stats = owner.drain(GRACE).await?;
    assert_eq!(stats.committed_pages, 3);
    assert_eq!(stats.successful_batches, 1);
    assert_eq!(stats.barriers_completed, 1);
    assert_eq!(stats.payload_bytes_reserved, 0);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn full_batches_preserve_page_and_acknowledgement_order() -> TestResult {
    let pages = items(5).await?;
    let (owner, backend) = actor(Mode::Success, 3, options(2))?;
    let mut tickets = Vec::new();
    for page in pages {
        tickets.push(owner.producer.enqueue(page).await?);
    }
    owner.producer.flush_lane(0).await?;
    assert_eq!(acknowledged(tickets).await?, vec![1, 2, 3, 4, 5]);
    assert_eq!(
        backend
            .calls()?
            .iter()
            .map(|call| call.sequences.clone())
            .collect::<Vec<_>>(),
        vec![vec![1, 2], vec![3, 4], vec![5]]
    );
    let stats = owner.drain(GRACE).await?;
    assert_eq!(stats.max_batch_pages, 2);
    assert_eq!(stats.commit_attempts, 3);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn arrivals_inside_the_flush_window_share_one_durable_commit() -> TestResult {
    tokio::time::pause();
    let mut pages = items(3).await?.into_iter();
    let (owner, backend) = actor(
        Mode::Success,
        0,
        WriterOptions {
            lanes: 1,
            max_batch_pages: 4,
            flush_interval_us: 10_000,
            ..WriterOptions::default()
        },
    )?;
    let producer = owner.producer.clone();
    let first = producer
        .enqueue(pages.next().ok_or("missing first fixture page")?)
        .await?;
    tokio::task::yield_now().await;
    tokio::time::advance(Duration::from_millis(2)).await;
    let second = producer
        .enqueue(pages.next().ok_or("missing second fixture page")?)
        .await?;
    tokio::time::advance(Duration::from_millis(2)).await;
    let third = producer
        .enqueue(pages.next().ok_or("missing third fixture page")?)
        .await?;
    tokio::time::advance(Duration::from_millis(6)).await;
    backend.started(1).await?;
    assert_eq!(
        backend.calls()?.first().ok_or("missing commit")?.sequences,
        vec![1, 2, 3]
    );
    assert_eq!(producer.statistics().committed_pages, 0);
    backend.release(1);
    assert_eq!(
        acknowledged(vec![first, second, third]).await?,
        vec![1, 2, 3]
    );
    assert_eq!(owner.drain(GRACE).await?.successful_batches, 1);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn individual_keep_intervals_survive_grouping() -> TestResult {
    let pages = items(3).await?;
    let (owner, backend) = actor(Mode::Success, 1, options(3))?;
    let mut tickets = Vec::new();
    for (mut page, keep) in pages.into_iter().zip([Some(1), Some(77_777), None]) {
        page.keep_ms = keep;
        page.page.done = false;
        tickets.push(owner.producer.enqueue(page).await?);
    }
    let results = futures_util::future::join_all(tickets.into_iter().map(CommitTicket::wait)).await;
    for (result, expected) in results.into_iter().zip([true, true, false]) {
        assert_eq!(result?.1.is_some(), expected);
    }
    let calls = backend.calls()?;
    assert_eq!(
        calls.first().ok_or("missing call")?.keep,
        vec![Some(1), Some(77_777), None]
    );
    owner.drain(GRACE).await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn definitely_rolled_back_stale_or_validation_failure_isolates_valid_siblings() -> TestResult
{
    for mode in [Mode::Stale(2), Mode::Invalid(2)] {
        let pages = items(3).await?;
        let (owner, backend) = actor(mode, 4, options(3))?;
        let mut tickets = Vec::new();
        for page in pages {
            tickets.push(owner.producer.enqueue(page).await?);
        }
        for (ticket, expected) in tickets.into_iter().zip([true, false, true]) {
            assert_eq!(ticket.wait().await.is_ok(), expected);
        }
        assert_eq!(backend.durable()?, vec![1, 3]);
        assert_eq!(
            backend
                .calls()?
                .iter()
                .map(|call| call.sequences.clone())
                .collect::<Vec<_>>(),
            vec![vec![1, 2, 3], vec![1], vec![2], vec![3]]
        );
        let stats = owner.drain(GRACE).await?;
        assert_eq!(stats.rejected_pages, 1);
        assert_eq!(stats.committed_pages, 2);
        assert_eq!(stats.fallback_batches, 1);
        assert_eq!(stats.ambiguous_pages, 0);
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn lost_commit_acknowledgement_never_triggers_replay() -> TestResult {
    let pages = items(3).await?;
    let (owner, backend) = actor(Mode::Ambiguous, 4, options(3))?;
    let mut tickets = Vec::new();
    for page in pages {
        tickets.push(owner.producer.enqueue(page).await?);
    }
    for ticket in tickets {
        assert!(matches!(ticket.wait().await, Err(StoreError::Postgres(_))));
    }
    assert_eq!(backend.calls()?.len(), 1);
    assert_eq!(backend.durable()?, vec![1, 2, 3]);
    let stats = owner.drain(GRACE).await?;
    assert_eq!(stats.fallback_batches, 0);
    assert_eq!(stats.ambiguous_pages, 3);
    assert_eq!(stats.committed_pages, 0);
    assert_eq!(stats.rejected_pages, 0);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn invalid_backend_ack_count_closes_admission_and_reports_join_error() -> TestResult {
    let mut pages = items(2).await?;
    let rejected = pages.pop().ok_or("missing page")?;
    let first = pages.pop().ok_or("missing page")?;
    let (owner, backend) = actor(Mode::WrongCount, 1, options(1))?;
    assert!(matches!(
        owner.producer.enqueue(first).await?.wait().await,
        Err(StoreError::Postgres(_))
    ));
    assert!(owner.producer.enqueue(rejected).await.is_err());
    assert_eq!(backend.calls()?.len(), 1);
    let result = owner.drain(GRACE).await;
    assert!(matches!(
        result,
        Err(crate::WriterError::Shutdown {
            deadline_exceeded: false,
            failed_workers: 1,
            ..
        })
    ));
    Ok(())
}
