use super::*;
use inventory_engine::limiter::{ApiError, ApiExecutor, ExecutorConfig};
use std::{
    cell::Cell,
    future::Future,
    pin::Pin,
    task::{Context as TaskContext, Poll},
};

async fn assemble(
    executor: &ApiExecutor,
    chunks: &[usize],
    processed_rows: &Cell<usize>,
) -> Result<(), SweepError> {
    let mut budget = YieldBudget::default();
    for rows in chunks {
        checkpoint(executor)?;
        processed_rows.set(processed_rows.get().saturating_add(*rows));
        yield_after_rows(&mut budget, *rows).await;
    }
    checkpoint(executor)
}

fn executor() -> Result<ApiExecutor, ApiError> {
    ApiExecutor::new(ExecutorConfig::default())
}

fn poll<F: Future>(future: &mut Pin<Box<F>>) -> Poll<F::Output> {
    let mut context = TaskContext::from_waker(futures_util::task::noop_waker_ref());
    future.as_mut().poll(&mut context)
}

#[tokio::test(flavor = "current_thread")]
async fn empty_page_completes_in_one_poll() -> Result<(), Box<dyn std::error::Error>> {
    let executor = executor()?;
    let processed = Cell::new(0);
    let mut future = Box::pin(assemble(&executor, &[], &processed));

    assert!(matches!(poll(&mut future), Poll::Ready(Ok(()))));
    assert_eq!(processed.get(), 0);
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn page_below_budget_completes_in_one_poll() -> Result<(), Box<dyn std::error::Error>> {
    let executor = executor()?;
    let processed = Cell::new(0);
    let mut future = Box::pin(assemble(
        &executor,
        &[ROWS_PER_CHECKPOINT - 1],
        &processed,
    ));

    assert!(matches!(poll(&mut future), Poll::Ready(Ok(()))));
    assert_eq!(processed.get(), ROWS_PER_CHECKPOINT - 1);
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn large_page_yields_at_each_row_budget() -> Result<(), Box<dyn std::error::Error>> {
    let executor = executor()?;
    let processed = Cell::new(0);
    let chunks = [ROWS_PER_CHECKPOINT; 4];
    let mut future = Box::pin(assemble(&executor, &chunks, &processed));
    let mut pending = 0;
    let mut previous_rows = 0;

    loop {
        match poll(&mut future) {
            Poll::Pending => {
                pending += 1;
                let completed = processed.get();
                assert!(completed - previous_rows <= ROWS_PER_CHECKPOINT);
                previous_rows = completed;
            }
            Poll::Ready(result) => {
                result?;
                break;
            }
        }
    }

    assert!(pending >= chunks.len() - 1);
    assert_eq!(processed.get(), chunks.len() * ROWS_PER_CHECKPOINT);
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn cancelled_empty_page_returns_cancelled_without_polling_rows(
) -> Result<(), Box<dyn std::error::Error>> {
    let executor = executor()?;
    executor.cancel();
    let processed = Cell::new(0);
    let mut future = Box::pin(assemble(&executor, &[], &processed));

    assert!(matches!(
        poll(&mut future),
        Poll::Ready(Err(SweepError::Api(ApiError::Cancelled)))
    ));
    assert_eq!(processed.get(), 0);
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn cancellation_after_yield_stops_at_next_checkpoint(
) -> Result<(), Box<dyn std::error::Error>> {
    let executor = executor()?;
    let processed = Cell::new(0);
    let chunks = [ROWS_PER_CHECKPOINT; 4];
    let mut future = Box::pin(assemble(&executor, &chunks, &processed));

    assert!(matches!(poll(&mut future), Poll::Pending));
    assert_eq!(processed.get(), ROWS_PER_CHECKPOINT);
    executor.cancel();
    assert!(matches!(
        poll(&mut future),
        Poll::Ready(Err(SweepError::Api(ApiError::Cancelled)))
    ));
    assert_eq!(processed.get(), ROWS_PER_CHECKPOINT);
    Ok(())
}
