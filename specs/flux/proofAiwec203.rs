//! ID-specific Flux obligations for the production EC2 decision kernel.
//! This imports the deployed module rather than a proof-side implementation.

#[path = "../../crates/assessment/src/waste/wec203_core.rs"]
mod production;

use production::{Classification, EvidenceFacts};

#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> Classification[
    if delta > 0 && delta >= threshold { 0, delta } else { 1, delta }
]))]
fn production_legacy_threshold(delta: i128, threshold: i128) -> Classification {
    production::delta_classification(delta, threshold)
}

#[cfg_attr(flux, flux::sig(fn(hours: i128, limit: i128) -> bool{v: v == (hours >= 0 && hours <= limit)}))]
fn production_quantity_gate(hours: i128, limit: i128) -> bool {
    production::quantity_within_scaled_lookback(hours, limit)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn quantity_at_zero_is_admissible() -> bool {
    production_quantity_gate(0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn quantity_at_limit_is_admissible() -> bool {
    production_quantity_gate(720, 720)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn quantity_over_limit_is_rejected() -> bool {
    production_quantity_gate(721, 720)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_quantity_is_rejected() -> bool {
    production_quantity_gate(-1, 720)
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[0, 10]))]
fn legacy_exact_threshold_is_priced() -> Classification {
    production_legacy_threshold(10, 10)
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[0, 11]))]
fn legacy_one_above_threshold_is_priced() -> Classification {
    production_legacy_threshold(11, 10)
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[1, 9]))]
fn legacy_one_below_threshold_is_not_priced() -> Classification {
    production_legacy_threshold(9, 10)
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[1, 0]))]
fn legacy_zero_delta_is_not_priced() -> Classification {
    production_legacy_threshold(0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[1, -1]))]
fn legacy_negative_delta_is_not_priced() -> Classification {
    production_legacy_threshold(-1, 1)
}

#[cfg_attr(flux, flux::sig(fn(facts: EvidenceFacts, config: production::PolicyConfig, lookback: i128) -> Classification[2, 0]))]
fn burstable_credit_without_authority_stays_unpriced(
    facts: EvidenceFacts,
    config: production::PolicyConfig,
    lookback: i128,
) -> Classification {
    production::burstable_classification(facts, config, lookback)
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[2, 0]))]
fn burstable_positive_credit_cannot_price() -> Classification {
    production::burstable_classification(
        EvidenceFacts {
            credit_hours_scaled: Some(720 * production::MONEY_SCALE),
            credit_cost_scaled: Some(50 * production::MONEY_SCALE),
            ..EvidenceFacts::default()
        },
        production::PolicyConfig {
            required_lookback_hours: 720,
            savings_threshold_scaled: production::MONEY_SCALE,
        },
        720,
    )
}
