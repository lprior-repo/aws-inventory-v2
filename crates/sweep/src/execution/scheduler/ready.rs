use super::{SweepError, SweepSummary, run};
use std::cell::{Cell, RefCell};

#[tokio::test]
async fn ready_pages_refill_with_one_batched_claim() {
    let next = &Cell::new(0_u16);
    let claims = &RefCell::new(Vec::new());
    let completions = &RefCell::new(Vec::new());
    let summary = run(
        8,
        || true,
        || 0,
        tokio::time::Instant::now,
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
    .await;
    assert!(
        matches!(&summary, Ok(page) if page.resource_writes == 16),
        "{summary:?}"
    );
    assert_eq!(*claims.borrow(), vec![8, 8, 8]);
    let expected: Vec<_> = (0..8).rev().chain((0..8).rev()).collect();
    assert_eq!(*completions.borrow(), expected);
}

#[tokio::test]
async fn ready_page_is_polled_before_immediate_claims_exhaust_the_queue() {
    let claims = &Cell::new(0_usize);
    let first_poll_after_claims = &Cell::new(None);
    let summary = run(
        8,
        || true,
        || 0,
        tokio::time::Instant::now,
        |_| {
            let call = claims.get();
            claims.set(call.saturating_add(1));
            async move {
                if call < 4 {
                    Ok(vec![call])
                } else {
                    Ok(Vec::new())
                }
            }
        },
        |_| async {
            if first_poll_after_claims.get().is_none() {
                first_poll_after_claims.set(Some(claims.get()));
            }
            Ok(SweepSummary {
                resource_writes: 1,
                ..SweepSummary::default()
            })
        },
        |_| {},
    )
    .await;

    assert!(
        matches!(&summary, Ok(page) if page.resource_writes == 4),
        "{summary:?}"
    );
    assert!(
        first_poll_after_claims
            .get()
            .is_some_and(|count| count <= 2),
        "first page was not polled until the immediate claim stream drained: {first_poll_after_claims:?}"
    );
    assert_eq!(claims.get(), 5, "four work batches and one empty claim");
}

#[tokio::test]
async fn continuation_woken_by_next_claim_is_polled_before_queue_exhaustion() {
    let claims = &Cell::new(0_usize);
    let first_started = &tokio::sync::Notify::new();
    let continuation_ready = &tokio::sync::Notify::new();
    let continuation_poll_after_claims = &Cell::new(None);

    let summary = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        run(
            8,
            || true,
            || 0,
            tokio::time::Instant::now,
            |_| {
                let call = claims.get();
                claims.set(call.saturating_add(1));
                async move {
                    match call {
                        0 => Ok(vec![0_usize]),
                        1 => {
                            first_started.notified().await;
                            continuation_ready.notify_one();
                            Ok(vec![1_usize])
                        }
                        2 => Ok(vec![2_usize]),
                        3 => Ok(vec![3_usize]),
                        _ => Ok(Vec::new()),
                    }
                }
            },
            |lease| async move {
                if lease == 0 {
                    let notified = continuation_ready.notified();
                    tokio::pin!(notified);
                    notified.as_mut().enable();
                    first_started.notify_one();
                    notified.await;
                    continuation_poll_after_claims.set(Some(claims.get()));
                }
                Ok(SweepSummary {
                    resource_writes: 1,
                    ..SweepSummary::default()
                })
            },
            |_| {},
        ),
    )
    .await;
    assert!(
        summary.is_ok(),
        "continuation was not polled before scheduler timeout"
    );

    assert!(
        matches!(&summary, Ok(Ok(page)) if page.resource_writes == 4),
        "{summary:?}"
    );
    assert!(
        continuation_poll_after_claims
            .get()
            .is_some_and(|count| count <= 3),
        "continuation was not polled promptly after its wake: {continuation_poll_after_claims:?}"
    );
    assert_eq!(claims.get(), 5, "four work batches and one empty claim");
}

