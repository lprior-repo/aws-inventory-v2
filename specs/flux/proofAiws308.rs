#[path = "../../crates/assessment/src/waste/ws308/core.rs"]
mod core;
#[path = "../../crates/assessment/src/waste/ws308/flux_core.rs"]
mod flux_core;

use core::{CheckId, Decision, DeleteEvidence, DeleteObservation, StorageKind};

#[cfg_attr(flux, flux::sig(fn(minimum_days: i64, stored_days: i64{0 <= stored_days && stored_days < minimum_days}) -> i64[minimum_days - stored_days]))]
fn exact_positive_shortfall(minimum_days: i64, stored_days: i64) -> i64 {
    core::shortfall_days(minimum_days, stored_days)
}

#[cfg_attr(flux, flux::sig(fn(minimum_days: i64, stored_days: i64) -> bool{v: v == (stored_days < minimum_days)}))]
fn production_threshold_is_strict(minimum_days: i64, stored_days: i64) -> bool {
    core::before_minimum(minimum_days, stored_days)
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn all_policy_minimums_are_bounded() -> bool {
    CheckId::StandardIaEarlyDelete.minimum_days() == 30
        && CheckId::OneZoneIaEarlyDelete.minimum_days() == 30
        && CheckId::GlacierInstantRetrievalEarlyDelete.minimum_days() == 90
        && CheckId::GlacierFlexibleRetrievalEarlyDelete.minimum_days() == 90
        && CheckId::GlacierDeepArchiveEarlyDelete.minimum_days() == 180
}

#[cfg_attr(flux, flux::sig(fn(object_size_bytes: u64{object_size_bytes <= 9223372036854775807 && object_size_bytes % 1073741824 == 0}, days_short: i64{0 < days_short && days_short <= 180 && (days_short % 3 == 0 || (object_size_bytes / 1073741824) % 3 == 0)}) -> i128[((object_size_bytes / 1073741824) * days_short / 3) * 1000000000]))]
fn production_exact_decimal_quantity(object_size_bytes: u64, days_short: i64) -> i128 {
    flux_core::scaled_exact_gib_thirds(object_size_bytes, days_short)
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn standard_ia_minimum_is_30_days() -> bool {
    CheckId::StandardIaEarlyDelete.minimum_days() == 30
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn one_zone_ia_minimum_is_30_days() -> bool {
    CheckId::OneZoneIaEarlyDelete.minimum_days() == 30
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn glacier_instant_minimum_is_90_days() -> bool {
    CheckId::GlacierInstantRetrievalEarlyDelete.minimum_days() == 90
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn glacier_flexible_minimum_is_90_days() -> bool {
    CheckId::GlacierFlexibleRetrievalEarlyDelete.minimum_days() == 90
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn glacier_deep_minimum_is_180_days() -> bool {
    CheckId::GlacierDeepArchiveEarlyDelete.minimum_days() == 180
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn policy_threshold_boundaries_are_strict() -> bool {
    core::before_minimum(
        CheckId::StandardIaEarlyDelete.minimum_days(),
        CheckId::StandardIaEarlyDelete.minimum_days() - 1,
    ) && !core::before_minimum(
        CheckId::StandardIaEarlyDelete.minimum_days(),
        CheckId::StandardIaEarlyDelete.minimum_days(),
    ) && !core::before_minimum(
        CheckId::StandardIaEarlyDelete.minimum_days(),
        CheckId::StandardIaEarlyDelete.minimum_days() + 1,
    ) && core::before_minimum(
        CheckId::OneZoneIaEarlyDelete.minimum_days(),
        CheckId::OneZoneIaEarlyDelete.minimum_days() - 1,
    ) && !core::before_minimum(
        CheckId::OneZoneIaEarlyDelete.minimum_days(),
        CheckId::OneZoneIaEarlyDelete.minimum_days(),
    ) && !core::before_minimum(
        CheckId::OneZoneIaEarlyDelete.minimum_days(),
        CheckId::OneZoneIaEarlyDelete.minimum_days() + 1,
    ) && core::before_minimum(
        CheckId::GlacierInstantRetrievalEarlyDelete.minimum_days(),
        CheckId::GlacierInstantRetrievalEarlyDelete.minimum_days() - 1,
    ) && !core::before_minimum(
        CheckId::GlacierInstantRetrievalEarlyDelete.minimum_days(),
        CheckId::GlacierInstantRetrievalEarlyDelete.minimum_days(),
    ) && !core::before_minimum(
        CheckId::GlacierInstantRetrievalEarlyDelete.minimum_days(),
        CheckId::GlacierInstantRetrievalEarlyDelete.minimum_days() + 1,
    ) && core::before_minimum(
        CheckId::GlacierFlexibleRetrievalEarlyDelete.minimum_days(),
        CheckId::GlacierFlexibleRetrievalEarlyDelete.minimum_days() - 1,
    ) && !core::before_minimum(
        CheckId::GlacierFlexibleRetrievalEarlyDelete.minimum_days(),
        CheckId::GlacierFlexibleRetrievalEarlyDelete.minimum_days(),
    ) && !core::before_minimum(
        CheckId::GlacierFlexibleRetrievalEarlyDelete.minimum_days(),
        CheckId::GlacierFlexibleRetrievalEarlyDelete.minimum_days() + 1,
    ) && core::before_minimum(
        CheckId::GlacierDeepArchiveEarlyDelete.minimum_days(),
        CheckId::GlacierDeepArchiveEarlyDelete.minimum_days() - 1,
    ) && !core::before_minimum(
        CheckId::GlacierDeepArchiveEarlyDelete.minimum_days(),
        CheckId::GlacierDeepArchiveEarlyDelete.minimum_days(),
    ) && !core::before_minimum(
        CheckId::GlacierDeepArchiveEarlyDelete.minimum_days(),
        CheckId::GlacierDeepArchiveEarlyDelete.minimum_days() + 1,
    )
}

#[cfg_attr(flux, flux::sig(fn(object_size_bytes: u64, days_short: i64) -> Option<i128>))]
fn production_quantity(object_size_bytes: u64, days_short: i64) -> Option<i128> {
    flux_core::scaled_gb_month(i128::from(object_size_bytes), i128::from(days_short))
}
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn each_id_one_day_short_is_exact_at_three_gib() -> bool {
    production_exact_decimal_quantity(
        3221225472,
        CheckId::StandardIaEarlyDelete.minimum_days() - 1,
    ) == 29_000_000_000
        && production_exact_decimal_quantity(
            3221225472,
            CheckId::OneZoneIaEarlyDelete.minimum_days() - 1,
        ) == 29_000_000_000
        && production_exact_decimal_quantity(
            3221225472,
            CheckId::GlacierInstantRetrievalEarlyDelete.minimum_days() - 1,
        ) == 89_000_000_000
        && production_exact_decimal_quantity(
            3221225472,
            CheckId::GlacierFlexibleRetrievalEarlyDelete.minimum_days() - 1,
        ) == 89_000_000_000
        && production_exact_decimal_quantity(
            3221225472,
            CheckId::GlacierDeepArchiveEarlyDelete.minimum_days() - 1,
        ) == 179_000_000_000
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn minimum_duration_minus_one_is_eligible() -> bool {
    production_threshold_is_strict(30, 29)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn exact_minimum_duration_is_not_eligible() -> bool {
    production_threshold_is_strict(30, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn duration_above_minimum_is_not_eligible() -> bool {
    production_threshold_is_strict(90, 91)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[1000000000]))]
fn one_gib_one_tenth_month_quantity_is_exact() -> i128 {
    production_exact_decimal_quantity(1073741824, 3)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[3000000000]))]
fn three_gib_three_days_quantity_is_exact() -> i128 {
    production_exact_decimal_quantity(3221225472, 3)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[2000000000]))]
fn two_gib_one_tenth_month_quantity_is_exact() -> i128 {
    production_exact_decimal_quantity(2147483648, 3)
}

#[cfg_attr(flux, flux::sig(fn() -> i128[1000000000]))]
fn standard_one_day_shortfall_quantity_is_exact() -> i128 {
    production_exact_decimal_quantity(1073741824, 3)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn standard_29_day_shortfall_quantity_is_exact() -> bool {
    production_exact_decimal_quantity(3221225472, 29) == 29_000_000_000
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn glacier_89_day_shortfall_quantity_is_exact() -> bool {
    production_exact_decimal_quantity(3221225472, 89) == 89_000_000_000
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn deep_archive_179_day_shortfall_quantity_is_exact() -> bool {
    production_exact_decimal_quantity(3221225472, 179) == 179_000_000_000
}

#[cfg_attr(flux, flux::sig(fn() -> i128[240000000000]))]
fn maximum_shortfall_of_180_days_scales_exactly() -> i128 {
    production_exact_decimal_quantity(4294967296, 180)
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn non_gib_byte_quantity_is_not_decimal_exact() -> bool {
    production_quantity(1, 30).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn inexact_days_shortfall_is_not_decimal_exact() -> bool {
    flux_core::scaled_gb_month(1073741824, 1).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn invalid_duration_bounds_return_no_quantity() -> bool {
    flux_core::scaled_gb_month(1073741824, 0).is_none()
        && flux_core::scaled_gb_month(1073741824, 181).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn missing_delete_is_not_observed() -> bool {
    DeleteObservation::Missing.is_observed() == false
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn non_gib_usage_quantity_is_not_priced() -> bool {
    flux_core::scaled_gb_month(1, 30).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn incompatible_rate_unit_cannot_be_priced() -> bool {
    !flux_core::rate_is_compatible(true, true, true, false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn incompatible_rate_currency_cannot_be_priced() -> bool {
    !flux_core::rate_is_compatible(true, true, true, true, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn mismatched_rate_policy_cannot_be_priced() -> bool {
    !flux_core::rate_is_compatible(false, true, true, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn mismatched_rate_region_cannot_be_priced() -> bool {
    !flux_core::rate_is_compatible(true, true, false, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn only_matching_storage_policy_id_is_admitted() -> bool {
    StorageKind::StandardIa.matches_check(CheckId::StandardIaEarlyDelete)
        && !StorageKind::StandardIa.matches_check(CheckId::OneZoneIaEarlyDelete)
        && !StorageKind::Other.matches_check(CheckId::StandardIaEarlyDelete)
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn valid_evidence_produces_subject_bound_eligibility() -> bool {
    let evidence = DeleteEvidence {
        subject: "bucket/key/version-7",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::StandardIa,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(39),
        lookback_start_day: Some(0),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: false,
    };
    let result = core::classify(CheckId::StandardIaEarlyDelete, evidence);
    match result {
        Decision::Eligible(eligibility) => {
            eligibility.check_id == CheckId::StandardIaEarlyDelete
                && eligibility.subject == evidence.subject
                && eligibility.evidence_reference == evidence.evidence_reference
                && eligibility.days_short == 1
        }
        _ => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn missing_dependency_scope_fails_closed() -> bool {
    let evidence = DeleteEvidence {
        subject: "bucket/key/version-7",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::StandardIa,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(39),
        lookback_start_day: Some(0),
        dependency_scope_complete: false,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: false,
    };
    let result = core::classify(CheckId::StandardIaEarlyDelete, evidence);
    match result {
        Decision::NotAssessed(core::DecisionReason::MissingDependencyScope) => true,
        _ => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn active_counterexample_produces_no_match_after_success() -> bool {
    let accepted = DeleteEvidence {
        subject: "bucket/key/version-7",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::StandardIa,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(39),
        lookback_start_day: Some(0),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: false,
    };
    let rejected = DeleteEvidence {
        delete_observation: DeleteObservation::NotObserved,
        ..accepted
    };
    let accepted_result = core::classify(CheckId::StandardIaEarlyDelete, accepted);
    let rejected_result = core::classify(CheckId::StandardIaEarlyDelete, rejected);
    let accepted_is_eligible = match accepted_result {
        Decision::Eligible(_) => true,
        _ => false,
    };
    let rejected_is_no_match = match rejected_result {
        Decision::NoMatch => true,
        _ => false,
    };
    accepted_is_eligible && rejected_is_no_match
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn empty_subject_is_not_assessed() -> bool {
    let evidence = DeleteEvidence {
        subject: "",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::StandardIa,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(39),
        lookback_start_day: Some(0),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: false,
    };
    let result = core::classify(CheckId::StandardIaEarlyDelete, evidence);
    match result {
        Decision::NotAssessed(core::DecisionReason::MissingSubject) => true,
        _ => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(evidence: DeleteEvidence) -> Decision))]
fn production_classification_keeps_evidence_gating<'a>(
    evidence: DeleteEvidence<'a>,
) -> Decision<'a> {
    core::classify(CheckId::StandardIaEarlyDelete, evidence)
}
