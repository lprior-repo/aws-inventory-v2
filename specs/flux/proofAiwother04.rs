#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wother04/flux_core.rs"]
mod production;

#[cfg_attr(flux, flux::sig(fn(days: i128) -> bool{v: v == (days >= 30)}))]
pub fn workspace_threshold_matches_production_for_all_days(days: i128) -> bool {
    production::threshold_met(days)
}

#[cfg_attr(flux, flux::sig(fn(days: i128) -> bool{v: v == (days >= 30)}))]
pub fn directory_threshold_matches_production_for_all_days(days: i128) -> bool {
    production::threshold_met(days)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn workspace_exact_threshold_is_inclusive() -> bool {
    production::threshold_met(30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn workspace_one_day_below_threshold_is_rejected() -> bool {
    production::threshold_met(29)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn workspace_negative_days_are_rejected() -> bool {
    production::threshold_met(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn directory_exact_threshold_is_inclusive() -> bool {
    production::threshold_met(30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn directory_one_day_below_threshold_is_rejected() -> bool {
    production::threshold_met(29)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn directory_negative_days_are_rejected() -> bool {
    production::threshold_met(-1)
}

#[cfg_attr(flux, flux::sig(fn(hours: i128, rate: i128) -> bool{v: v == (hours >= 0 && rate >= 0)}))]
pub fn workspace_rates_are_admissible_exactly_for_nonnegative_inputs(
    hours: i128,
    rate: i128,
) -> bool {
    production::workspace_rates_admissible(hours, rate)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn workspace_all_missing_inputs_are_missing_quantity() -> bool {
    production::workspace_rate_state(false, 0, false, 0) == 0
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn workspace_missing_quantity_has_its_own_gate_state() -> bool {
    production::workspace_rate_state(false, 0, true, 1) == 0
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn workspace_missing_rate_has_its_own_gate_state() -> bool {
    production::workspace_rate_state(true, 1, false, 0) == 1
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn workspace_missing_quantity_precedes_missing_rate() -> bool {
    production::workspace_rate_state(false, 0, false, 0) == 0
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn workspace_negative_quantity_or_rate_is_inadmissible() -> bool {
    production::workspace_rate_state(true, -1, true, 1) == 2
        && production::workspace_rate_state(true, 1, true, -1) == 2
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn workspace_zero_quantity_and_rate_remain_valid_inputs() -> bool {
    production::workspace_rate_state(true, 0, true, 0) == 3
}

#[cfg_attr(flux, flux::sig(fn(hours: i128, rate: i128) -> Option<i128[hours * rate]>))]
pub fn workspace_checked_product_preserves_quantity_times_rate(
    hours: i128,
    rate: i128,
) -> Option<i128> {
    production::checked_mul(hours, rate)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn workspace_representable_product_at_i128_max_is_preserved() -> bool {
    match production::checked_mul(i128::MAX, 1) {
        Some(product) => product == i128::MAX,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn workspace_product_underflow_at_i128_min_is_unavailable() -> bool {
    production::checked_mul(i128::MIN, -1).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn workspace_product_overflow_at_i128_max_is_unavailable() -> bool {
    production::checked_mul(i128::MAX, 2).is_none()
}

#[cfg_attr(flux, flux::sig(fn(present: bool, dependency_count: i128) -> u8{v: v == if present { if dependency_count < 0 { 1 } else if dependency_count > 0 { 2 } else { 3 } } else { 0 }}))]
pub fn directory_dependency_state_is_exact_for_all_evidence(
    present: bool,
    dependencies: i128,
) -> u8 {
    production::directory_dependency_state(present, dependencies)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn directory_missing_dependency_scope_is_unknown() -> bool {
    production::directory_dependency_state(false, 0) == 0
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn directory_negative_dependency_count_is_adverse() -> bool {
    production::directory_dependency_state(true, -1) == 1
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn directory_active_dependency_excludes_finding() -> bool {
    production::directory_dependency_state(true, 1) == 2
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn directory_zero_dependencies_permit_price_gate() -> bool {
    production::directory_dependency_state(true, 0) == 3
}

#[cfg_attr(flux, flux::sig(fn(fee: i128) -> bool{v: v == (fee >= 0)}))]
pub fn directory_fee_admissibility_matches_nonnegative_price_domain(fee: i128) -> bool {
    production::directory_fee_admissible(fee)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn directory_zero_fee_never_becomes_priceable() -> bool {
    !production::directory_priceable(30, 0, 0, true)
}

#[cfg_attr(flux, flux::sig(fn(days: i128, fee: i128, dependencies: i128, edition_matches: bool) -> bool{v: v == (days >= 30 && fee > 0 && dependencies <= 0 && edition_matches)}))]
pub fn directory_price_gate_is_exact_for_all_evidence_and_rate_values(
    days: i128,
    fee: i128,
    dependencies: i128,
    edition_matches: bool,
) -> bool {
    production::directory_priceable(days, fee, dependencies, edition_matches)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn directory_one_above_threshold_with_bound_edition_is_priceable() -> bool {
    production::directory_priceable(31, 1, 0, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn directory_exact_threshold_with_bound_edition_is_priceable() -> bool {
    production::directory_priceable(30, 1, 0, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn directory_wrong_edition_is_not_priceable() -> bool {
    production::directory_priceable(31, 1, 0, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn directory_positive_dependency_count_is_not_priceable() -> bool {
    !production::directory_priceable(31, 1, 1, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn directory_negative_dependency_keeps_existing_raw_contract() -> bool {
    production::directory_priceable(31, 1, -1, true)
}
