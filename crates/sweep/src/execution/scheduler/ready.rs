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

#[tokio::test(start_paused = true)]
async fn claim_resolving_after_page_error_does_not_admit_more_work() -> Result<(), SweepError> {
    verify_failed_refill(&[0, 1]).await?;
    // A one-slot reservation while a successor occupies the other slot
    // reproduces the shortest counterexample in the unguarded TLA+ model.
    verify_failed_refill(&[1]).await
}

async fn verify_failed_refill(initial: &[u8]) -> Result<(), SweepError> {
    let claiming = &tokio::sync::Notify::new();
    let recorded = &tokio::sync::Notify::new();
    let claims = &Cell::new(0_usize);
    let completed = &Cell::new(0_usize);
    let admitted = &RefCell::new(Vec::new());
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(1),
        run(
            2,
            || true,
            |limit| {
                let call = claims.get();
                claims.set(call + 1);
                async move {
                    match call {
                        0 => {
                            assert_eq!(limit, 2);
                            Ok(initial.to_vec())
                        }
                        1 => {
                            assert_eq!(limit, 1);
                            claiming.notify_one();
                            recorded.notified().await;
                            Ok(vec![2_u8])
                        }
                        _ => Err(SweepError::Operation("unexpected extra claim")),
                    }
                }
            },
            |lease| {
                admitted.borrow_mut().push(lease);
                async move {
                    if lease == 1 {
                        claiming.notified().await;
                        Err(SweepError::Operation("first page error"))
                    } else {
                        Ok(SweepSummary::default())
                    }
                }
            },
            |_| {
                let count = completed.get() + 1;
                completed.set(count);
                if count == initial.len() {
                    recorded.notify_one();
                }
            },
        ),
    )
    .await
    .map_err(|_| SweepError::Operation("scheduler did not settle outstanding claim"))?;
    assert!(matches!(
        result,
        Err(SweepError::Operation("first page error"))
    ));
    assert_eq!(claims.get(), 2);
    assert_eq!(completed.get(), initial.len());
    assert_eq!(*admitted.borrow(), initial);
    Ok(())
}

#[tokio::test]
async fn standalone_admits_all_ready_work_across_claim_batches() -> Result<(), SweepError> {
    const READY: u16 = 4_097;
    let issued = &Cell::new(0_u16);
    let admitted = &Cell::new(0_u16);
    let width = crate::execution::shared::scheduler_width(None);
    let summary = run(
        width,
        || true,
        |limit| {
            assert_eq!(limit, 256);
            let start = issued.get();
            let end = start.saturating_add(limit).min(READY);
            issued.set(end);
            async move { Ok((start..end).collect()) }
        },
        |_| {
            admitted.set(admitted.get().saturating_add(1));
            async {
                // Ready claims win the biased select over these completions.
                // A page or socket ceiling would start draining too soon.
                assert_eq!(admitted.get(), READY);
                Ok(SweepSummary {
                    resource_writes: 1,
                    ..SweepSummary::default()
                })
            }
        },
        |_| {},
    )
    .await?;
    assert_eq!(summary.resource_writes, u64::from(READY));
    Ok(())
}
