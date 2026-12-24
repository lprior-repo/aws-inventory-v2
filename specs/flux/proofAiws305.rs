#[path = "../../crates/assessment/src/waste/ws305/flux_core.rs"]
mod flux_core;

use flux_core::{
    REPLICATION_THRESHOLD_CENTS, TRANSITION_THRESHOLD_CENTS, amount_reaches_threshold,
    lookback_elapsed, monthly_charge_cents, replication_cleanup_eligible,
    transition_evidence_eligible,
};

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn max_negative_product_boundary_is_assessed() -> bool {
    monthly_charge_cents(i128::MIN, 1).is_some()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn replication_product_overflow_is_not_assessed() -> bool {
    monthly_charge_cents(i128::MIN, -1).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn transition_exact_threshold_is_priced() -> bool {
    amount_reaches_threshold(TRANSITION_THRESHOLD_CENTS, true, TRANSITION_THRESHOLD_CENTS)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn transition_one_cent_below_is_not_priced() -> bool {
    amount_reaches_threshold(
        TRANSITION_THRESHOLD_CENTS - 1,
        true,
        TRANSITION_THRESHOLD_CENTS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn transition_one_cent_above_is_priced() -> bool {
    amount_reaches_threshold(
        TRANSITION_THRESHOLD_CENTS + 1,
        true,
        TRANSITION_THRESHOLD_CENTS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn replication_exact_threshold_is_priced() -> bool {
    amount_reaches_threshold(
        REPLICATION_THRESHOLD_CENTS,
        true,
        REPLICATION_THRESHOLD_CENTS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn replication_one_cent_below_is_not_priced() -> bool {
    amount_reaches_threshold(
        REPLICATION_THRESHOLD_CENTS - 1,
        true,
        REPLICATION_THRESHOLD_CENTS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn replication_one_cent_above_is_priced() -> bool {
    amount_reaches_threshold(
        REPLICATION_THRESHOLD_CENTS + 1,
        true,
        REPLICATION_THRESHOLD_CENTS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn transition_missing_charge_is_not_priced() -> bool {
    !amount_reaches_threshold(
        TRANSITION_THRESHOLD_CENTS,
        false,
        TRANSITION_THRESHOLD_CENTS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn replication_missing_charge_is_not_priced() -> bool {
    !amount_reaches_threshold(
        REPLICATION_THRESHOLD_CENTS,
        false,
        REPLICATION_THRESHOLD_CENTS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn transition_zero_charge_is_not_priced() -> bool {
    !amount_reaches_threshold(0, true, TRANSITION_THRESHOLD_CENTS)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn replication_negative_charge_is_not_priced() -> bool {
    !amount_reaches_threshold(-1, true, REPLICATION_THRESHOLD_CENTS)
}

#[cfg_attr(flux, flux::sig(fn(amount: i128, threshold: i128) -> bool[true]))]
fn transition_decision_is_exact_for_all_signed_amounts_and_thresholds(
    amount: i128,
    threshold: i128,
) -> bool {
    amount_reaches_threshold(amount, true, threshold) == (amount > 0 && amount >= threshold)
}

#[cfg_attr(flux, flux::sig(fn(amount: i128, threshold: i128) -> bool[true]))]
fn transition_missing_charge_is_always_rejected(amount: i128, threshold: i128) -> bool {
    !amount_reaches_threshold(amount, false, threshold)
}

#[cfg_attr(flux, flux::sig(fn(amount: i128, threshold: i128) -> bool[true]))]
fn replication_decision_is_exact_for_all_signed_amounts_and_thresholds(
    amount: i128,
    threshold: i128,
) -> bool {
    amount_reaches_threshold(amount, true, threshold) == (amount > 0 && amount >= threshold)
}

#[cfg_attr(flux, flux::sig(fn(amount: i128, threshold: i128) -> bool[true]))]
fn replication_missing_charge_is_always_rejected(amount: i128, threshold: i128) -> bool {
    !amount_reaches_threshold(amount, false, threshold)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn transition_below_lookback_cannot_become_eligible() -> bool {
    !lookback_elapsed(29, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn replication_below_lookback_cannot_become_eligible() -> bool {
    !lookback_elapsed(29, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn transition_exact_lookback_is_eligible_for_timing() -> bool {
    lookback_elapsed(30, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn replication_exact_lookback_is_eligible_for_timing() -> bool {
    lookback_elapsed(30, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn replication_above_lookback_is_eligible_for_timing() -> bool {
    lookback_elapsed(31, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn transition_unobserved_or_protected_evidence_is_rejected() -> bool {
    !transition_evidence_eligible(false, false, false)
        && !transition_evidence_eligible(true, true, false)
        && !transition_evidence_eligible(true, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn observed_unprotected_transition_evidence_is_eligible() -> bool {
    transition_evidence_eligible(true, false, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn replication_nonexclusive_or_protected_evidence_is_rejected() -> bool {
    !replication_cleanup_eligible(false, true, false, false)
        && !replication_cleanup_eligible(true, false, true, false)
        && !replication_cleanup_eligible(true, true, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exclusive_unprotected_replication_destination_is_eligible() -> bool {
    replication_cleanup_eligible(true, true, false, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn unconfigured_replication_is_never_cleanup_eligible() -> bool {
    !replication_cleanup_eligible(false, true, false, false)
}

#[cfg_attr(flux, flux::sig(fn(configured: bool, replication_only: bool, protected: bool, retained: bool) -> bool[
    (configured && replication_only && !protected && !retained) == (configured && replication_only && !protected && !retained)
]))]
fn replication_decision_is_exact_for_every_evidence_combination(
    configured: bool,
    replication_only: bool,
    protected: bool,
    retained: bool,
) -> bool {
    replication_cleanup_eligible(configured, replication_only, protected, retained)
        == (configured && replication_only && !protected && !retained)
}
