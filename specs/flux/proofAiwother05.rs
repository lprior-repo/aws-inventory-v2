#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wother05/flux_core.rs"]
mod flux_core;

use flux_core::{CheckId, NotAssessedReason, ResourceKind};

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_rate_unit_is_supported() -> bool {
    flux_core::supports_unit_rate(CheckId::UnusedDmsInstance)
}

// No pipeline-month unit exists in the indexed resolver; do not invent a price.
#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_rate_unit_is_not_supported() -> bool {
    flux_core::supports_unit_rate(CheckId::StaleCodepipeline)
}

#[cfg_attr(flux, flux::sig(fn() -> ResourceKind[0]))]
fn dms_resource_kind_is_exact() -> ResourceKind {
    flux_core::check_kind(CheckId::UnusedDmsInstance)
}

#[cfg_attr(flux, flux::sig(fn() -> ResourceKind[1]))]
fn pipeline_resource_kind_is_exact() -> ResourceKind {
    flux_core::check_kind(CheckId::StaleCodepipeline)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[100]))]
fn dms_threshold_selector_is_exact() -> i128 {
    flux_core::threshold_value(CheckId::UnusedDmsInstance)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[30]))]
fn dms_lookback_selector_is_exact() -> i128 {
    flux_core::lookback_value(CheckId::UnusedDmsInstance)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[100]))]
fn pipeline_threshold_selector_is_exact() -> i128 {
    flux_core::threshold_value(CheckId::StaleCodepipeline)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[90]))]
fn pipeline_lookback_selector_is_exact() -> i128 {
    flux_core::lookback_value(CheckId::StaleCodepipeline)
}

#[cfg_attr(flux, flux::sig(fn() -> NotAssessedReason[4]))]
fn dms_missing_scope_reason_is_exact() -> NotAssessedReason {
    flux_core::scope_reason(CheckId::UnusedDmsInstance)
}

