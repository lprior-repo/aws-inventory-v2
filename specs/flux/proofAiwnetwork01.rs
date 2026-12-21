//! Flux obligations are bound to the production network decision module.
//! Amounts and policy thresholds use p01's 10^10 scaled USD units; the
//! p06 pricing resolver and its scaled-unit conversions remain outside Flux.

#[path = "../../crates/assessment/src/waste/wnetwork01/decision.rs"]
mod decision;

// These obligations exercise the production predicate over arbitrary i128
// values in each policy's strict positive-below-threshold interval.
#[cfg_attr(flux, flux::sig(fn(amount: i128{0 < amount && amount < decision::EIP_POLICY.threshold}) -> bool[false]))]
fn eip_positive_amount_below_threshold_is_rejected(amount: i128) -> bool {
    decision::threshold_met(amount, decision::EIP_POLICY.threshold)
}

#[cfg_attr(flux, flux::sig(fn(amount: i128{amount == decision::EIP_POLICY.threshold}) -> bool[true]))]
fn eip_exact_threshold_is_included(amount: i128) -> bool {
    decision::threshold_met(amount, decision::EIP_POLICY.threshold)
}

#[cfg_attr(flux, flux::sig(fn(amount: i128{amount > decision::EIP_POLICY.threshold}) -> bool[true]))]
fn eip_amount_above_threshold_is_included(amount: i128) -> bool {
    decision::threshold_met(amount, decision::EIP_POLICY.threshold)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn eip_adjacent_amount_below_threshold_is_rejected() -> bool {
    decision::threshold_met(
        decision::EIP_POLICY.threshold - 1,
        decision::EIP_POLICY.threshold,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn eip_adjacent_amount_above_threshold_is_included() -> bool {
    decision::threshold_met(
        decision::EIP_POLICY.threshold + 1,
        decision::EIP_POLICY.threshold,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn eip_zero_amount_is_not_priced() -> bool {
    decision::threshold_met(0, decision::EIP_POLICY.threshold)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn eip_negative_amount_is_not_priced() -> bool {
    decision::threshold_met(-1, decision::EIP_POLICY.threshold)
}

#[cfg_attr(flux, flux::sig(fn(amount: i128{0 < amount && amount < decision::NAT_POLICY.threshold}) -> bool[false]))]
fn nat_positive_amount_below_threshold_is_rejected(amount: i128) -> bool {
    decision::threshold_met(amount, decision::NAT_POLICY.threshold)
}

#[cfg_attr(flux, flux::sig(fn(amount: i128{amount == decision::NAT_POLICY.threshold}) -> bool[true]))]
fn nat_exact_threshold_is_included(amount: i128) -> bool {
    decision::threshold_met(amount, decision::NAT_POLICY.threshold)
}

#[cfg_attr(flux, flux::sig(fn(amount: i128{amount > decision::NAT_POLICY.threshold}) -> bool[true]))]
fn nat_amount_above_threshold_is_included(amount: i128) -> bool {
    decision::threshold_met(amount, decision::NAT_POLICY.threshold)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn nat_adjacent_amount_below_threshold_is_rejected() -> bool {
    decision::threshold_met(
        decision::NAT_POLICY.threshold - 1,
        decision::NAT_POLICY.threshold,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn nat_adjacent_amount_above_threshold_is_included() -> bool {
    decision::threshold_met(
        decision::NAT_POLICY.threshold + 1,
        decision::NAT_POLICY.threshold,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn nat_zero_amount_is_not_priced() -> bool {
    decision::threshold_met(0, decision::NAT_POLICY.threshold)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn nat_negative_amount_is_not_priced() -> bool {
    decision::threshold_met(-1, decision::NAT_POLICY.threshold)
}

// Bind the two refinement domains to the production policy constants, and
// record the scaled-USD boundary values (.005 and .045 USD at 10^10 scale).
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn policy_thresholds_match_scaled_usd_contract() -> bool {
    decision::EIP_POLICY.threshold == 50_000_000
        && decision::NAT_POLICY.threshold == 450_000_000
        && decision::EIP_POLICY.threshold * 200 == 10_000_000_000
        && decision::NAT_POLICY.threshold * 100 == 45_000_000_000
}
