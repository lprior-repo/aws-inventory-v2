//! Flux obligations for the shared production Backup decision kernel.

#[path = "../../crates/assessment/src/waste/wbackup04/flux_core.rs"]
mod flux_core;

#[flux::sig(fn(candidate: bool, days: i64, minimum: i64) -> bool[candidate && days >= minimum])]
fn warm_tier_evidence_acceptance_requires_candidate_and_sufficient_window(
    candidate: bool,
    days: i64,
    minimum: i64,
) -> bool {
    flux_core::warm_tier_evidence_is_eligible(candidate, days, minimum)
}

#[flux::sig(fn(candidate: bool, days: i64, minimum: i64) -> bool[!candidate || days < minimum])]
fn warm_tier_evidence_rejects_missing_candidate_or_short_window(
    candidate: bool,
    days: i64,
    minimum: i64,
) -> bool {
    !flux_core::warm_tier_evidence_is_eligible(candidate, days, minimum)
}

#[flux::sig(fn() -> bool[false])]
fn missing_warm_tier_evidence_is_rejected_at_exact_window() -> bool {
    !flux_core::warm_tier_evidence_is_eligible(false, 90, 90)
}

#[flux::sig(fn() -> bool[false])]
fn warm_tier_rejects_day_below_minimum_observation_window() -> bool {
    !flux_core::warm_tier_evidence_is_eligible(true, 89, 90)
}

#[flux::sig(fn() -> bool[true])]
fn warm_tier_accepts_exact_minimum_observation_window() -> bool {
    flux_core::warm_tier_evidence_is_eligible(true, 90, 90)
}

#[flux::sig(fn() -> bool[true])]
fn warm_tier_accepts_day_above_minimum_observation_window() -> bool {
    flux_core::warm_tier_evidence_is_eligible(true, 91, 90)
}

#[flux::sig(fn(bytes: i128) -> bool[bytes >= 0])]
fn warm_tier_accepts_nonnegative_bytes(bytes: i128) -> bool {
    flux_core::quantity_is_nonnegative(bytes)
}

#[flux::sig(fn(bytes: i128) -> bool[bytes < 0])]
fn warm_tier_rejects_negative_bytes(bytes: i128) -> bool {
    !flux_core::quantity_is_nonnegative(bytes)
}

#[flux::sig(fn() -> bool[false])]
fn warm_tier_rejects_negative_byte_quantity() -> bool {
    !flux_core::quantity_is_nonnegative(-1)
}

#[flux::sig(fn(bytes: i128{bytes >= 0}) -> i128{units: 0 <= units && units * 1_073_741_824 <= bytes && bytes < (units + 1) * 1_073_741_824})]
fn warm_tier_byte_to_gib_conversion_is_exact(bytes: i128) -> i128 {
    flux_core::whole_gib_units(bytes)
}

#[flux::sig(fn() -> i128[0])]
fn zero_bytes_convert_to_zero_whole_gib() -> i128 {
    flux_core::whole_gib_units(0)
}

#[flux::sig(fn() -> i128[0])]
fn one_byte_below_gib_converts_to_zero_whole_gib() -> i128 {
    flux_core::whole_gib_units(flux_core::GIB - 1)
}

#[flux::sig(fn() -> i128[1])]
fn exact_gib_converts_to_one_whole_gib() -> i128 {
    flux_core::whole_gib_units(flux_core::GIB)
}

#[flux::sig(fn() -> i128[1])]
fn one_byte_above_gib_converts_to_one_whole_gib() -> i128 {
    flux_core::whole_gib_units(flux_core::GIB + 1)
}

#[flux::sig(fn(rate: i128) -> bool[rate >= 0])]
fn warm_tier_accepts_nonnegative_rate(rate: i128) -> bool {
    flux_core::rate_is_nonnegative(rate)
}

#[flux::sig(fn(rate: i128) -> bool[rate < 0])]
fn warm_tier_rejects_negative_rate(rate: i128) -> bool {
    !flux_core::rate_is_nonnegative(rate)
}

#[flux::sig(fn() -> bool[false])]
fn warm_tier_rejects_negative_rate_value() -> bool {
    !flux_core::rate_is_nonnegative(-1)
}

#[flux::sig(fn(cost: i128, threshold: i128) -> bool[cost > 0 && cost >= threshold])]
fn warm_tier_accepts_positive_cost_at_threshold(cost: i128, threshold: i128) -> bool {
    flux_core::threshold_is_met(cost, threshold)
}

#[flux::sig(fn() -> bool[false])]
fn warm_tier_rejects_one_below_threshold() -> bool {
    !flux_core::threshold_is_met(99, 100)
}

#[flux::sig(fn() -> bool[false])]
fn warm_tier_rejects_zero_cost_even_at_zero_threshold() -> bool {
    !flux_core::threshold_is_met(0, 0)
}

#[flux::sig(fn() -> bool[true])]
fn warm_tier_accepts_exact_threshold() -> bool {
    flux_core::threshold_is_met(100, 100)
}

#[flux::sig(fn() -> bool[true])]
fn warm_tier_accepts_one_above_threshold() -> bool {
    flux_core::threshold_is_met(101, 100)
}

#[flux::sig(fn(cost: i128, threshold: i128) -> bool[cost <= 0 || cost < threshold])]
fn warm_tier_rejects_nonpositive_or_below_threshold_cost(cost: i128, threshold: i128) -> bool {
    !flux_core::threshold_is_met(cost, threshold)
}

#[flux::sig(fn(cold_configured: bool, cleanup_eligible: bool) -> bool[cold_configured && cleanup_eligible])]
fn legal_hold_blocks_cleanup_only_when_both_facts_hold(
    cold_configured: bool,
    cleanup_eligible: bool,
) -> bool {
    flux_core::legal_hold_cleanup_exclusion_applies(cold_configured, cleanup_eligible)
}

#[flux::sig(fn() -> bool[true])]
fn legal_hold_blocks_cleanup_when_both_proven_facts_hold() -> bool {
    flux_core::legal_hold_cleanup_exclusion_applies(true, true)
}

#[flux::sig(fn() -> bool[false])]
fn legal_hold_without_cold_configuration_does_not_claim_blocked_cleanup() -> bool {
    !flux_core::legal_hold_cleanup_exclusion_applies(false, true)
}

#[flux::sig(fn() -> bool[false])]
fn legal_hold_without_cleanup_eligibility_does_not_claim_blocked_cleanup() -> bool {
    !flux_core::legal_hold_cleanup_exclusion_applies(true, false)
}

#[flux::sig(fn() -> bool[false])]
fn legal_hold_without_either_fact_does_not_block_cleanup() -> bool {
    !flux_core::legal_hold_cleanup_exclusion_applies(false, false)
}
