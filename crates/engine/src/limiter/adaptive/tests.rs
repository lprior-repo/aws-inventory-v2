use super::*;
use proptest::prelude::*;

#[test]
fn cold_window_doubles_until_first_cut_then_grows_additively() {
    let mut state = AdaptiveState::new(Some(2), true);
    assert!(!state.success());
    state.reset_successes();
    assert!(!state.success());
    assert!(state.success());
    assert_eq!(state.target, Some(4));
    for _ in 0..4 {
        assert_eq!(state.try_acquire(), Some(0));
    }
    assert!(!state.success());
    state.throttle(0);
    assert_eq!(state.target, Some(2));
    assert!(!state.success());
    state.throttle(0);
    assert!(state.success());
    assert_eq!(state.target, Some(3));
    assert_eq!(state.try_acquire(), None);
    state.release();
    assert_eq!(state.try_acquire(), None);
    state.release();
    assert_eq!(state.try_acquire(), Some(1));
}

#[tokio::test]
async fn drop_reopens_capacity_and_wakes_waiter() {
    let window = AdaptiveConcurrency::new(Some(1));
    let permit = window.try_acquire();
    assert!(permit.is_some());
    assert!(window.try_acquire().is_none());
    let notified = window.changed.notified();
    drop(permit);
    assert!(timeout(Duration::from_secs(1), notified).await.is_ok());
    assert_eq!(window.in_flight(), 0);
    assert!(window.try_acquire().is_some());
}

#[test]
fn retry_delay_matches_seeded_draw_and_remaining_deadline() {
    assert_eq!(jitter_ms(42, 7, 2, 500), Ok(358));
    assert_eq!(retry_wait_ms(200, 600, 358), 400);
    assert_eq!(retry_wait_ms(601, 600, 358), 358);
    assert_eq!(jitter_ms(42, 7, u32::MAX, 0), Ok(0));
}

proptest! {
    #[test]
    fn first_cut_learns_from_load_and_rejects_stale_epochs(load in 1usize..512) {
        let mut state = AdaptiveState::new(None, false);
        prop_assert!(!state.success());
        for _ in 0..load {
            prop_assert_eq!(state.try_acquire(), Some(0));
        }
        state.throttle(0);
        let expected = (load.saturating_mul(7) / 10).max(1);
        prop_assert_eq!(state.target, Some(expected));
        for _ in 0..load {
            state.release();
            state.throttle(0);
            prop_assert_eq!(state.target, Some(expected));
        }
        prop_assert_eq!(state.active, 0);
        prop_assert_eq!(state.try_acquire(), Some(1));
    }

    #[test]
    fn jitter_is_replayable_and_bounded(seed: u64, nonce: u64, attempt in 0u32..80, ceiling: u64) {
        let draw = jitter_ms(seed, nonce, attempt, ceiling)?;
        prop_assert_eq!(jitter_ms(seed, nonce, attempt, ceiling), Ok(draw));
        prop_assert!(draw <= ceiling);
        prop_assert!(u128::from(draw) <= 100_u128.wrapping_shl(attempt));
    }
}


mod recovery_simulation {
    use super::super::super::bucket::Bucket;
    use super::super::super::pacing::PacingState;
    use super::super::super::stats::Counters;
    use super::super::super::{AdmissionPolicy, ApiError, RequestClass};
    use super::super::*;

    const BASE_MS: u64 = 100;

    fn adjustable_policy() -> AdmissionPolicy {
        AdmissionPolicy {
            class: RequestClass::Detail,
            throttle_spacing: Some(Duration::from_millis(BASE_MS)),
            pace_from_start: false,
        }
    }

    fn fixed_policy() -> AdmissionPolicy {
        AdmissionPolicy {
            class: RequestClass::Detail,
            throttle_spacing: Some(Duration::from_millis(BASE_MS)),
            pace_from_start: true,
        }
    }

    fn effective_spacing(state: &PacingState, policy: &AdmissionPolicy) -> Duration {
        match policy.throttle_spacing {
            Some(interval) if policy.pace_from_start => interval,
            Some(interval) => interval.max(state.spacing),
            None => state.spacing,
        }
    }

    struct Recovery {
        pre: usize,
        cut: usize,
        successes_to_recover_target: usize,
        virtual_time_to_recover_target_ms: u64,
        spacing_recovery_successes: usize,
        spacing_recovery_virtual_time_ms: u64,
        max_target_during_recovery: usize,
    }

