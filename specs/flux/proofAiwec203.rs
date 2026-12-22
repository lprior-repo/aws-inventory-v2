#[path = "../../crates/assessment/src/waste/wec203_core.rs"]
mod production;

use production::{Classification, EvidenceFacts};

#[cfg_attr(flux, flux::sig(fn(delta: i128[@d], threshold: i128[@t]) -> Classification[if d > 0 && d >= t { 0 } else { 1 }, d]))]
fn production_legacy_threshold(delta: i128, threshold: i128) -> Classification {
    production::delta_classification(delta, threshold)
}

#[cfg_attr(flux, flux::sig(fn(hours: i128, limit: i128) -> bool{v: v == (hours >= 0 && hours <= limit)}))]
fn production_quantity_gate(hours: i128, limit: i128) -> bool {
    production::quantity_within_scaled_lookback(hours, limit)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn quantity_at_zero_is_admissible() -> bool {
    production_quantity_gate(0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn quantity_at_limit_is_admissible() -> bool {
    production_quantity_gate(720, 720)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn quantity_over_limit_is_rejected() -> bool {
    production_quantity_gate(721, 720)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn negative_quantity_is_rejected() -> bool {
    production_quantity_gate(-1, 720)
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[0, 10]))]
pub fn legacy_exact_threshold_is_priced() -> Classification {
    production_legacy_threshold(10, 10)
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[0, 11]))]
pub fn legacy_one_above_threshold_is_priced() -> Classification {
    production_legacy_threshold(11, 10)
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[1, 9]))]
pub fn legacy_one_below_threshold_is_not_priced() -> Classification {
    production_legacy_threshold(9, 10)
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[1, 0]))]
pub fn legacy_zero_delta_is_not_priced() -> Classification {
    production_legacy_threshold(0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[1, -1]))]
pub fn legacy_negative_delta_is_not_priced() -> Classification {
    production_legacy_threshold(-1, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[2, 0]))]
pub fn burstable_threshold_unbound_quote_cannot_price() -> Classification {
    production::burstable_classification(
        EvidenceFacts {
            credit_hours_scaled: Some(40 * production::MONEY_SCALE),
            credit_cost_scaled: Some(production::MONEY_SCALE),
            ..EvidenceFacts::default()
        },
        production::PolicyConfig {
            required_lookback_hours: 720,
            savings_threshold_scaled: production::MONEY_SCALE,
        },
        720,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[2, 0]))]
pub fn burstable_positive_unbound_quote_cannot_price() -> Classification {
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
