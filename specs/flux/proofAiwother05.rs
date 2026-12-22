#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wother05/flux_core.rs"]
mod flux_core;

use flux_core::{CheckId, NotAssessedReason, ResourceKind};

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_rate_unit_is_supported() -> bool {
    flux_core::supports_unit_rate(CheckId::UnusedDmsInstance)
}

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

#[cfg_attr(flux, flux::sig(fn() -> i128[1000]))]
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
        true,
        flux_core::lookback_value(CheckId::UnusedDmsInstance),
        flux_core::lookback_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_activity_one_day_beyond_is_stale() -> bool {
    flux_core::activity_stale(
        true,
        flux_core::lookback_value(CheckId::UnusedDmsInstance) + 1,
        flux_core::lookback_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn dms_missing_activity_is_not_stale() -> bool {
    flux_core::activity_stale(
        false,
        0,
        flux_core::lookback_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn dms_negative_activity_is_inadmissible() -> bool {
    flux_core::activity_stale(
        true,
        -1,
        flux_core::lookback_value(CheckId::UnusedDmsInstance),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_activity_at_lookback_is_not_stale() -> bool {
    flux_core::activity_stale(
        true,
        flux_core::lookback_value(CheckId::StaleCodepipeline),
        flux_core::lookback_value(CheckId::StaleCodepipeline),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_activity_one_day_beyond_is_stale() -> bool {
    flux_core::activity_stale(
        true,
        flux_core::lookback_value(CheckId::StaleCodepipeline) + 1,
        flux_core::lookback_value(CheckId::StaleCodepipeline),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_missing_activity_is_not_stale() -> bool {
    flux_core::activity_stale(
        false,
        0,
        flux_core::lookback_value(CheckId::StaleCodepipeline),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_negative_activity_is_inadmissible() -> bool {
    flux_core::activity_stale(
        true,
        -1,
        flux_core::lookback_value(CheckId::StaleCodepipeline),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn pipeline_activity_absence_is_not_stale() -> bool {
    flux_core::activity_stale(
        false,
        0,
        flux_core::lookback_value(CheckId::StaleCodepipeline),
    )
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

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn pipeline_rate_for_other_id_does_not_match() -> bool {
    !flux_core::rate_matches(CheckId::StaleCodepipeline, CheckId::UnusedDmsInstance)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[2400]>))]
fn dms_monthly_cost_is_exact() -> Option<i128> {
    flux_core::monthly_cost(24, flux_core::threshold_value(CheckId::UnusedDmsInstance))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn dms_monthly_cost_overflow_is_unknown() -> bool {
    flux_core::monthly_cost(i128::MAX, 2).is_none()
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

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[100]>))]
fn dms_usd_micros_conversion_is_exact() -> Option<i128> {
    flux_core::unit_rate_micros(1_000_000)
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
