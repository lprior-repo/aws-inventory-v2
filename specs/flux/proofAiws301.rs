#[path = "../../crates/assessment/src/waste/ws301/flux_core.rs"]
mod flux_core;
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;

#[cfg_attr(flux, flux::sig(fn() -> i128{v: v == 0}))]
fn bytes_just_below_one_gib_round_down() -> i128 {
    flux_core::size_gib(536_870_911)
}

#[cfg_attr(flux, flux::sig(fn() -> i128{v: v == 1}))]
fn exact_one_gib_is_one_gib_month_unit() -> i128 {
    flux_core::size_gib(1_073_741_824)
}

#[cfg_attr(flux, flux::sig(fn() -> i128{v: v == 1}))]
fn byte_above_one_gib_does_not_round_up() -> i128 {
    flux_core::size_gib(1_073_741_825)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>))]
fn sub_gib_bytes_produce_no_whole_gib_savings() -> Option<i128> {
    flux_core::monthly_delta(536_870_911, 230_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[1150000000]>))]
fn five_gib_at_scaled_usd_0023_monthly_rate_is_exact() -> Option<i128> {
    flux_core::monthly_delta(5_368_709_120, 230_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v}))]
fn overflowing_monthly_savings_are_not_a_fabricated_amount() -> bool {
    flux_core::monthly_delta(i128::MAX, i128::MAX).is_none()
}

#[cfg_attr(flux, flux::sig(fn(delta: i128{delta == 100}, threshold: i128{threshold == 100}) -> bool{v: v == (delta > 0 && delta >= threshold)}))]
fn savings_at_exact_positive_threshold_are_admitted(delta: i128, threshold: i128) -> bool {
    micros::meets_threshold(delta, threshold)
}

#[cfg_attr(flux, flux::sig(fn(delta: i128{delta == 99}, threshold: i128{threshold == 100}) -> bool{v: v == !(delta > 0 && delta >= threshold)}))]
fn savings_one_scaled_unit_below_threshold_are_rejected(delta: i128, threshold: i128) -> bool {
    !micros::meets_threshold(delta, threshold)
}

#[cfg_attr(flux, flux::sig(fn(delta: i128{delta == 0}, threshold: i128{threshold == 0}) -> bool{v: v == !(delta > 0 && delta >= threshold)}))]
fn zero_savings_never_becomes_a_billing_finding(delta: i128, threshold: i128) -> bool {
    !micros::meets_threshold(delta, threshold)
}

#[cfg_attr(flux, flux::sig(fn(delta: i128{delta == -1}, threshold: i128{threshold == -1}) -> bool{v: v == !(delta > 0 && delta >= threshold)}))]
fn negative_delta_never_becomes_a_billing_finding(delta: i128, threshold: i128) -> bool {
    !micros::meets_threshold(delta, threshold)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 0}))]
fn abandoned_parts_at_exact_lookback_with_valid_rate_reach_pricing() -> u8 {
    flux_core::abandoned_gate(1_073_741_824, 2, true, 30, 30, true, 230_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 0}))]
fn age_above_lookback_remains_eligible() -> u8 {
    flux_core::abandoned_gate(1_073_741_824, 2, true, 31, 30, true, 230_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 5}))]
fn invalid_rate_precedes_missing_rate_and_age_checks() -> u8 {
    flux_core::abandoned_gate(1_073_741_824, 2, true, 30, 30, false, -1)
}
#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 7}))]
fn one_day_below_lookback_is_not_eligible() -> u8 {
    flux_core::abandoned_gate(1_073_741_824, 2, true, 29, 30, true, 230_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 2}))]
fn zero_incomplete_bytes_are_not_eligible() -> u8 {
    flux_core::abandoned_gate(0, 2, true, 30, 30, true, 230_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 1}))]
fn negative_incomplete_bytes_are_not_credible() -> u8 {
    flux_core::abandoned_gate(-1, 2, true, 30, 30, true, 230_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 3}))]
fn missing_storage_class_is_unassessed() -> u8 {
    flux_core::abandoned_gate(1_073_741_824, 0, true, 30, 30, true, 230_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 4}))]
fn non_standard_storage_is_not_eligible() -> u8 {
    flux_core::abandoned_gate(1_073_741_824, 1, true, 30, 30, true, 230_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 6}))]
fn missing_part_age_is_unassessed() -> u8 {
    flux_core::abandoned_gate(1_073_741_824, 2, false, 0, 30, true, 230_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 1}))]
fn negative_part_age_is_not_credible() -> u8 {
    flux_core::abandoned_gate(1_073_741_824, 2, true, -1, 30, true, 230_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 5}))]
fn negative_monthly_rate_is_unassessed() -> u8 {
    flux_core::abandoned_gate(1_073_741_824, 2, true, 30, 30, true, -1)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 8}))]
fn missing_monthly_rate_is_unassessed() -> u8 {
    flux_core::abandoned_gate(1_073_741_824, 2, true, 30, 30, false, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 0}))]
fn observed_abort_rule_excludes_policy_gap() -> u8 {
    flux_core::policy_gap_outcome(1)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 2}))]
fn absent_abort_rule_with_upload_older_than_seven_days_is_the_unpriced_policy_gap() -> u8 {
    flux_core::policy_gap_outcome(5)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 0}))]
fn upload_exactly_seven_days_old_is_not_a_policy_gap() -> u8 {
    flux_core::policy_gap_outcome(4)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 0}))]
fn no_incomplete_upload_is_not_a_policy_gap() -> u8 {
    flux_core::policy_gap_outcome(3)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 3}))]
fn absent_abort_rule_without_upload_age_is_not_assessed() -> u8 {
    flux_core::policy_gap_outcome(2)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 1}))]
fn unknown_abort_rule_is_not_a_confirmed_policy_gap() -> u8 {
    flux_core::policy_gap_outcome(0)
}

#[cfg_attr(flux, flux::sig(fn() -> u8{v: v == 4}))]
fn invalid_upload_age_quantity_is_invalid() -> u8 {
    flux_core::policy_gap_outcome(6)
}
