#![forbid(unsafe_code)]

#[cfg(flux)]
extern crate flux_core;

#[path = "../../crates/assessment/src/waste/wother05/flux_core.rs"]
mod other_flux_core;

use other_flux_core::{CheckId, NotAssessedReason, ResourceKind};

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_rate_unit_is_supported() -> bool {
    other_flux_core::supports_unit_rate(CheckId::UnusedDmsInstance)
}

// No pipeline-month unit exists in the indexed resolver; do not invent a price.
#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_rate_unit_is_not_supported() -> bool {
    other_flux_core::supports_unit_rate(CheckId::StaleCodepipeline)
}

#[cfg_attr(flux, flux::sig(fn() -> ResourceKind[0]))]
fn dms_resource_kind_is_exact() -> ResourceKind {
    other_flux_core::check_kind(CheckId::UnusedDmsInstance)
}

#[cfg_attr(flux, flux::sig(fn() -> ResourceKind[1]))]
fn pipeline_resource_kind_is_exact() -> ResourceKind {
    other_flux_core::check_kind(CheckId::StaleCodepipeline)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[100]))]
fn dms_threshold_selector_is_exact() -> i128 {
    other_flux_core::threshold_value(CheckId::UnusedDmsInstance)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[30]))]
fn dms_lookback_selector_is_exact() -> i128 {
    other_flux_core::lookback_value(CheckId::UnusedDmsInstance)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[100]))]
fn pipeline_threshold_selector_is_exact() -> i128 {
    other_flux_core::threshold_value(CheckId::StaleCodepipeline)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[90]))]
fn pipeline_lookback_selector_is_exact() -> i128 {
    other_flux_core::lookback_value(CheckId::StaleCodepipeline)
}

#[cfg_attr(flux, flux::sig(fn() -> NotAssessedReason[4]))]
fn dms_missing_scope_reason_is_exact() -> NotAssessedReason {
    other_flux_core::scope_reason(CheckId::UnusedDmsInstance)
}

