//! Numeric kernels shared by the Backup classifiers and Flux checks.

#[cfg(inventory_verus)]
use vstd::prelude::*;

pub const OLD_SNAPSHOT_AGE_DAYS: i64 = 91;
pub(super) const MILLIS_PER_DAY: u64 = 86_400_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AdmissionGate {
    EvidenceSourceMismatch,
    ObservationIntervalMismatch,
    Publish,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == if eligible && !source_matches { AdmissionGate::EvidenceSourceMismatch } else if !interval_matches { AdmissionGate::ObservationIntervalMismatch } else { AdmissionGate::Publish }))]
pub(super) fn admission_gate(
    eligible: bool,
    source_matches: bool,
    interval_matches: bool,
) -> AdmissionGate {
    if eligible && !source_matches {
        AdmissionGate::EvidenceSourceMismatch
    } else if !interval_matches {
        AdmissionGate::ObservationIntervalMismatch
    } else {
        AdmissionGate::Publish
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result as int == window_end as int - created as int))]
#[cfg_attr(flux, flux::sig(fn(created: i64, window_end: i64) -> i128[window_end - created]))]
pub(super) fn age_days(created: i64, window_end: i64) -> i128 {
    i128::from(window_end) - i128::from(created)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (0 <= age as int && age as int <= i64::MAX as int)))]
#[cfg_attr(flux, flux::sig(fn(age: i128) -> bool[age >= 0 && age <= i64::MAX as int]))]
pub(super) fn age_is_admissible(age: i128) -> bool {
    age >= 0 && age <= i128::from(i64::MAX)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (age as int >= OLD_SNAPSHOT_AGE_DAYS as int)))]
#[cfg_attr(flux, flux::sig(fn(age: i64) -> bool[age >= 91]))]
pub(super) fn old_manual_age_meets_threshold(age: i64) -> bool {
    age >= OLD_SNAPSHOT_AGE_DAYS
}

#[cfg_attr(flux, flux::sig(fn(age: i64) -> bool[age >= 91]))]
pub(super) fn unreferenced_ebs_age_meets_threshold(age: i64) -> bool {
    old_manual_age_meets_threshold(age)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result as int == observed_at_ms as int / 86400000))]
#[cfg_attr(flux, flux::sig(fn(observed_at_ms: u64) -> u64[observed_at_ms / 86400000]))]
pub(super) fn observed_at_epoch_day(observed_at_ms: u64) -> u64 {
    observed_at_ms / MILLIS_PER_DAY
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result == (observed_at_day as int - window_end_day as int >= 0 && observed_at_day as int - window_end_day as int <= evidence_period as int)))]
#[cfg_attr(flux, flux::sig(fn(window_end_day: i64, observed_at_day: i64, evidence_period: u64) -> bool[observed_at_day as int - window_end_day as int >= 0 && observed_at_day as int - window_end_day as int <= evidence_period as int]))]
pub(super) fn interval_days_valid(
    window_end_day: i64,
    observed_at_day: i64,
    evidence_period: u64,
) -> bool {
    let days_since_window_end = i128::from(observed_at_day) - i128::from(window_end_day);
    days_since_window_end >= 0 && days_since_window_end <= i128::from(evidence_period)
}
