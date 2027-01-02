use super::*;

fn instant() -> tokio::time::Instant {
    tokio::time::Instant::now()
}

fn record_empty(state: &mut ScheduleState, generation: u64, now: tokio::time::Instant) {
    let version = state.work_version;
    state.record_claim(true, generation, version, now);
}

async fn overlapping_page(
    page: u8,
    parent_done: &tokio::sync::Notify,
    last_done: &std::cell::Cell<bool>,
    produces_child: bool,
) -> Result<(SweepSummary, bool), SweepError> {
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
}

async fn overlapping_claim(
    claims: &std::cell::Cell<u32>,
    parent_done: &tokio::sync::Notify,
    early_refill: &std::cell::Cell<bool>,
    last_done: &std::cell::Cell<bool>,
    produces_child: bool,
) -> Result<Vec<u8>, SweepError> {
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
            |_| overlapping_claim(claims, parent_done, early_refill, last_done, produces_child),
            |page| overlapping_page(page, parent_done, last_done, produces_child),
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
            let claims_ref = &claims;
            move |_| {
                claims_ref.set(claims_ref.get().saturating_add(1));
                let leases = if claims_ref.get() == 1 {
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

#[tokio::test(start_paused = true)]
async fn last_completion_while_empty_claim_is_pending_does_not_hide_new_work() {
    let calls = &std::cell::Cell::new(0_u8);
    let third_ran = &std::cell::Cell::new(false);
    let refill_started = &tokio::sync::Notify::new();
    let drained = &tokio::sync::Notify::new();
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(1),
        run(
            2,
            || true,
            || 0,
            instant,
            |_| async move {
                let claim = calls.get();
                calls.set(claim.saturating_add(1));
                match claim {
                    0 => Ok(vec![0]),
                    1 => {
                        refill_started.notify_one();
                        drained.notified().await;
                        Ok(Vec::new())
                    }
                    2 => Ok(vec![1]),
                    3 | 4 => Ok(Vec::new()),
                    _ => Err(SweepError::Operation("unbounded final probe")),
                }
            },
            |lease| async move {
                if lease == 0 {
                    refill_started.notified().await;
                } else {
                    third_ran.set(true);
                }
                Ok((
                    SweepSummary {
                        resource_writes: 1,
                        ..SweepSummary::default()
                    },
                    false,
                ))
            },
            |remaining| {
                if remaining == 0 {
                    drained.notify_one();
                }
            },
        ),
    )
    .await;
    assert!(
        third_ran.get(),
        "an empty reply that overlapped the final page hid a new lease"
    );
    assert!(matches!(result, Ok(Ok(summary)) if summary.resource_writes == 2));
}
