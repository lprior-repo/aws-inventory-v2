use super::*;
use proptest::prelude::*;

#[test]
fn first_success_needs_no_loser_feedback() {
    let primary = Race::Primary(3).resolve();
    assert_eq!(primary.result, Ok(3));
    assert_eq!(primary.hedge_result, None);
    let duplicate = Race::Duplicate(5).resolve();
    assert_eq!(duplicate.result, Ok(5));
    assert_eq!(duplicate.hedge_result, Some(Ok(())));
}

#[test]
fn double_failure_returns_primary_and_preserves_duplicate_pressure_in_either_order() {
    let pressure = ApiError::Throttled(String::new());
    for race in [
        Race::<()>::PrimaryFailed(ApiError::Timeout, Err(pressure.clone())),
        Race::DuplicateFailed(pressure.clone(), Err(ApiError::Timeout)),
    ] {
        let outcome = race.resolve();
        assert_eq!(outcome.result, Err(ApiError::Timeout));
        assert_eq!(outcome.hedge_result, Some(Err(pressure.clone())));
        assert_eq!(outcome.primary_error, None);
    }
}

proptest! {
    #[test]
    fn wait_preserves_submillisecond_origin_and_jitter(offset in 0u64..1_000_000, delay in 0u64..1_000_000_000, jitter in 0u64..1000) {
        let now = Instant::now().checked_add(Duration::from_nanos(offset)).ok_or_else(|| TestCaseError::fail("offset overflow"))?;
        let deadline = now.checked_add(Duration::from_nanos(delay)).ok_or_else(|| TestCaseError::fail("delay overflow"))?;
        prop_assert_eq!(wait_at(now,deadline,jitter),jitter.max(delay / 1_000_000));
        prop_assert_eq!(wait_at(deadline,now,jitter),jitter);
    }
}

#[test]
fn hedge_estimator_respects_floor_and_timeout() {
    assert_eq!(next_p99(200, Duration::ZERO, 1), 200);
    assert_eq!(next_p99(2000, Duration::from_secs(3), 2010), 2010);
    assert_eq!(next_p99(2000, Duration::from_secs(2), 3000), 1999);
}
