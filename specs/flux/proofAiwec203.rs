#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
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

#[cfg_attr(flux, flux::sig(fn(target: Option<production::InstanceProfile>, facts: EvidenceFacts, config: production::PolicyConfig, lookback: i128) -> Classification[2, 0]))]
fn burstable_credit_classification(
    target: Option<production::InstanceProfile>,
    facts: EvidenceFacts,
    config: production::PolicyConfig,
    lookback: i128,
) -> Classification {
    production::burstable_classification(
        target,
        production::InstanceProfile {
            family: production::Family::Burstable,
            generation: production::Generation::Current,
            size_code: production::SizeCode::Small,
        },
        facts,
        config,
        lookback,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[2, 0]))]
pub fn burstable_positive_credit_remains_unassessed_without_authoritative_coverage()
-> Classification {
    burstable_credit_classification(
        Some(production::InstanceProfile {
            family: production::Family::GeneralPurpose,
            generation: production::Generation::Current,
            size_code: production::SizeCode::Small,
        }),
        EvidenceFacts {
            observation: Some(production::ObservationWindow {
                start_ms: 0,
                end_ms: 2_592_000_000,
            }),
            legacy_cost_scaled: Some(100 * production::MONEY_SCALE),
            target_cost_scaled: Some(130 * production::MONEY_SCALE),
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

#[cfg_attr(flux, flux::sig(fn() -> Classification[2, 0]))]
pub fn burstable_charge_missing_is_not_assessed() -> Classification {
    burstable_credit_classification(
        Some(production::InstanceProfile {
            family: production::Family::GeneralPurpose,
            generation: production::Generation::Current,
            size_code: production::SizeCode::Small,
        }),
        EvidenceFacts {
            credit_hours_scaled: Some(720 * production::MONEY_SCALE),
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
pub fn burstable_target_missing_is_not_assessed() -> Classification {
    burstable_credit_classification(
        None,
        EvidenceFacts::default(),
        production::PolicyConfig {
            required_lookback_hours: 720,
            savings_threshold_scaled: production::MONEY_SCALE,
        },
        720,
    )
}