#[tokio::test]
async fn cancellation_during_claim_drain_settles_both_batches_without_refilling() {
    let claims = &Cell::new(0_usize);
    let settled = &RefCell::new(Vec::new());
    let summary = run(
        crate::execution::shared::scheduler_width(None),
        || settled.borrow().is_empty(),
        || 0,
        tokio::time::Instant::now,
        |_| {
            let batch = claims.get();
            claims.set(batch.saturating_add(1));
            async move {
                if batch >= 2 {
                    return Err(SweepError::Operation("claim after ready cancellation"));
                }
                Ok(vec![batch])
            }
        },
        |_| async {
            Ok(SweepSummary {
                resource_writes: 1,
                ..SweepSummary::default()
            })
        },
        |remaining| settled.borrow_mut().push(remaining),
    )
    .await;
    assert_eq!(claims.get(), 2);
    assert_eq!(*settled.borrow(), [1, 0]);
    assert!(
        matches!(&summary, Ok(page) if page.resource_writes == 2),
        "{summary:?}"
    );
}

#[tokio::test]
async fn cancellation_during_ready_drain_stops_refill() {
    let next = &Cell::new(0_u16);
    let cancelled = &Cell::new(false);
    let completed = &Cell::new(0_u16);
    let claims = &Cell::new(0_u16);
    let summary = run(
        8,
        || !cancelled.get(),
        || 0,
        tokio::time::Instant::now,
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
    .await;
    assert!(
        matches!(&summary, Ok(page) if page.resource_writes == 8),
        "{summary:?}"
    );
    assert_eq!(completed.get(), 8);
    assert_eq!(claims.get(), 1);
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
        || 0,
        tokio::time::Instant::now,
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
    let slots = &std::sync::Arc::new(tokio::sync::Semaphore::new(1));
    let refill_returned = &Cell::new(false);
    let claims = &Cell::new(0_usize);
    let completed = &Cell::new(0_usize);
    let admitted = &RefCell::new(Vec::new());
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(1),
        run(
            2,
            || true,
            || 0,
            tokio::time::Instant::now,
            |limit| {
                let call = claims.get();
                claims.set(call.saturating_add(1));
                async move {
                    match call {
                        0 => {
                            assert_eq!(limit, 2);
                            Ok(initial.iter().copied().map(|lease| (lease, None)).collect())
                        }
                        1 => {
                            assert_eq!(limit, 1);
                            let permit =
                                std::sync::Arc::clone(slots)
                                    .try_acquire_owned()
                                    .map_err(|_| {
                                        SweepError::Operation("fixture reservation unavailable")
                                    })?;
                            claiming.notify_one();
                            recorded.notified().await;
                            assert_eq!(slots.available_permits(), 0);
                            refill_returned.set(true);
                            Ok(vec![(2_u8, Some(permit))])
                        }
                        _ => Err(SweepError::Operation("unexpected extra claim")),
                    }
                }
            },
            |(lease, permit)| {
                admitted.borrow_mut().push(lease);
                drop(permit);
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
                let count = completed.get().saturating_add(1);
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
    assert!(refill_returned.get());
    assert_eq!(slots.available_permits(), 1);
    Ok(())
}

#[tokio::test]
async fn standalone_admits_all_ready_work_across_claim_batches() {
    const READY: u16 = 4_097;
    let issued = &Cell::new(0_u16);
    let admitted = &Cell::new(0_u16);
    let completed = &Cell::new(0_u16);
    let all_admitted = &tokio::sync::Notify::new();
    let width = crate::execution::shared::scheduler_width(None);
    let summary = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        run(
            width,
            || true,
            || 0,
            tokio::time::Instant::now,
            |limit| {
                assert_eq!(limit, 256);
                let start = issued.get();
                let end = start.saturating_add(limit).min(READY);
                issued.set(end);
                async move { Ok((start..end).collect()) }
            },
            |_| {
                admitted.set(admitted.get().saturating_add(1));
                if admitted.get() == READY {
                    all_admitted.notify_waiters();
                }
                async {
                    loop {
                        let notified = all_admitted.notified();
                        tokio::pin!(notified);
                        notified.as_mut().enable();
                        if admitted.get() == READY {
                            break;
                        }
                        notified.await;
                    }
                    completed.set(completed.get().saturating_add(1));
                    // Every page may be polled early, but none may complete
                    // until the unbounded standalone queue has been admitted.
                    assert_eq!(admitted.get(), READY);
                    Ok(SweepSummary {
                        resource_writes: 1,
                        ..SweepSummary::default()
                    })
                }
            },
            |_| {},
        ),
    )
    .await;
    assert!(
        summary.is_ok(),
        "standalone admission cap blocked complete queue"
    );
    assert!(
        matches!(&summary, Ok(Ok(page)) if page.resource_writes == u64::from(READY)),
        "{summary:?}"
    );
    assert_eq!(admitted.get(), READY);
    assert_eq!(completed.get(), READY);
}
