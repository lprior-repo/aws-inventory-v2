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

fn throttled_from_16() -> AdaptiveState {
    let mut state = AdaptiveState::new(Some(16), false);
    for _ in 0..16 {
        assert_eq!(state.try_acquire(), Some(0));
    }
    state.throttle(0);
    state
}

#[test]
fn recovery_climbs_fast_to_just_below_throttle_ceiling_then_slow_past_it() {
    let mut state = throttled_from_16();
    assert_eq!(state.target, Some(11));
    for _ in 0..4 {
        assert!(state.success());
    }
    assert_eq!(state.target, Some(15));
    for _ in 0..15 {
        assert!(state.success());
    }
    assert_eq!(state.target, Some(16));
    for _ in 0..16 {
        assert!(state.success());
    }
    assert_eq!(state.target, Some(17));
}

#[test]
fn recovery_reaches_16_in_19_successes_and_17_in_35_successes() {
    let mut state = throttled_from_16();
    let mut count = 0;
    while state.target != Some(16) {
        assert!(state.success());
        count += 1;
    }
    assert_eq!(count, 19);
    let mut count = 0;
    while state.target != Some(17) {
        assert!(state.success());
        count += 1;
    }
    assert_eq!(count, 16);
}

#[test]
fn repeated_throttles_settle_at_same_ceiling_instead_of_oscillating() {
    let mut state = throttled_from_16();
    for _ in 0..35 {
        assert!(state.success());
    }
    assert_eq!(state.target, Some(17));
    for _ in 0..17 {
        state.try_acquire();
    }
    state.throttle(1);
    assert_eq!(state.throttle_ceiling, Some(17));
    assert_eq!(state.target, Some(11));
    for _ in 0..5 {
        assert!(state.success());
    }
    assert_eq!(state.target, Some(16));
    for _ in 0..16 {
        assert!(state.success());
    }
    assert_eq!(state.target, Some(17));
}