    fn simulate(pre: usize, active: usize, policy: AdmissionPolicy) -> Result<Recovery, ApiError> {
        let mut bucket = Bucket::new(Some(pre), None, None);
        let _permits: Vec<_> = (0..active)
            .map(|_| bucket.concurrency.try_acquire().ok_or(ApiError::Exhausted("acquire failed".into())))
            .collect::<Result<Vec<_>, _>>()?;
        bucket
            .state
            .lock()
            .map_err(|_| ApiError::Permanent("pacing state poisoned".into()))?
            .spacing = Duration::from_millis(BASE_MS);
        let counters = Counters::default();
        bucket.feedback(
            &Result::<(), ApiError>::Err(ApiError::Throttled("simulated".into())),
            &counters,
            &policy,
            0,
        )?;
        let cut = bucket
            .concurrency
            .target()
            .ok_or(ApiError::Exhausted("no target after throttle".into()))?;
        let mut successes = 0usize;
        let mut virtual_ms = 0u64;
        let mut spacing_recovery_successes = 0usize;
        let mut spacing_recovery_virtual_time_ms = 0u64;
        let mut spacing_recovered = effective_spacing(
            &*bucket
                .state
                .lock()
                .map_err(|_| ApiError::Permanent("pacing state poisoned".into()))?,
            &policy,
        ) <= Duration::from_millis(BASE_MS);
        let mut max_target = cut;
        for _ in 0..1_000 {
            let spacing_ms = effective_spacing(
                &*bucket
                    .state
                    .lock()
                    .map_err(|_| ApiError::Permanent("pacing state poisoned".into()))?,
                &policy,
            )
            .as_millis() as u64;
            virtual_ms += spacing_ms;
            successes += 1;
            bucket.feedback(&Result::<(), ApiError>::Ok(()), &counters, &policy, 1)?;
            if !spacing_recovered
                && effective_spacing(
                    &*bucket
                        .state
                        .lock()
                        .map_err(|_| ApiError::Permanent("pacing state poisoned".into()))?,
                    &policy,
                ) <= Duration::from_millis(BASE_MS)
            {
                spacing_recovery_successes = successes;
                spacing_recovery_virtual_time_ms = virtual_ms;
                spacing_recovered = true;
            }
            let target = bucket
                .concurrency
                .target()
                .ok_or(ApiError::Exhausted("no target after success".into()))?;
            max_target = max_target.max(target);
            if target == pre {
                return Ok(Recovery {
                    pre,
                    cut,
                    successes_to_recover_target: successes,
                    virtual_time_to_recover_target_ms: virtual_ms,
                    spacing_recovery_successes,
                    spacing_recovery_virtual_time_ms,
                    max_target_during_recovery: max_target,
                });
            }
        }
        Err(ApiError::Exhausted(
            "target did not recover within 1000 successes".into(),
        ))
    }

    #[test]
    fn recovery_reaches_previous_target_in_finite_successes() -> Result<(), ApiError> {
        for (pre, active) in [(4, 4), (10, 10), (16, 16)] {
            for policy in [adjustable_policy(), fixed_policy()] {
                let r = simulate(pre, active, policy)?;
                let expected: usize = (r.cut..pre).sum();
                assert_eq!(r.successes_to_recover_target, expected);
                assert!(r.successes_to_recover_target > 0);
                assert_eq!(r.max_target_during_recovery, pre);
                assert!(r.virtual_time_to_recover_target_ms > 0);
            }
        }
        Ok(())
    }

    #[test]
    fn adjustable_spacing_recovers_after_one_success_fixed_never_leaves_base()
        -> Result<(), ApiError>
    {
        let adjustable = simulate(16, 16, adjustable_policy())?;
        assert_eq!(adjustable.spacing_recovery_successes, 1);
        assert_eq!(adjustable.spacing_recovery_virtual_time_ms, 2 * BASE_MS);
        let fixed = simulate(16, 16, fixed_policy())?;
        assert_eq!(fixed.spacing_recovery_successes, 0);
        assert_eq!(fixed.spacing_recovery_virtual_time_ms, 0);
        Ok(())
    }

    #[test]
    fn one_cut_per_epoch_and_target_never_exceeds_previous() -> Result<(), ApiError> {
        let mut state = AdaptiveState::new(Some(16), false);
        for _ in 0..16 {
            state.try_acquire();
        }
        state.throttle(0);
        let cut = state.target.ok_or(ApiError::Exhausted("first cut".into()))?;
        assert_eq!(cut, 11);
        state.throttle(0);
        assert_eq!(state.target, Some(cut));
        state.throttle(1);
        assert_eq!(state.target, Some(throttle_target(cut)));
        assert_eq!(state.target, Some(7));
        Ok(())
    }
}
