use super::{ApiError, Bucket, BucketLimit, PacingState, millis};
use std::time::Duration;
use tokio::time::Instant;

#[test]
fn scheduled_admission_snaps_within_two_ms_tolerance() -> Result<(), ApiError> {
    let base = Instant::now();
    let now = base + Duration::from_millis(3);
    let threshold = base + Duration::from_millis(1);
    for (scheduled, expected) in [
        (Some(threshold), threshold),
        (Some(base + Duration::from_micros(999)), now),
        (Some(base), now),
        (Some(now + Duration::from_millis(5)), now),
        (None, now),
    ] {
        let mut state = PacingState::default();
        state.admit_start(now, scheduled)?;
        assert_eq!(state.last_start, Some(expected));
    }
    Ok(())
}

#[test]
fn millis_truncates_and_clamps_at_u64_max() {
    assert_eq!(millis(Duration::from_micros(1500)), 1);
    assert_eq!(millis(Duration::from_millis(u64::MAX)), u64::MAX);
    assert_eq!(millis(Duration::from_secs(u64::MAX)), u64::MAX);
    assert_eq!(millis(Duration::MAX), u64::MAX);
}

#[test]
fn restart_job_resets_prior_seeded_counters() -> Result<(), ApiError> {
    let mut bucket = Bucket::new(
        Some(8),
        Some(BucketLimit {
            bucket: "prior".to_owned(),
            cooldown_remaining_ms: 7,
            longest_retry_chain_ms: 900,
            requests: 5,
            throttles: 3,
            peak_in_flight: 4,
            in_flight_at_first_throttle: Some(2),
            concurrency_target: Some(12),
        }),
        None,
    );
    let before = bucket.observation("prior");
    assert_eq!(before.requests, 5);
    assert_eq!(before.throttles, 3);
    assert_eq!(before.peak_in_flight, 4);
    assert_eq!(before.longest_retry_chain_ms, 900);
    assert_eq!(before.in_flight_at_first_throttle, Some(2));
    assert_eq!(before.concurrency_target, Some(8));
    assert_eq!(before.cooldown_remaining_ms, 0);
    bucket.restart_job()?;
    let after = bucket.observation("prior");
    assert_eq!(after.requests, 0);
    assert_eq!(after.throttles, 0);
    assert_eq!(after.peak_in_flight, 0);
    assert_eq!(after.longest_retry_chain_ms, 0);
    assert_eq!(after.in_flight_at_first_throttle, None);
    assert_eq!(after.cooldown_remaining_ms, 0);
    assert_eq!(after.concurrency_target, Some(8));
    Ok(())
}

#[test]
fn cooldown_rejects_early_start_without_changing_last_admission() -> Result<(), ApiError> {
    let base = Instant::now();
    let deadline = base + Duration::from_millis(10);
    let mut state = PacingState {
        last_start: Some(base),
        cooldown_until: Some(deadline),
        ..PacingState::default()
    };
    assert!(matches!(
        state.admit_start(base + Duration::from_millis(9), None),
        Err(ApiError::Exhausted(_))
    ));
    assert_eq!(state.last_start, Some(base));
    assert_eq!(state.cooldown_until, Some(deadline));
    state.admit_start(deadline, None)?;
    assert_eq!(state.last_start, Some(deadline));
    Ok(())
}
