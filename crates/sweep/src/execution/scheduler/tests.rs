use super::*;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

fn fake_queue(leases: impl IntoIterator<Item = u32>) -> Rc<RefCell<VecDeque<u32>>> {
    Rc::new(RefCell::new(VecDeque::from_iter(leases)))
}

fn claim_from_queue(queue: &Rc<RefCell<VecDeque<u32>>>, limit: u16) -> Vec<u32> {
    let mut q = queue.borrow_mut();
    let take = std::cmp::min(usize::from(limit), q.len());
    q.drain(0..take).collect()
}

#[tokio::test]
async fn in_flight_stays_at_the_configured_number_until_the_queue_empties() -> Result<(), SweepError>
{
    let queue = fake_queue(0..10);
    let running = Cell::new(0);
    let max_running = Cell::new(0);
    let pages_ran = Cell::new(0);
    let claim_limits = Rc::new(RefCell::new(Vec::new()));
    let claim_limits_for_claim = Rc::clone(&claim_limits);

    let result = tokio::time::timeout(
        Duration::from_secs(5),
        run(
            3,
            || true,
            || 0,
            tokio::time::Instant::now,
            {
                let claim_limits_copy = Rc::clone(&claim_limits_for_claim);
                move |limit: u16| {
                    claim_limits_copy.borrow_mut().push(limit);
                    let queue_copy = Rc::clone(&queue);
                    let leases = claim_from_queue(&queue_copy, limit);
                    async move { Ok(leases) }
                }
            },
            {
                let running_ref = &running;
                let max_running_ref = &max_running;
                let pages_ran_ref = &pages_ran;
                move |lease: u32| {
                    let inner_running = running_ref;
                    let inner_max_running = max_running_ref;
                    let inner_pages_ran = pages_ran_ref;
                    async move {
                        inner_running.set(inner_running.get() + 1);
                        inner_max_running.set(inner_max_running.get().max(inner_running.get()));
                        tokio::task::yield_now().await;
                        tokio::task::yield_now().await;
                        inner_running.set(inner_running.get() - 1);
                        inner_pages_ran.set(inner_pages_ran.get() + 1);
                        Ok(SweepSummary {
                            resource_writes: u64::from(lease),
                            ..SweepSummary::default()
                        })
                    }
                }
            },
            |_remaining| {},
        ),
    )
    .await;

    let run_result = result.map_err(|_| SweepError::Operation("run timed out"))?;
    run_result?;
    assert_eq!(pages_ran.get(), 10);
    assert_eq!(max_running.get(), 3);
    let limits = claim_limits.borrow();
    assert_eq!(limits.first().copied(), Some(3));
    for &limit in limits.iter().skip(1) {
        assert!(limit <= 3, "claim limit {} exceeds concurrency", limit);
    }
    Ok(())
}

#[tokio::test]
async fn result_waits_for_every_admitted_page_to_acknowledge_completion() -> Result<(), SweepError>
{
    let admitted = RefCell::new(Vec::new());
    let completed = Rc::new(RefCell::new(Vec::new()));
    let (last_tx, last_rx) = tokio::sync::oneshot::channel();
    let last = Rc::new(RefCell::new(Some(last_rx)));
    let claims = Cell::new(0);
    let claim = |_limit: u16| {
        if claims.replace(1) == 0 {
            std::future::ready(Ok(vec![0_u8, 1_u8]))
        } else {
            std::future::ready(Ok(Vec::new()))
        }
    };
    let process_last = Rc::clone(&last);
    let process_admitted = &admitted;
    let run = run(
        2,
        || true,
        || 0,
        tokio::time::Instant::now,
        claim,
        move |page| {
            process_admitted.borrow_mut().push(page);
            let last_copy = Rc::clone(&process_last);
            async move {
                if page == 1 {
                    let receiver = { last_copy.borrow_mut().take() };
                    receiver
                        .ok_or(SweepError::Operation(
                            "last acknowledgement receiver absent",
                        ))?
                        .await
                        .map_err(|_| SweepError::Operation("last acknowledgement lost"))?;
                }
                Ok((
                    SweepSummary {
                        resource_writes: 1,
                        ..SweepSummary::default()
                    },
                    true,
                ))
            }
        },
        {
            let completed_copy = Rc::clone(&completed);
            move |remaining| completed_copy.borrow_mut().push(remaining)
        },
    );
    tokio::pin!(run);
    assert!(matches!(
        futures_util::poll!(&mut run),
        std::task::Poll::Pending
    ));
    assert_eq!(*admitted.borrow(), [0, 1]);
    assert_eq!(*completed.borrow(), [1]);
    assert!(last_tx.send(()).is_ok());
    let summary = run.await?;
    assert_eq!(summary.resource_writes, 2);
    assert_eq!(*completed.borrow(), [1, 0]);
    Ok(())
}

