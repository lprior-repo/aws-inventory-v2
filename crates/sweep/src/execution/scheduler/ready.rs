use super::{SweepError, SweepSummary, run};
use std::cell::{Cell, RefCell};

#[tokio::test]
async fn ready_pages_refill_with_one_batched_claim() -> Result<(), SweepError> {
    let next = &Cell::new(0_u16);
    let claims = &RefCell::new(Vec::new());
    let completions = &RefCell::new(Vec::new());
    let summary = run(
        8,
        || true,
        |limit| {
            claims.borrow_mut().push(limit);
            let end = next.get().saturating_add(limit).min(16);
            let leases = (next.get()..end).collect();
            next.set(end);
            async move { Ok(leases) }
        },
        |_| async {
            tokio::task::yield_now().await;
            Ok(SweepSummary {
                resource_writes: 1,
                ..SweepSummary::default()
            })
        },
        |remaining| completions.borrow_mut().push(remaining),
    )
    .await?;
    assert_eq!(summary.resource_writes, 16);
    assert_eq!(*claims.borrow(), vec![8, 8, 8]);
    let expected: Vec<_> = (0..8).rev().chain((0..8).rev()).collect();
    assert_eq!(*completions.borrow(), expected);
    Ok(())
}

#[tokio::test]
async fn cancellation_during_ready_drain_stops_refill() -> Result<(), SweepError> {
    let next = &Cell::new(0_u16);
    let cancelled = &Cell::new(false);
    let completed = &Cell::new(0_u16);
    let claims = &Cell::new(0_u16);
    let summary = run(
        8,
        || !cancelled.get(),
        |limit| {
            claims.set(claims.get().saturating_add(1));
            let end = next.get().saturating_add(limit).min(16);
            let leases = (next.get()..end).collect();
            next.set(end);
            async move { Ok(leases) }
        },
        |_| async {
            tokio::task::yield_now().await;
            Ok(SweepSummary {
                resource_writes: 1,
                ..SweepSummary::default()
            })
        },
        |_| {
            completed.set(completed.get().saturating_add(1));
            if completed.get() == 2 {
                cancelled.set(true);
            }
        },
    )
    .await?;
    assert_eq!(summary.resource_writes, 8);
    assert_eq!(completed.get(), 8);
    assert_eq!(claims.get(), 1);
    Ok(())
}

#[tokio::test]
async fn ready_error_stops_refill_and_all_admitted_pages_drain() {
    let next = &Cell::new(0_u16);
    let finished = &Cell::new(0_u16);
    let claims = &Cell::new(0_u16);
    let first_failure = &Cell::new(None);
    let result = run(
        8,
        || true,
        |limit| {
            claims.set(claims.get().saturating_add(1));
            let end = next.get().saturating_add(limit).min(16);
            let leases = (next.get()..end).collect();
            next.set(end);
            async move { Ok(leases) }
        },
        |lease| async move {
            tokio::task::yield_now().await;
            finished.set(finished.get().saturating_add(1));
            let failure = match lease {
                1 => Some("page one failed"),
                2 => Some("page two failed"),
                _ => None,
            };
            if let Some(message) = failure {
                if first_failure.get().is_none() {
                    first_failure.set(Some(message));
                }
                Err(SweepError::Operation(message))
            } else {
                Ok(SweepSummary::default())
            }
        },
        |_| {},
    )
    .await;
    assert!(matches!(
        result,
        Err(SweepError::Operation(message)) if Some(message) == first_failure.get()
    ));
    assert_eq!(finished.get(), 8);
    assert_eq!(claims.get(), 1);
}
