#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::refined_by(state: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum EnrollmentState {
    #[cfg_attr(flux, flux::variant(EnrollmentState[0]))]
    Enrolled,
    #[cfg_attr(flux, flux::variant(EnrollmentState[1]))]
    NotEnrolled,
    #[cfg_attr(flux, flux::variant(EnrollmentState[2]))]
    Unknown,
}

#[cfg_attr(flux, flux::refined_by(state: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) enum EnrollmentGate {
    #[cfg_attr(flux, flux::variant(EnrollmentGate[0]))]
    Eligible,
    #[cfg_attr(flux, flux::variant(EnrollmentGate[1]))]
    NotEligible,
    #[cfg_attr(flux, flux::variant(EnrollmentGate[2]))]
    ConditionalOnly,
}

#[cfg_attr(flux, flux::refined_by(state: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) enum EnrollmentDisposition {
    #[cfg_attr(flux, flux::variant(EnrollmentDisposition[0]))]
    Eligible,
    #[cfg_attr(flux, flux::variant(EnrollmentDisposition[1]))]
    NotEligible,
    #[cfg_attr(flux, flux::variant(EnrollmentDisposition[2]))]
    ConditionalOnly,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn<SourceDate, EffectiveStart>(
    source_date: SourceDate[@source], rate_effective_start: EffectiveStart[@effective]
) -> (SourceDate[source], EffectiveStart[effective])))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (source_date, rate_effective_start),
))]
pub(super) fn rate_evidence_dates<SourceDate, EffectiveStart>(
    source_date: SourceDate,
    rate_effective_start: EffectiveStart,
) -> (SourceDate, EffectiveStart) {
    (source_date, rate_effective_start)
}

#[cfg_attr(flux, flux::sig(fn(state: EnrollmentState[@s]) -> EnrollmentGate[s]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == match state {
    EnrollmentState::Enrolled => EnrollmentGate::Eligible,
    EnrollmentState::NotEnrolled => EnrollmentGate::NotEligible,
    EnrollmentState::Unknown => EnrollmentGate::ConditionalOnly,
},))]
pub(super) fn enrollment_gate(state: EnrollmentState) -> EnrollmentGate {
    match state {
        EnrollmentState::Enrolled => EnrollmentGate::Eligible,
        EnrollmentState::NotEnrolled => EnrollmentGate::NotEligible,
        EnrollmentState::Unknown => EnrollmentGate::ConditionalOnly,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(state: EnrollmentState[@s]) -> EnrollmentDisposition[s]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == match state {
    EnrollmentState::Enrolled => EnrollmentDisposition::Eligible,
    EnrollmentState::NotEnrolled => EnrollmentDisposition::NotEligible,
    EnrollmentState::Unknown => EnrollmentDisposition::ConditionalOnly,
},))]
pub(super) fn enrollment_disposition(state: EnrollmentState) -> EnrollmentDisposition {
    match enrollment_gate(state) {
        EnrollmentGate::Eligible => EnrollmentDisposition::Eligible,
        EnrollmentGate::NotEligible => EnrollmentDisposition::NotEligible,
        EnrollmentGate::ConditionalOnly => EnrollmentDisposition::ConditionalOnly,
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn instant_key_result(julian_day: i64, second_of_day: i64) -> Option<i64> {
        let multiplied = julian_day as int * 86_400;
        let summed = multiplied + second_of_day as int;
        if i64::MIN as int <= multiplied && multiplied <= i64::MAX as int
            && i64::MIN as int <= summed && summed <= i64::MAX as int {
            Some(summed as i64)
        } else {
            None
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(start: i64, end: i64, outer_start: i64, outer_end: i64) -> bool[(outer_start <= start && start < end && end <= outer_end)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (outer_start <= start && start < end && end <= outer_end),
))]
pub(crate) fn interval_covers(start: i64, end: i64, outer_start: i64, outer_end: i64) -> bool {
    outer_start <= start && start < end && end <= outer_end
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(julian_day: i64[@d], second_of_day: i64[@s]) -> Option<i64[d * 86_400 + s]>[
    -9_223_372_036_854_775_808 <= d * 86_400
        && d * 86_400 <= 9_223_372_036_854_775_807
        && -9_223_372_036_854_775_808 <= d * 86_400 + s
        && d * 86_400 + s <= 9_223_372_036_854_775_807
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == instant_key_result(julian_day, second_of_day),
))]
pub(crate) fn instant_key(julian_day: i64, second_of_day: i64) -> Option<i64> {
    if julian_day < -106_751_991_167_300 {
        return None;
    }
    if julian_day > 106_751_991_167_300 {
        return None;
    }

    let Some(day_seconds) = julian_day.checked_mul(86_400) else {
        return None;
    };
    if second_of_day > 0 {
        let Some(limit) = i64::MAX.checked_sub(second_of_day) else {
            return None;
        };
        if day_seconds > limit {
            return None;
        }
        return day_seconds.checked_add(second_of_day);
    }
    if second_of_day < 0 {
        let Some(limit) = i64::MIN.checked_sub(second_of_day) else {
            return None;
        };
        if day_seconds < limit {
            return None;
        }
        return day_seconds.checked_add(second_of_day);
    }
    Some(day_seconds)
}

#[cfg(test)]
mod tests {
    use super::instant_key;

    #[test]
    fn timestamp_key_accepts_exact_i64_result_boundaries() {
        assert_eq!(instant_key(1_721_426, 0), Some(148_731_206_400));
        assert_eq!(instant_key(5_373_484, 86_399), Some(464_269_103_999));
        assert_eq!(instant_key(0, i64::MIN), Some(i64::MIN));
        assert_eq!(instant_key(0, i64::MAX), Some(i64::MAX));
        assert_eq!(
            instant_key(106_751_991_167_300, 0),
            Some(9_223_372_036_854_720_000)
        );
        assert_eq!(
            instant_key(-106_751_991_167_300, 0),
            Some(-9_223_372_036_854_720_000)
        );
        assert_eq!(instant_key(1, 9_223_372_036_854_689_407), Some(i64::MAX));
        assert_eq!(instant_key(-106_751_991_167_300, -55_808), Some(i64::MIN));
    }

    #[test]
    fn timestamp_key_rejects_intermediate_and_final_overflow_boundaries() {
        assert_eq!(
            instant_key(106_751_991_167_301, -9_223_372_036_854_775_808),
            None
        );
        assert_eq!(
            instant_key(-106_751_991_167_301, 9_223_372_036_854_775_807),
            None
        );
        assert_eq!(instant_key(1, 9_223_372_036_854_689_408), None);
        assert_eq!(instant_key(-106_751_991_167_300, -55_809), None);
    }
}