#[cfg_attr(flux, flux::sig(fn() -> NotAssessedReason[3]))]
fn pipeline_missing_scope_reason_is_exact() -> NotAssessedReason {
    other_flux_core::scope_reason(CheckId::StaleCodepipeline)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_policy_boundary_is_positive() -> bool {
    other_flux_core::policy_positive(
        other_flux_core::threshold_value(CheckId::UnusedDmsInstance),
        other_flux_core::lookback_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn dms_zero_threshold_is_invalid() -> bool {
    other_flux_core::policy_positive(
        0,
        other_flux_core::lookback_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_policy_boundary_is_positive() -> bool {
    other_flux_core::policy_positive(
        other_flux_core::threshold_value(CheckId::StaleCodepipeline),
        other_flux_core::lookback_value(CheckId::StaleCodepipeline),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_zero_lookback_is_invalid() -> bool {
    other_flux_core::policy_positive(
        other_flux_core::threshold_value(CheckId::StaleCodepipeline),
        0,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn dms_activity_at_lookback_is_not_stale() -> bool {
    other_flux_core::activity_stale(
        true,
        other_flux_core::lookback_value(CheckId::UnusedDmsInstance),
        other_flux_core::lookback_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_activity_one_day_beyond_is_stale() -> bool {
    other_flux_core::activity_stale(
        true,
        other_flux_core::lookback_value(CheckId::UnusedDmsInstance) + 1,
        other_flux_core::lookback_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn dms_missing_activity_is_not_stale() -> bool {
    other_flux_core::activity_stale(
        false,
        0,
        other_flux_core::lookback_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn dms_negative_activity_is_inadmissible() -> bool {
    other_flux_core::activity_stale(
        true,
        -1,
        other_flux_core::lookback_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_activity_at_lookback_is_not_stale() -> bool {
    other_flux_core::activity_stale(
        true,
        other_flux_core::lookback_value(CheckId::StaleCodepipeline),
        other_flux_core::lookback_value(CheckId::StaleCodepipeline),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_activity_one_day_beyond_is_stale() -> bool {
    other_flux_core::activity_stale(
        true,
        other_flux_core::lookback_value(CheckId::StaleCodepipeline) + 1,
        other_flux_core::lookback_value(CheckId::StaleCodepipeline),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_missing_activity_is_not_stale() -> bool {
    other_flux_core::activity_stale(
        false,
        0,
        other_flux_core::lookback_value(CheckId::StaleCodepipeline),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_negative_activity_is_inadmissible() -> bool {
    other_flux_core::activity_stale(
        true,
        -1,
        other_flux_core::lookback_value(CheckId::StaleCodepipeline),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_selects_proven_dependency_scope() -> bool {
    other_flux_core::scope_present(CheckId::UnusedDmsInstance, true, true)
        && other_flux_core::scope_count(CheckId::UnusedDmsInstance, 0, 4) == 0
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_selects_observed_execution_scope() -> bool {
    other_flux_core::scope_present(CheckId::StaleCodepipeline, true, true)
        && other_flux_core::scope_count(CheckId::StaleCodepipeline, 0, 4) == 4
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn dms_missing_scope_stays_missing_with_pipeline_observed() -> bool {
    other_flux_core::scope_present(CheckId::UnusedDmsInstance, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_missing_scope_stays_missing_with_dms_observed() -> bool {
    other_flux_core::scope_present(CheckId::StaleCodepipeline, true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_negative_dependency_count_is_inadmissible() -> bool {
    other_flux_core::quantity_negative(other_flux_core::scope_count(
        CheckId::UnusedDmsInstance,
        -1,
        7,
    ))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_negative_execution_count_is_inadmissible() -> bool {
    other_flux_core::quantity_negative(other_flux_core::scope_count(
        CheckId::StaleCodepipeline,
        7,
        -1,
    ))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_zero_scope_is_unused() -> bool {
    !other_flux_core::scope_nonzero(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_nonzero_scope_is_not_unused() -> bool {
    other_flux_core::scope_nonzero(1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_zero_scope_is_unused() -> bool {
    !other_flux_core::scope_nonzero(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_nonzero_scope_is_not_unused() -> bool {
    other_flux_core::scope_nonzero(1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_negative_quantity_is_rejected() -> bool {
    other_flux_core::quantity_negative(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_negative_quantity_is_rejected() -> bool {
    other_flux_core::quantity_negative(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_rate_for_same_id_matches() -> bool {
    other_flux_core::rate_matches(CheckId::UnusedDmsInstance, CheckId::UnusedDmsInstance)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn dms_rate_for_other_id_does_not_match() -> bool {
    other_flux_core::rate_matches(CheckId::UnusedDmsInstance, CheckId::StaleCodepipeline)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_rate_for_same_id_matches() -> bool {
    other_flux_core::rate_matches(CheckId::StaleCodepipeline, CheckId::StaleCodepipeline)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_rate_for_other_id_does_not_match() -> bool {
    other_flux_core::rate_matches(CheckId::StaleCodepipeline, CheckId::UnusedDmsInstance)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[2400]>))]
fn dms_monthly_cost_is_exact() -> Option<i128> {
    other_flux_core::monthly_cost(
        24,
        other_flux_core::threshold_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn(left: i128{left == i128::MAX}, right: i128{right == 2}) -> bool))]
fn positive_monthly_product_overflow_is_unknown(left: i128, right: i128) -> bool {
    other_flux_core::monthly_cost(left, right).is_none()
}

#[cfg_attr(flux, flux::sig(fn(left: i128{left == i128::MIN}, right: i128{right == -1}) -> bool))]
fn negative_monthly_product_overflow_is_unknown(left: i128, right: i128) -> bool {
    other_flux_core::monthly_cost(left, right).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_threshold_exact_is_priced() -> bool {
    other_flux_core::is_priced(
        other_flux_core::threshold_value(CheckId::UnusedDmsInstance),
        other_flux_core::threshold_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn dms_one_below_threshold_is_not_priced() -> bool {
    other_flux_core::is_priced(
        other_flux_core::threshold_value(CheckId::UnusedDmsInstance) - 1,
        other_flux_core::threshold_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn dms_zero_cost_is_not_priced() -> bool {
    other_flux_core::is_priced(
        0,
        other_flux_core::threshold_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_threshold_exact_is_priced() -> bool {
    other_flux_core::is_priced(
        other_flux_core::threshold_value(CheckId::StaleCodepipeline),
        other_flux_core::threshold_value(CheckId::StaleCodepipeline),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_one_below_threshold_is_not_priced() -> bool {
    other_flux_core::is_priced(
        other_flux_core::threshold_value(CheckId::StaleCodepipeline) - 1,
        other_flux_core::threshold_value(CheckId::StaleCodepipeline),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[100]>))]
fn dms_usd_micros_conversion_is_exact() -> Option<i128> {
    other_flux_core::unit_rate_micros(1_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>))]
fn zero_usd_micros_convert_exactly() -> Option<i128> {
    other_flux_core::unit_rate_micros(0)
}

#[cfg_attr(flux, flux::sig(fn(scaled: i128{scaled == i128::MAX - i128::MAX % 10_000}) -> Option<i128[scaled / 10_000]>))]
fn largest_scaled_value_converts_exactly(scaled: i128) -> Option<i128> {
    other_flux_core::unit_rate_micros(scaled)
}

#[cfg_attr(flux, flux::sig(fn(scaled: i128{scaled == i128::MAX - i128::MAX % 10_000 + 1}) -> bool[true]))]
fn largest_non_multiple_is_inexact(scaled: i128) -> bool {
    !other_flux_core::unit_rate_is_exact(scaled)
}

#[cfg_attr(flux, flux::sig(fn(scaled: i128{scaled == 9_999}) -> bool[true]))]
fn dms_inexact_usd_micros_are_rejected(scaled: i128) -> bool {
    !other_flux_core::unit_rate_is_exact(scaled)
}

#[cfg_attr(flux, flux::sig(fn(scaled: i128{scaled == -10_000}) -> bool[true]))]
fn dms_negative_usd_micros_are_rejected(scaled: i128) -> bool {
    !other_flux_core::unit_rate_is_exact(scaled)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unprotected_dms_is_not_blocked() -> bool {
    other_flux_core::protection_blocks(other_flux_core::Protection::None)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn protected_pipeline_is_blocked() -> bool {
    other_flux_core::protection_blocks(other_flux_core::Protection::LegalHold)
}
