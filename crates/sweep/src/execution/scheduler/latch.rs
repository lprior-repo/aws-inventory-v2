use super::*;

fn instant() -> tokio::time::Instant {
    tokio::time::Instant::now()
}
#[tokio::test(start_paused = true)]
async fn producer_completion_prevents_drain_from_finishing_between_seed_batches() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    let complete = Arc::new(AtomicBool::new(false));
    let empty_claims = Arc::new(AtomicUsize::new(0));
    let task = tokio::spawn(run_with_producer(
        1,
        || true,
        || 0,
        tokio::time::Instant::now,
        {
            let empty_claims = Arc::clone(&empty_claims);
            move |_limit| {
                empty_claims.fetch_add(1, Ordering::Relaxed);
                async { Ok(Vec::<u32>::new()) }
            }
        },
        |_lease| async { Ok(SweepSummary::default()) },
        |_remaining| {},
        {
            let complete = Arc::clone(&complete);
            move || complete.load(Ordering::Acquire)
        },
    ));
    tokio::task::yield_now().await;
    assert!(!task.is_finished());
    assert!(empty_claims.load(Ordering::Relaxed) > 0);
    complete.store(true, Ordering::Release);
    tokio::time::advance(EMPTY_CLAIM_RECHECK_INTERVAL).await;
    assert!(matches!(task.await, Ok(Ok(_))));
}

#[tokio::test(start_paused = true)]
async fn second_seed_batch_failure_is_propagated_instead_of_reporting_drain_success() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let producer_complete = AtomicBool::new(false);
    let seed = async {
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
        Err::<(), _>(SweepError::Operation("second seed batch failed"))
    };
    let drain = run_with_producer(
        1,
        || true,
        || 0,
        tokio::time::Instant::now,
        |_limit| async { Ok(Vec::<u32>::new()) },
        |_lease| async { Ok(SweepSummary::default()) },
        |_remaining| {},
        || producer_complete.load(Ordering::Acquire),
    );
    let result = tokio::try_join!(seed, drain);
    assert!(matches!(
        result,
        Err(SweepError::Operation("second seed batch failed"))
    ));
}

fn record_empty(state: &mut ScheduleState, generation: u64, now: tokio::time::Instant) {
    let version = state.work_version;
    state.record_claim(true, generation, version, now);
}

#[tokio::test(start_paused = true)]
async fn thousand_unproductive_completions_stay_latched_until_final_probe() {
    let mut state = ScheduleState::default();
    record_empty(&mut state, 7, instant());
    for _ in 0..1_000 {
        state.record_page(Ok((SweepSummary::default(), false)), 7, instant(), true);
        assert!(!state.can_claim());
    }
    assert!(!state.can_claim());
}

#[tokio::test(start_paused = true)]
async fn work_available_completion_reopens_claiming() {
    let mut state = ScheduleState::default();
    record_empty(&mut state, 0, instant());
    state.record_page(Ok((SweepSummary::default(), true)), 0, instant(), true);
    assert!(state.can_claim());
}

#[tokio::test(start_paused = true)]
async fn sibling_generation_change_reopens_on_scheduler_turn() {
    let mut state = ScheduleState::default();
    record_empty(&mut state, 3, instant());
    state.refresh_generation(4);
    assert!(state.can_claim());
}

#[tokio::test(start_paused = true)]
async fn generation_change_during_empty_claim_reopens_after_return() {
    let mut state = ScheduleState::default();
    let claim_generation = 11;
    record_empty(&mut state, claim_generation, instant());
    state.refresh_generation(12);
    assert!(state.can_claim());
}

#[tokio::test(start_paused = true)]
async fn expiry_probe_reopens_once_per_interval() {
    let mut state = ScheduleState::default();
    let start = instant();
    record_empty(&mut state, 0, start);
    let after_interval = start + EMPTY_CLAIM_RECHECK_INTERVAL;
    state.record_page(
        Ok((SweepSummary::default(), false)),
        0,
        after_interval,
        true,
    );
    assert!(state.can_claim());
    record_empty(&mut state, 0, after_interval);
    state.record_page(
        Ok((SweepSummary::default(), false)),
        0,
        after_interval,
        true,
    );
    assert!(!state.can_claim());
}

#[tokio::test(start_paused = true)]
async fn overlapping_empty_claim_only_refills_for_new_work_before_the_last_page() {
    for produces_child in [false, true] {
        let claims = &std::cell::Cell::new(0_u32);
        let parent_done = &tokio::sync::Notify::new();
        let last_done = &std::cell::Cell::new(false);
        let early_refill = &std::cell::Cell::new(false);
        let result = run(
            3,
            || true,
            || 0,
            instant,
            |_| async move {
                claims.set(claims.get().saturating_add(1));
                match claims.get() {
                    1 => Ok(vec![1, 2]),
                    2 => {
                        parent_done.notified().await;
                        Ok(Vec::new())
                    }
                    3 => {
                        early_refill.set(!last_done.get());
                        Ok(if produces_child { vec![3] } else { Vec::new() })
                    }
                    _ => Ok(Vec::new()),
                }
            },
            |page| async move {
                if page == 1 {
                    parent_done.notify_one();
                } else if page == 2 {
                    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                    last_done.set(true);
                }
                Ok((
                    SweepSummary {
                        resource_writes: 1,
                        ..SweepSummary::default()
                    },
                    page == 1 && produces_child,
                ))
            },
            |_| {},
        )
        .await;
        assert_eq!(early_refill.get(), produces_child);
        assert_eq!(
            result.map(|summary| summary.resource_writes).ok(),
            Some(2 + u64::from(produces_child))
        );
        if !produces_child {
            assert_eq!(claims.get(), 3);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn empty_in_flight_set_gets_a_final_claim() {
    let claims = std::cell::Cell::new(0_u32);
    let result = run(
        2,
        || true,
        || 0,
        tokio::time::Instant::now,
        {
            let claims = &claims;
            move |_| {
                claims.set(claims.get().saturating_add(1));
                let leases = if claims.get() == 1 {
                    vec![1_u8]
                } else {
                    Vec::new()
                };
                std::future::ready(Ok(leases))
            }
        },
        |_| std::future::ready(Ok((SweepSummary::default(), false))),
        |_| {},
    )
    .await;
    assert!(result.is_ok());
    assert_eq!(claims.get(), 3);
}