#[tokio::test]
async fn one_stalled_page_does_not_stop_the_others() -> Result<(), SweepError> {
    let queue = fake_queue(0..10);
    let pages_ran = Cell::new(0);
    let notify = Rc::new(tokio::sync::Notify::new());
    let finished_others = Cell::new(0);

    let result = tokio::time::timeout(
        Duration::from_secs(5),
        run(
            3,
            || true,
            || 0,
            tokio::time::Instant::now,
            {
                move |limit: u16| {
                    let queue_copy = Rc::clone(&queue);
                    let leases = claim_from_queue(&queue_copy, limit);
                    async move { Ok(leases) }
                }
            },
            {
                let notify_copy = Rc::clone(&notify);
                let finished_others_ref = &finished_others;
                let pages_ran_ref = &pages_ran;
                move |lease: u32| {
                    let notify_copy_2 = Rc::clone(&notify_copy);
                    let inner_finished_others = finished_others_ref;
                    let inner_pages_ran = pages_ran_ref;
                    async move {
                        if lease == 0 {
                            wait_for_other_pages(&notify_copy_2, inner_finished_others).await;
                        } else {
                            tokio::task::yield_now().await;
                        }
                        inner_pages_ran.set(inner_pages_ran.get() + 1);
                        if lease != 0 {
                            inner_finished_others.set(inner_finished_others.get() + 1);
                            notify_copy_2.notify_one();
                        }
                        Ok(SweepSummary {
                            resource_writes: u64::from(lease),
                            ..SweepSummary::default()
                        })
                    }
                }
            },
            |_remaining| {},
        ),
    )
    .await;

    let run_result = result.map_err(|_| SweepError::Operation("run timed out"))?;
    run_result?;
    assert_eq!(pages_ran.get(), 10);
    Ok(())
}

async fn wait_for_other_pages(notify: &tokio::sync::Notify, finished_others: &Cell<usize>) {
    for _ in 0..9 {
        notify.notified().await;
        if finished_others.get() >= 9 {
            break;
        }
    }
}

#[tokio::test]
async fn child_work_added_by_a_late_page_is_picked_up() -> Result<(), SweepError> {
    let queue = fake_queue([1]);
    let queue_claim = Rc::clone(&queue);
    let queue_process = Rc::clone(&queue);
    let order = Rc::new(RefCell::new(Vec::new()));
    let order_process = Rc::clone(&order);

    let result = tokio::time::timeout(
        Duration::from_secs(5),
        run(
            2,
            || true,
            || 0,
            tokio::time::Instant::now,
            {
                move |limit: u16| {
                    let leases = claim_from_queue(&queue_claim, limit);
                    async move { Ok(leases) }
                }
            },
            {
                move |lease: u32| {
                    let queue_copy = Rc::clone(&queue_process);
                    let order_copy = Rc::clone(&order_process);
                    async move {
                        if lease == 1 {
                            tokio::task::yield_now().await;
                            tokio::task::yield_now().await;
                            tokio::task::yield_now().await;
                            queue_copy.borrow_mut().push_back(2);
                        }
                        order_copy.borrow_mut().push(lease);
                        Ok((SweepSummary::default(), lease == 1))
                    }
                }
            },
            |_remaining| {},
        ),
    )
    .await;

    let run_result = result.map_err(|_| SweepError::Operation("run timed out"))?;
    run_result?;
    assert_eq!(order.borrow().as_slice(), &[1, 2]);
    Ok(())
}