#[cfg_attr(flux, flux::sig(fn() -> NotAssessedReason[3]))]
fn pipeline_missing_scope_reason_is_exact() -> NotAssessedReason {
    flux_core::scope_reason(CheckId::StaleCodepipeline)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_policy_boundary_is_positive() -> bool {
    flux_core::policy_positive(
        flux_core::threshold_value(CheckId::UnusedDmsInstance),
        flux_core::lookback_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn dms_zero_threshold_is_invalid() -> bool {
    flux_core::policy_positive(0, flux_core::lookback_value(CheckId::UnusedDmsInstance))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_policy_boundary_is_positive() -> bool {
    flux_core::policy_positive(
        flux_core::threshold_value(CheckId::StaleCodepipeline),
        flux_core::lookback_value(CheckId::StaleCodepipeline),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_zero_lookback_is_invalid() -> bool {
    flux_core::policy_positive(flux_core::threshold_value(CheckId::StaleCodepipeline), 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn dms_activity_at_lookback_is_not_stale() -> bool {
    flux_core::activity_stale(
        Some(flux_core::lookback_value(CheckId::UnusedDmsInstance)),
        flux_core::lookback_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_activity_one_day_beyond_is_stale() -> bool {
    flux_core::activity_stale(
        Some(flux_core::lookback_value(CheckId::UnusedDmsInstance) + 1),
        flux_core::lookback_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn dms_missing_activity_is_not_stale() -> bool {
    flux_core::activity_stale(None, flux_core::lookback_value(CheckId::UnusedDmsInstance))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn dms_negative_activity_is_inadmissible() -> bool {
    flux_core::activity_stale(
        Some(-1),
        flux_core::lookback_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_activity_at_lookback_is_not_stale() -> bool {
    flux_core::activity_stale(
        Some(flux_core::lookback_value(CheckId::StaleCodepipeline)),
        flux_core::lookback_value(CheckId::StaleCodepipeline),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_activity_one_day_beyond_is_stale() -> bool {
    flux_core::activity_stale(
        Some(flux_core::lookback_value(CheckId::StaleCodepipeline) + 1),
        flux_core::lookback_value(CheckId::StaleCodepipeline),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_missing_activity_is_not_stale() -> bool {
    flux_core::activity_stale(None, flux_core::lookback_value(CheckId::StaleCodepipeline))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_negative_activity_is_inadmissible() -> bool {
    flux_core::activity_stale(
        Some(-1),
        flux_core::lookback_value(CheckId::StaleCodepipeline),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>[true]))]
fn dms_selects_proven_dependency_scope() -> Option<i128> {
    flux_core::scope_value(CheckId::UnusedDmsInstance, Some(0), Some(4))
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[4]>[true]))]
fn pipeline_selects_observed_execution_scope() -> Option<i128> {
    flux_core::scope_value(CheckId::StaleCodepipeline, Some(0), Some(4))
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>[false]))]
fn dms_missing_scope_stays_missing_with_pipeline_observed() -> Option<i128> {
    flux_core::scope_value(CheckId::UnusedDmsInstance, None, Some(4))
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>[false]))]
fn pipeline_missing_scope_stays_missing_with_dms_observed() -> Option<i128> {
    flux_core::scope_value(CheckId::StaleCodepipeline, Some(0), None)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_negative_dependency_count_is_inadmissible() -> bool {
    match flux_core::scope_value(CheckId::UnusedDmsInstance, Some(-1), Some(7)) {
        Some(scope) => flux_core::quantity_negative(scope),
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_negative_execution_count_is_inadmissible() -> bool {
    match flux_core::scope_value(CheckId::StaleCodepipeline, Some(7), Some(-1)) {
        Some(scope) => flux_core::quantity_negative(scope),
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_zero_scope_is_unused() -> bool {
    !flux_core::scope_nonzero(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_nonzero_scope_is_not_unused() -> bool {
    flux_core::scope_nonzero(1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_zero_scope_is_unused() -> bool {
    !flux_core::scope_nonzero(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_nonzero_scope_is_not_unused() -> bool {
    flux_core::scope_nonzero(1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_negative_quantity_is_rejected() -> bool {
    flux_core::quantity_negative(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_negative_quantity_is_rejected() -> bool {
    flux_core::quantity_negative(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_rate_for_same_id_matches() -> bool {
    flux_core::rate_matches(CheckId::UnusedDmsInstance, CheckId::UnusedDmsInstance)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn dms_rate_for_other_id_does_not_match() -> bool {
    flux_core::rate_matches(CheckId::UnusedDmsInstance, CheckId::StaleCodepipeline)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_rate_for_same_id_matches() -> bool {
    flux_core::rate_matches(CheckId::StaleCodepipeline, CheckId::StaleCodepipeline)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_rate_for_other_id_does_not_match() -> bool {
    flux_core::rate_matches(CheckId::StaleCodepipeline, CheckId::UnusedDmsInstance)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[2400]>[true]))]
fn dms_monthly_cost_is_exact() -> Option<i128> {
    flux_core::monthly_cost(24, flux_core::threshold_value(CheckId::UnusedDmsInstance))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn positive_monthly_product_overflow_is_unknown() -> bool {
    flux_core::monthly_cost(i128::MAX, 2).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn negative_monthly_product_overflow_is_unknown() -> bool {
    flux_core::monthly_cost(i128::MIN, -1).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_threshold_exact_is_priced() -> bool {
    flux_core::is_priced(
        flux_core::threshold_value(CheckId::UnusedDmsInstance),
        flux_core::threshold_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn dms_one_below_threshold_is_not_priced() -> bool {
    flux_core::is_priced(
        flux_core::threshold_value(CheckId::UnusedDmsInstance) - 1,
        flux_core::threshold_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn dms_zero_cost_is_not_priced() -> bool {
    flux_core::is_priced(0, flux_core::threshold_value(CheckId::UnusedDmsInstance))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_threshold_exact_is_priced() -> bool {
    flux_core::is_priced(
        flux_core::threshold_value(CheckId::StaleCodepipeline),
        flux_core::threshold_value(CheckId::StaleCodepipeline),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_one_below_threshold_is_not_priced() -> bool {
    flux_core::is_priced(
        flux_core::threshold_value(CheckId::StaleCodepipeline) - 1,
        flux_core::threshold_value(CheckId::StaleCodepipeline),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[100]>[true]))]
fn dms_usd_micros_conversion_is_exact() -> Option<i128> {
    flux_core::unit_rate_micros(1_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>[true]))]
fn zero_usd_micros_convert_exactly() -> Option<i128> {
    flux_core::unit_rate_micros(0)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[100]>[true]))]
fn largest_scaled_value_converts_exactly() -> Option<i128> {
    flux_core::unit_rate_micros(i128::MAX - (i128::MAX % 10_000))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn largest_non_multiple_is_inexact() -> bool {
    flux_core::unit_rate_micros(i128::MAX - (i128::MAX % 10_000) + 1).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_inexact_usd_micros_are_rejected() -> bool {
    flux_core::unit_rate_micros(9_999).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_negative_usd_micros_are_rejected() -> bool {
    flux_core::unit_rate_micros(-10_000).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unprotected_dms_is_not_blocked() -> bool {
    flux_core::protection_blocks(flux_core::Protection::None)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn protected_pipeline_is_blocked() -> bool {
    flux_core::protection_blocks(flux_core::Protection::LegalHold)
}
