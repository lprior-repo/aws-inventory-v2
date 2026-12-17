#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AgeResult {
    Eligible,
    MissingTimestamp,
    InvalidTimestamp,
    ClockBeforeCreation,
    WithinGracePeriod,
}

#[cfg_attr(flux, flux::sig(fn(present: bool, created: i64, evaluated: i64) -> bool[present && created >= 0 && evaluated >= created]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == (present && created >= 0 && evaluated >= created),))]
fn valid_interval(present: bool, created: i64, evaluated: i64) -> bool {
    present && created >= 0 && evaluated >= created
}

#[cfg_attr(flux, flux::sig(fn(elapsed: i128, minimum: i128) -> bool[elapsed >= minimum]))]
#[cfg_attr(inventory_verus, verus_spec(reached => ensures reached == (elapsed >= minimum),))]
fn reached_threshold(elapsed: i128, minimum: i128) -> bool {
    elapsed >= minimum
}

#[cfg_attr(inventory_verus, verus_spec(age_passes => ensures
    age_passes == (created_present
        && (created_ms as int) >= 0
        && (evaluated_ms as int) >= (created_ms as int)
        && (evaluated_ms as int) - (created_ms as int) >= policy_ms as int),
))]
pub(crate) fn age_passes(
    policy_ms: u64,
    created_present: bool,
    created_ms: i64,
    evaluated_ms: i64,
) -> bool {
    if !valid_interval(created_present, created_ms, evaluated_ms) {
        return false;
    }
    match evaluated_ms.checked_sub(created_ms) {
        Some(age) => reached_threshold(i128::from(age), i128::from(policy_ms)),
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_spec(classify_age => ensures
    match created {
        None => classify_age == AgeResult::MissingTimestamp,
        Some(created_ms) if created_ms < 0 || evaluated_ms < 0 => classify_age == AgeResult::InvalidTimestamp,
        Some(created_ms) if evaluated_ms < created_ms => classify_age == AgeResult::ClockBeforeCreation,
        Some(created_ms) if (evaluated_ms as int) - (created_ms as int) >= policy_ms as int => classify_age == AgeResult::Eligible,
        Some(_) => classify_age == AgeResult::WithinGracePeriod,
    },
))]
pub(crate) fn classify_age(policy_ms: u64, created: Option<i64>, evaluated_ms: i64) -> AgeResult {
    match created {
        None => AgeResult::MissingTimestamp,
        Some(created_ms) if created_ms < 0 || evaluated_ms < 0 => AgeResult::InvalidTimestamp,
        Some(created_ms) if evaluated_ms < created_ms => AgeResult::ClockBeforeCreation,
        Some(created_ms) if age_passes(policy_ms, true, created_ms, evaluated_ms) => {
            AgeResult::Eligible
        }
        Some(_) => AgeResult::WithinGracePeriod,
    }
}

#[cfg(kani)]
mod proofs {
    use super::{AgeResult, age_passes, classify_age};
    use crate::evidence::e04::{AgePolicy, MAX_AGE_WINDOW_MS};

    #[kani::proof]
    fn missing_creation_timestamp_is_always_rejected() {
        let policy: u64 = kani::any();
        let evaluated: i64 = kani::any();
        let result = classify_age(policy, None, evaluated);
        assert_eq!(result, AgeResult::MissingTimestamp);
        assert!(!age_passes(policy, false, 0, evaluated));
        kani::cover!(policy == 0, "zero policy still requires creation evidence");
        kani::cover!(
            policy == u64::MAX,
            "maximum symbolic policy cannot pass missing evidence"
        );
    }

    #[kani::proof]
    fn exact_threshold_is_inclusive_for_bounded_nonnegative_timestamps() {
        let policy: u64 = kani::any();
        kani::assume(policy <= 31_536_000_000);
        let created: i64 = kani::any();
        kani::assume(created >= 0 && created <= i64::MAX - policy as i64);
        let evaluated = created + policy as i64;
        assert_eq!(
            classify_age(policy, Some(created), evaluated),
            AgeResult::Eligible
        );
        kani::cover!(policy == 0, "zero grace threshold included");
        kani::cover!(
            policy == 31_536_000_000,
            "maximum allowed grace threshold included"
        );
    }

    #[kani::proof]
    fn negative_timestamps_and_future_creation_are_never_accepted() {
        let policy: u64 = kani::any();
        kani::assume(policy <= 31_536_000_000);
        let created: i64 = kani::any();
        let evaluated: i64 = kani::any();
        kani::assume(created < 0 || evaluated < 0);
        let result = classify_age(policy, Some(created), evaluated);
        assert_eq!(result, AgeResult::InvalidTimestamp);
        kani::cover!(
            created == -1 && evaluated == 0,
            "negative creation time rejected"
        );
        kani::cover!(
            created == 0 && evaluated == -1,
            "negative evaluation time rejected"
        );
    }

    #[kani::proof]
    fn future_creation_is_held_without_becoming_eligible() {
        let policy: u64 = kani::any();
        kani::assume(policy <= 31_536_000_000);
        let created: i64 = kani::any();
        kani::assume(created > 0);
        let evaluated: i64 = kani::any();
        kani::assume(evaluated >= 0 && evaluated < created);
        assert_eq!(
            classify_age(policy, Some(created), evaluated),
            AgeResult::ClockBeforeCreation
        );
        assert!(!age_passes(policy, true, created, evaluated));
        kani::cover!(
            created == 1 && evaluated == 0,
            "immediately future creation is reachable"
        );
        kani::cover!(policy == 0, "zero policy cannot admit future creation");
    }

    #[kani::proof]
    fn adjacent_older_value_is_held_when_policy_is_positive() {
        let policy: u64 = kani::any();
        kani::assume(policy > 0 && policy <= 31_536_000_000);
        let created: i64 = kani::any();
        kani::assume(created >= 0 && created <= i64::MAX - policy as i64);
        let evaluated = created + policy as i64 - 1;
        assert!(!age_passes(policy, true, created, evaluated));
        assert_eq!(
            classify_age(policy, Some(created), evaluated),
            AgeResult::WithinGracePeriod
        );
        kani::cover!(policy == 1, "immediately adjacent threshold case reachable");
    }

    #[kani::proof]
    fn age_policy_rejects_values_above_the_supported_bound() {
        let policy: u64 = kani::any();
        kani::assume(policy > MAX_AGE_WINDOW_MS);
        assert!(AgePolicy::new(policy).is_err());
        kani::cover!(
            policy == MAX_AGE_WINDOW_MS + 1,
            "first unsupported age policy is reachable"
        );
        kani::cover!(
            policy == u64::MAX,
            "maximum unsupported age policy is reachable"
        );
    }

    #[kani::proof]
    fn adjacent_newer_value_is_eligible_when_representable() {
        let policy: u64 = kani::any();
        kani::assume(policy <= 31_536_000_000);
        let created: i64 = kani::any();
        kani::assume(created >= 0 && created <= i64::MAX - policy as i64 - 1);
        let evaluated = created + policy as i64 + 1;
        assert!(age_passes(policy, true, created, evaluated));
        assert_eq!(
            classify_age(policy, Some(created), evaluated),
            AgeResult::Eligible
        );
        kani::cover!(
            policy == 0,
            "one millisecond above zero threshold is reachable"
        );
        kani::cover!(
            policy == 31_536_000_000,
            "one millisecond above maximum supported threshold is reachable"
        );
    }
}