#[tokio::test]
async fn cancellation_stops_new_claims() -> Result<(), SweepError> {
    let queue = fake_queue(0..10);
    let queue_claim = Rc::clone(&queue);
    let pages_ran = Cell::new(0);
    let cancelled = Cell::new(false);

    let result = tokio::time::timeout(
        Duration::from_secs(5),
        run(
            1,
            {
                let cancelled_ref = &cancelled;
                move || !cancelled_ref.get()
            },
            || 0,
            tokio::time::Instant::now,
            {
                move |limit: u16| {
                    let leases = claim_from_queue(&queue_claim, limit);
                    async move { Ok(leases) }
                }
            },
            {
                let pages_ran_ref = &pages_ran;
                move |_lease: u32| {
                    let inner_pages_ran = pages_ran_ref;
                    async move {
                        inner_pages_ran.set(inner_pages_ran.get() + 1);
                        Ok(SweepSummary::default())
                    }
                }
            },
            {
                let cancelled_ref = &cancelled;
                move |remaining| {
                    if remaining == 0 {
                        cancelled_ref.set(true);
                    }
                }
            },
        ),
    )
    .await;

    let run_result = result.map_err(|_| SweepError::Operation("run timed out"))?;
    run_result?;
    assert_eq!(pages_ran.get(), 1);
    assert_eq!(queue.borrow().len(), 9);
    Ok(())
}

#[tokio::test]
async fn a_page_error_is_returned_after_the_in_flight_set_drains() -> Result<(), SweepError> {
    let queue = fake_queue(0..10);
    let queue_claim = Rc::clone(&queue);
    let pages_ran = Cell::new(0);

    let result = tokio::time::timeout(
        Duration::from_secs(5),
        run(
            3,
            || true,
            || 0,
            tokio::time::Instant::now,
            {
                move |limit: u16| {
                    let leases = claim_from_queue(&queue_claim, limit);
                    async move { Ok(leases) }
                }
            },
            {
                let pages_ran_ref = &pages_ran;
                move |lease: u32| {
                    let inner_pages_ran = pages_ran_ref;
                    async move {
                        if lease == 0 {
                            inner_pages_ran.set(inner_pages_ran.get() + 1);
                            return Err(SweepError::Operation("page failed"));
                        }
                        tokio::task::yield_now().await;
                        tokio::task::yield_now().await;
                        inner_pages_ran.set(inner_pages_ran.get() + 1);
                        if lease == 2 {
                            return Err(SweepError::Operation("later failure"));
                        }
                        Ok(SweepSummary::default())
                    }
                }
            },
            |_remaining| {},
        ),
    )
    .await;

    let run_result = result.map_err(|_| SweepError::Operation("run timed out"))?;
    assert!(matches!(
        run_result,
        Err(SweepError::Operation("page failed"))
    ));
    assert_eq!(pages_ran.get(), 3);
    assert_eq!(queue.borrow().len(), 7);
    Ok(())
}

#[tokio::test]
async fn a_claim_error_is_returned_after_the_in_flight_set_drains() -> Result<(), SweepError> {
    let claim_count = Cell::new(0);
    let pages_ran = Cell::new(0);

    let result = tokio::time::timeout(
        Duration::from_secs(5),
        run(
            2,
            || true,
            || 0,
            tokio::time::Instant::now,
            {
                let claim_count_ref = &claim_count;
                move |_limit: u16| {
                    claim_count_ref.set(claim_count_ref.get() + 1);
                    let result = if claim_count_ref.get() == 1 {
                        Ok(vec![0u32, 1])
                    } else {
                        Err(SweepError::Operation("claim failed"))
                    };
                    async move { result }
                }
            },
            {
                let pages_ran_ref = &pages_ran;
                move |lease: u32| {
                    let inner_pages_ran = pages_ran_ref;
                    async move {
                        tokio::task::yield_now().await;
                        inner_pages_ran.set(inner_pages_ran.get() + 1);
                        Ok(SweepSummary {
                            resource_writes: u64::from(lease),
                            ..SweepSummary::default()
                        })
                    }
                }
            },
            |_remaining| {},
        ),
    )
    .await;

    let run_result = result.map_err(|_| SweepError::Operation("run timed out"))?;
    assert!(matches!(
        run_result,
        Err(SweepError::Operation("claim failed"))
    ));
    assert_eq!(pages_ran.get(), 2);
    assert_eq!(claim_count.get(), 2);
    Ok(())
}

