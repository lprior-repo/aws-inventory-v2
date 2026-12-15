use super::*;

fn instant() -> tokio::time::Instant {
    tokio::time::Instant::now()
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
        state.record_page(
            Ok((SweepSummary::default(), false)),
            7,
            instant(),
            true,
        );
        assert!(!state.can_claim());
    }
    assert!(!state.can_claim());
}

#[tokio::test(start_paused = true)]
async fn work_available_completion_reopens_claiming() {
    let mut state = ScheduleState::default();
    record_empty(&mut state, 0, instant());
    state.record_page(
        Ok((SweepSummary::default(), true)),
        0,
        instant(),
        true,
    );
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
