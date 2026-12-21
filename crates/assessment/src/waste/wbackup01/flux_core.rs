#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

pub const OLD_SNAPSHOT_AGE_DAYS: i64 = 91;

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdmissionGate {
    EvidenceSourceMismatch,
    ObservationIntervalMismatch,
    Publish,
}

#[cfg(not(inventory_verus))]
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

#[cfg(inventory_verus)]
verus! {
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdmissionGate {
    EvidenceSourceMismatch,
    ObservationIntervalMismatch,
    Publish,
}

pub open spec fn admission_gate_spec(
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

pub(super) fn admission_gate(
    eligible: bool,
    source_matches: bool,
    interval_matches: bool,
) -> (result: AdmissionGate)
    ensures result == admission_gate_spec(eligible, source_matches, interval_matches),
{
    if eligible && !source_matches {
        AdmissionGate::EvidenceSourceMismatch
    } else if !interval_matches {
        AdmissionGate::ObservationIntervalMismatch
    } else {
        AdmissionGate::Publish
    }
}
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (expected@ == observed@)))]
pub(super) fn policy_source_matches(expected: &'static str, observed: &str) -> bool {
    expected == observed
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (expected@ == observed@)))]
pub(super) fn policy_source_matches(expected: &'static str, observed: &str) -> bool {
    expected == observed
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == ((observed_at_ms / 86400000) as int >= window_end_day as int && (observed_at_ms / 86400000) as int - window_end_day as int <= evidence_period as int)))]
pub(super) fn observation_interval_matches(
    window_end_day: i64,
    observed_at_ms: u64,
    evidence_period: u64,
) -> bool {
    let observed_day = observed_at_epoch_day(observed_at_ms);
    let elapsed = i128::from(observed_day) - i128::from(window_end_day);
    elapsed >= 0 && elapsed <= i128::from(evidence_period)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => requires created >= i64::MIN && created <= i64::MAX && window_end >= i64::MIN && window_end <= i64::MAX, ensures result == window_end as int - created as int)
)]
#[cfg_attr(
    flux,
    flux::sig(fn(created: i128{created >= -9223372036854775808 && created <= 9223372036854775807}, window_end: i128{window_end >= -9223372036854775808 && window_end <= 9223372036854775807}) -> i128{v: v == window_end - created})
)]
pub(super) fn age_days(created: i128, window_end: i128) -> i128 {
    window_end - created
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == (age >= 0 && age <= i64::MAX as int))
)]
#[cfg_attr(
    flux,
    flux::sig(fn(age: i128) -> bool{v: v == (age >= 0 && age <= 9223372036854775807)})
)]
pub(super) fn age_is_admissible(age: i128) -> bool {
    age >= 0 && age <= 9223372036854775807
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (age as int >= 91)))]
#[cfg_attr(
    flux,
    flux::sig(fn(age: i64) -> bool{v: v == (age >= 91)})
)]
pub(super) fn old_manual_age_meets_threshold(age: i64) -> bool {
    age >= 91
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (age as int >= 91)))]
#[cfg_attr(
    flux,
    flux::sig(fn(age: i64) -> bool{v: v == (age >= 91)})
)]
pub(super) fn unreferenced_ebs_age_meets_threshold(age: i64) -> bool {
    age >= 91
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == observed_at_ms / 86400000)
)]
#[cfg_attr(
    flux,
    flux::sig(fn(observed_at_ms: u64) -> u64{v: v == observed_at_ms / 86400000})
)]
pub(super) fn observed_at_epoch_day(observed_at_ms: u64) -> u64 {
    observed_at_ms / 86400000
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => requires window_end_day >= i64::MIN && window_end_day <= i64::MAX && observed_at_day >= i64::MIN && observed_at_day <= i64::MAX && evidence_period >= 0 && evidence_period <= u64::MAX, ensures result == (
        observed_at_day >= window_end_day
            && observed_at_day - window_end_day <= evidence_period
    ))
)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(window_end_day: i128{window_end_day >= -9223372036854775808 && window_end_day <= 9223372036854775807}, observed_at_day: i128{observed_at_day >= -9223372036854775808 && observed_at_day <= 9223372036854775807}, evidence_period: i128{0 <= evidence_period && evidence_period <= 18446744073709551615}) -> bool{v: v == (observed_at_day >= window_end_day && observed_at_day - window_end_day <= evidence_period)})
)]
pub(super) fn interval_days_valid(
    window_end_day: i128,
    observed_at_day: i128,
    evidence_period: i128,
) -> bool {
    let days_since_window_end = observed_at_day - window_end_day;
    days_since_window_end >= 0 && days_since_window_end <= evidence_period
}