#[tokio::test]
async fn one_claim_never_asks_for_more_than_256() -> Result<(), SweepError> {
    let claim_limits = Rc::new(RefCell::new(Vec::new()));
    let claim_limits_for_claim = Rc::clone(&claim_limits);

    let result = tokio::time::timeout(
        Duration::from_secs(5),
        run(
            1_000,
            || true,
            || 0,
            tokio::time::Instant::now,
            {
                let claim_limits_copy = Rc::clone(&claim_limits_for_claim);
                move |limit: u16| {
                    claim_limits_copy.borrow_mut().push(limit);
                    async move { Ok(Vec::<u32>::new()) }
                }
            },
            move |_lease: u32| async move { Ok(SweepSummary::default()) },
            |_remaining| {},
        ),
    )
    .await;

    let run_result = result.map_err(|_| SweepError::Operation("run timed out"))?;
    run_result?;
    assert_eq!(*claim_limits.borrow(), vec![256]);
    Ok(())
}

#[tokio::test]
async fn writes_are_summed_across_pages() -> Result<(), SweepError> {
    let queue = fake_queue([5, 7, 11]);

    let result = tokio::time::timeout(
        Duration::from_secs(5),
        run(
            2,
            || true,
            || 0,
            tokio::time::Instant::now,
            {
                move |limit: u16| {
                    let queue_copy = Rc::clone(&queue);
                    let leases = claim_from_queue(&queue_copy, limit);
                    async move { Ok(leases) }
                }
            },
            {
                move |lease: u32| async move {
                    Ok(SweepSummary {
                        rows: 99,
                        scopes: 99,
                        resource_writes: u64::from(lease),
                        ..SweepSummary::default()
                    })
                }
            },
            |_remaining| {},
        ),
    )
    .await;

    let run_result = result.map_err(|_| SweepError::Operation("run timed out"))?;
    assert_eq!(
        run_result?,
        SweepSummary {
            resource_writes: 23,
            ..SweepSummary::default()
        }
    );
    Ok(())
}

#[tokio::test]
async fn zero_concurrency_claims_nothing() -> Result<(), SweepError> {
    let claim_count = Cell::new(0);

    let result = tokio::time::timeout(
        Duration::from_secs(5),
        run(
            0,
            || true,
            || 0,
            tokio::time::Instant::now,
            {
                let claim_count_ref = &claim_count;
                move |_limit: u16| {
                    claim_count_ref.set(claim_count_ref.get() + 1);
                    async move { Ok(Vec::<u32>::new()) }
                }
            },
            move |_lease: u32| async move { Ok(SweepSummary::default()) },
            |_remaining| {},
        ),
    )
    .await;

    let run_result = result.map_err(|_| SweepError::Operation("run timed out"))?;
    run_result?;
    assert_eq!(claim_count.get(), 0);
    Ok(())
}

#[tokio::test]
async fn a_write_counter_overflow_wins_and_later_pages_still_finish() -> Result<(), SweepError> {
    let queue = fake_queue(0..3);
    let pages_ran = Cell::new(0_u32);

    let result = tokio::time::timeout(
        Duration::from_secs(5),
        run(
            3,
            || true,
            || 0,
            tokio::time::Instant::now,
            move |limit: u16| {
                let leases = claim_from_queue(&queue, limit);
                async move { Ok(leases) }
            },
            |lease: u32| {
                let pages_ran_ref = &pages_ran;
                async move {
                    if lease == 2 {
                        tokio::task::yield_now().await;
                        tokio::task::yield_now().await;
                    }
                    pages_ran_ref.set(pages_ran_ref.get().saturating_add(1));
                    match lease {
                        0 => Ok(SweepSummary {
                            resource_writes: u64::MAX,
                            ..SweepSummary::default()
                        }),
                        1 => Ok(SweepSummary {
                            resource_writes: 1,
                            ..SweepSummary::default()
                        }),
                        _ => Err(SweepError::Operation("later failure")),
                    }
                }
            },
            |_| {},
        ),
    )
    .await;

    let run_result = result.map_err(|_| SweepError::Operation("run timed out"))?;
    assert!(matches!(
        run_result,
        Err(SweepError::Operation("resource counter overflow"))
    ));
    assert_eq!(pages_ran.get(), 3);
    Ok(())
}

