#![forbid(unsafe_code)]

#[cfg(flux)]
extern crate flux_core;

#[path = "../../crates/assessment/src/waste/wml01/decision.rs"]
mod decision;

#[cfg_attr(flux, flux::sig(fn() -> Option<u64>[Some(3)]))]
pub fn required_minimum_for_p95_two() -> Option<u64> {
    decision::required_minimum_replicas(2)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<u64>[Some(4)]))]
pub fn required_minimum_for_p95_three() -> Option<u64> {
    decision::required_minimum_replicas(3)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<u64>[None]))]
pub fn negative_concurrency_has_no_required_minimum() -> Option<u64> {
    decision::required_minimum_replicas(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128>[Some(2)]))]
pub fn complete_p95_uses_nearest_rank() -> Option<i128> {
    let mut samples = [Some(0i128); decision::OBSERVATION_DAYS];
    samples[28] = Some(2);
    samples[29] = Some(100);
    decision::complete_daily_p95(&samples)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128>[None]))]
pub fn incomplete_p95_has_no_value() -> Option<i128> {
    let mut samples = [Some(2i128); decision::OBSERVATION_DAYS];
    samples[17] = None;
    decision::complete_daily_p95(&samples)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<bool>[Some(true)]))]
pub fn complete_zero_invocations_match_idle() -> Option<bool> {
    decision::daily_invocations_are_complete_and_zero(&[Some(0); decision::OBSERVATION_DAYS])
}

#[cfg_attr(flux, flux::sig(fn() -> Option<bool>[None]))]
pub fn missing_invocation_day_is_not_assessed() -> Option<bool> {
    let mut samples = [Some(0i128); decision::OBSERVATION_DAYS];
    samples[29] = None;
    decision::daily_invocations_are_complete_and_zero(&samples)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<bool>[Some(false)]))]
pub fn one_invocation_prevents_idle_match() -> Option<bool> {
    let mut samples = [Some(0i128); decision::OBSERVATION_DAYS];
    samples[0] = Some(1);
    decision::daily_invocations_are_complete_and_zero(&samples)
}