#[tokio::test]
async fn exact_requested_claim_caps_through_scheduler() {
    for (concurrency, want) in [(255, 255), (256, 256), (257, 256), (usize::MAX, 256)] {
        let calls = RefCell::new(Vec::new());
        let result = run(
            concurrency,
            || true,
            || 0,
            tokio::time::Instant::now,
            |limit| {
                calls.borrow_mut().push(limit);
                std::future::ready(Ok(Vec::<u8>::new()))
            },
            |_| std::future::ready(Ok(SweepSummary::default())),
            |_| {},
        )
        .await;
        assert!(result.is_ok());
        assert_eq!(
            *calls.borrow(),
            [want],
            "wrong native cap at concurrency={concurrency}"
        );
    }
}

#[tokio::test]
async fn capped_claims_fill_only_the_remaining_slots() {
    for (concurrency, expected) in [(257, vec![256, 1]), (513, vec![256, 256, 1])] {
        let queue = fake_queue(0..514);
        let calls = RefCell::new(Vec::new());
        let admitted = Cell::new(0usize);
        let mut scheduler = std::pin::pin!(run(
            concurrency,
            || true,
            || 0,
            tokio::time::Instant::now,
            |limit| {
                calls.borrow_mut().push(limit);
                std::future::ready(Ok(claim_from_queue(&queue, limit)))
            },
            |_| {
                admitted.set(admitted.get() + 1);
                std::future::pending::<Result<SweepSummary, SweepError>>()
            },
            |_| {},
        ));
        assert!(futures_util::poll!(&mut scheduler).is_pending());
        assert_eq!(*calls.borrow(), expected);
        assert_eq!(admitted.get(), concurrency);
    }
}

#[tokio::test]
async fn full_admission_never_claims_then_one_free_slot_refills_once_and_cancel_drains() {
    let calls = RefCell::new(Vec::new());
    let completed = RefCell::new(Vec::new());
    let admitted = RefCell::new(Vec::new());
    let cancel = Cell::new(false);
    let (first_tx, first_rx) = tokio::sync::oneshot::channel();
    let (second_tx, second_rx) = tokio::sync::oneshot::channel();
    let mut receivers = [Some(first_rx), Some(second_rx)];
    let mut run = std::pin::pin!(run(
        2,
        || !cancel.get(),
        || 0,
        tokio::time::Instant::now,
        |limit| {
            let mut inner_calls = calls.borrow_mut();
            inner_calls.push(limit);
            std::future::ready(Ok(if inner_calls.len() == 1 {
                vec![0usize, 1usize]
            } else {
                Vec::new()
            }))
        },
        |page| {
            admitted.borrow_mut().push(page);
            let rx = receivers.get_mut(page).and_then(Option::take);
            async move {
                let resolved_rx = rx.ok_or(SweepError::Operation("missing fixture page"))?;
                resolved_rx
                    .await
                    .map_err(|_| SweepError::Operation("fixture completion lost"))?;
                Ok((SweepSummary::default(), false))
            }
        },
        |active| completed.borrow_mut().push(active)
    ));
    assert!(matches!(
        futures_util::poll!(&mut run),
        std::task::Poll::Pending
    ));
    assert_eq!(*calls.borrow(), [2], "full scheduler issued extra claim");
    assert_eq!(*admitted.borrow(), [0, 1]);
    assert!(first_tx.send(()).is_ok());
    assert!(matches!(
        futures_util::poll!(&mut run),
        std::task::Poll::Pending
    ));
    assert_eq!(
        *calls.borrow(),
        [2, 1],
        "exactly one available slot must be claimed"
    );
    assert_eq!(*completed.borrow(), [1]);
    cancel.set(true);
    assert!(second_tx.send(()).is_ok());
    assert!(matches!(
        futures_util::poll!(&mut run),
        std::task::Poll::Ready(Ok(_))
    ));
    assert_eq!(*calls.borrow(), [2, 1], "cancel issued extra claim");
    assert_eq!(*completed.borrow(), [1, 0]);
}

#[tokio::test]
async fn disabled_admission_never_invokes_the_claim_callback() {
    let called = Cell::new(false);
    let result = run(
        257,
        || false,
        || 0,
        tokio::time::Instant::now,
        |_| {
            called.set(true);
            std::future::ready(Ok(Vec::<u8>::new()))
        },
        |_| std::future::ready(Ok(SweepSummary::default())),
        |_| {},
    )
    .await;
    assert!(result.is_ok());
    assert!(!called.get());
}
