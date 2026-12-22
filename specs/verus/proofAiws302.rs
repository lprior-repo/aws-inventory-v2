#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/ws302.rs"]
mod ws302;

use vstd::prelude::*;
use ws302::*;

verus! {

fn rates_all() -> S3Rates {
    S3Rates::unresolved()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (BucketEvidence {
        versioning,
        protection,
        noncurrent_gib: gib,
        age_qualified_noncurrent_gib: gib,
        oldest_noncurrent_age_days: age,
        expired_delete_marker_count: expired_count,
        individually_qualified_expired_delete_marker_count: expired_count,
        expired_delete_marker_lifecycle_enabled: expired_lifecycle,
        expired_markers_are_current: None,
        no_remaining_object_versions: None,
    }),
))]
fn ev(
    versioning: VersioningState,
    protection: BucketProtection,
    gib: Option<i128>,
    age: Option<i128>,
    expired_count: Option<i128>,
    expired_lifecycle: Option<bool>,
) -> BucketEvidence {
    ev_with_qualified(versioning, protection, gib, gib, age, expired_count, expired_lifecycle)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (BucketEvidence {
        versioning,
        protection,
        noncurrent_gib: gib,
        age_qualified_noncurrent_gib: age_qualified_gib,
        oldest_noncurrent_age_days: age,
        expired_delete_marker_count: expired_count,
        individually_qualified_expired_delete_marker_count: expired_count,
        expired_delete_marker_lifecycle_enabled: expired_lifecycle,
        expired_markers_are_current: None,
        no_remaining_object_versions: None,
    }),
))]
fn ev_with_qualified(
    versioning: VersioningState,
    protection: BucketProtection,
    gib: Option<i128>,
    age_qualified_gib: Option<i128>,
    age: Option<i128>,
    expired_count: Option<i128>,
    expired_lifecycle: Option<bool>,
) -> BucketEvidence {
    ev_with_qualified_markers(
        versioning,
        protection,
        gib,
        age_qualified_gib,
        age,
        expired_count,
        expired_count,
        expired_lifecycle,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (BucketEvidence {
        versioning,
        protection,
        noncurrent_gib: gib,
        age_qualified_noncurrent_gib: age_qualified_gib,
        oldest_noncurrent_age_days: age,
        expired_delete_marker_count: expired_count,
        individually_qualified_expired_delete_marker_count: qualified_expired_count,
        expired_delete_marker_lifecycle_enabled: expired_lifecycle,
        expired_markers_are_current: None,
        no_remaining_object_versions: None,
    }),
))]
fn ev_with_qualified_markers(
    versioning: VersioningState,
    protection: BucketProtection,
    gib: Option<i128>,
    age_qualified_gib: Option<i128>,
    age: Option<i128>,
    expired_count: Option<i128>,
    qualified_expired_count: Option<i128>,
    expired_lifecycle: Option<bool>,
) -> BucketEvidence {
    BucketEvidence {
        versioning,
        protection,
        noncurrent_gib: gib,
        age_qualified_noncurrent_gib: age_qualified_gib,
        oldest_noncurrent_age_days: age,
        expired_delete_marker_count: expired_count,
        individually_qualified_expired_delete_marker_count: qualified_expired_count,
        expired_delete_marker_lifecycle_enabled: expired_lifecycle,
        expired_markers_are_current: None,
        no_remaining_object_versions: None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (BucketEvidence {
        versioning: evidence.versioning,
        protection: evidence.protection,
        noncurrent_gib: evidence.noncurrent_gib,
        age_qualified_noncurrent_gib: evidence.age_qualified_noncurrent_gib,
        oldest_noncurrent_age_days: evidence.oldest_noncurrent_age_days,
        expired_delete_marker_count: evidence.expired_delete_marker_count,
        individually_qualified_expired_delete_marker_count: evidence.individually_qualified_expired_delete_marker_count,
        expired_delete_marker_lifecycle_enabled: evidence.expired_delete_marker_lifecycle_enabled,
        expired_markers_are_current: current,
        no_remaining_object_versions: no_remaining,
    }),
))]
fn with_marker_conditions(
    evidence: BucketEvidence,
    current: Option<bool>,
    no_remaining: Option<bool>,
) -> BucketEvidence {
    BucketEvidence {
        versioning: evidence.versioning,
        protection: evidence.protection,
        noncurrent_gib: evidence.noncurrent_gib,
        age_qualified_noncurrent_gib: evidence.age_qualified_noncurrent_gib,
        oldest_noncurrent_age_days: evidence.oldest_noncurrent_age_days,
        expired_delete_marker_count: evidence.expired_delete_marker_count,
        individually_qualified_expired_delete_marker_count:
            evidence.individually_qualified_expired_delete_marker_count,
        expired_delete_marker_lifecycle_enabled: evidence.expired_delete_marker_lifecycle_enabled,
        expired_markers_are_current: current,
        no_remaining_object_versions: no_remaining,
    }
}

macro_rules! assert_classification {
    ($check:expr, $evidence:expr, $expected:expr $(,)?) => {{
        let rates = S3Rates::unresolved();
        let result = classify($check, $evidence, rates);
        proof! {
            reveal(classify_spec);
            reveal(classify_with_policy_spec);
            reveal(policy_for_spec);
            reveal(policy_matches_spec);
            reveal(stale_quantities_valid);
            reveal(marker_quantities_valid);
            assert(policy_matches_spec(policy_for_spec($check), $check));
            assert(result == classify_spec($check, $evidence, rates));
            assert(result == $expected);
            assert(classify_spec($check, $evidence, rates) == $expected) by {
                reveal(classify_spec);
                reveal(classify_with_policy_spec);
                reveal(policy_matches_spec);
                reveal(policy_for_spec);
                reveal(stale_quantities_valid);
                reveal(marker_quantities_valid);
            }
        }
    }};
}

fn assert_no_guidance(classification: Classification, evidence: BucketEvidence, check: CheckId) {
    let result = cleanup_guidance(classification, evidence, check);
    proof! {
        reveal(guidance);
        assert(result == None) by {
            reveal(guidance);
        }
    }
}

fn witness_stale_without_catalog_rate() {
    let e = ev_with_qualified(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(100),
        Some(100),
        Some(95),
        None,
        None,
    );
    let rates = S3Rates::unresolved();
    let result = assess(CheckId::StaleNoncurrentVersions, e, rates);
    let classification = classify(CheckId::StaleNoncurrentVersions, e, rates);
    assert(result.outcome == AssessmentOutcome::Unpriced(
        UnpricedReason::NotAssessed(NotAssessedReason::MissingStaleRate),
    ));
    assert(classification == Classification::NotAssessed(NotAssessedReason::MissingStaleRate));
    proof! {
        assert(assessment_matches_spec(
            result,
            CheckId::StaleNoncurrentVersions,
            e,
            S3Rates,
        ));
    }
    proof! {
        reveal(check_id_spec);
        assert(result.id@ == check_id_spec(CheckId::StaleNoncurrentVersions)@);
    }
    assert(result.evidence == e);
    proof! {
        reveal(check_id_spec);
        reveal(policy_for_spec);
        reveal(assess_spec);
        reveal(classify_spec);
        reveal(stale_quantities_valid);
        reveal(guidance);
        assert(result.outcome == AssessmentOutcome::Unpriced(
            UnpricedReason::NotAssessed(NotAssessedReason::MissingStaleRate)
        )) by {
            reveal(assess_spec);
            reveal(classify_spec);
        }
        assert(result.id@ == check_id_spec(CheckId::StaleNoncurrentVersions)@) by {
            reveal(assess_spec);
            reveal(check_id_spec);
        }
        assert(result.evidence == e) by {
            reveal(assess_spec);
        }
    }
}

fn witness_stale_aggregate_quantity_is_not_age_qualified() {
    let aggregate_only = ev_with_qualified(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(100),
        None,
        Some(95),
        None,
        None,
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        aggregate_only,
        Classification::NotAssessed(NotAssessedReason::MissingAgeQualifiedNoncurrentGib),
    );
    let only_half_gib_qualifies = ev_with_qualified(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(100),
        Some(0),
        Some(95),
        None,
        None,
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        only_half_gib_qualifies,
        Classification::NotEligible,
    );
}

fn witness_stale_interval_without_price_is_unassessed() {
    let at = ev_with_qualified(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(100),
        Some(1),
        Some(90),
        None,
        None,
    );
    let below = ev(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(100),
        Some(89),
        None,
        None,
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        at,
        Classification::NotAssessed(NotAssessedReason::MissingStaleRate),
    );
    assert_classification!(CheckId::StaleNoncurrentVersions, below, Classification::NotEligible);
    let zero_gib = ev(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(0),
        Some(90),
        None,
        None,
    );
    let one_gib = ev(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(1),
        Some(90),
        None,
        None,
    );
    assert_classification!(CheckId::StaleNoncurrentVersions, zero_gib, Classification::NotEligible);
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        one_gib,
        Classification::NotAssessed(NotAssessedReason::MissingStaleRate),
    );
}

fn witness_synthetic_marker_facts_without_catalog_rate() {
    let mixed = with_marker_conditions(
        ev_with_qualified_markers(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            None,
            Some(2500),
            Some(1000),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    let marker_facts_eligible = ws302::marker_evidence_eligible_exec(mixed, 1000);
    assert(marker_facts_eligible);
    let valid_assessment = assess(CheckId::ExpiredDeleteMarkers, mixed, S3Rates::unresolved());
    assert(valid_assessment.outcome == AssessmentOutcome::Unpriced(
        UnpricedReason::NotAssessed(NotAssessedReason::MissingMarkerRate),
    ));
    assert(valid_assessment.check == CheckId::ExpiredDeleteMarkers);
    assert(valid_assessment.evidence == mixed);

    let mixed_with_unrelated_versions = with_marker_conditions(mixed, Some(true), Some(false));
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        mixed_with_unrelated_versions,
        Classification::NotEligible,
    );
    let missing_marker_status = with_marker_conditions(mixed, None, Some(true));
    let missing_current_assessment = assess(
        CheckId::ExpiredDeleteMarkers,
        missing_marker_status,
        S3Rates::unresolved(),
    );
    assert(missing_current_assessment.outcome == AssessmentOutcome::Unpriced(
        UnpricedReason::NotAssessed(NotAssessedReason::MissingMarkerCurrentStatus),
    ));
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        missing_marker_status,
        Classification::NotAssessed(NotAssessedReason::MissingMarkerCurrentStatus),
    );
    let missing_remaining_status = with_marker_conditions(mixed, Some(true), None);
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        missing_remaining_status,
        Classification::NotAssessed(NotAssessedReason::MissingRemainingObjectVersions),
    );
    let noncurrent_marker = with_marker_conditions(mixed, Some(false), Some(true));
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        noncurrent_marker,
        Classification::NotEligible,
    );
    let remaining_version = with_marker_conditions(mixed, Some(true), Some(false));
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        remaining_version,
        Classification::NotEligible,
    );
    let only_one_qualifies = with_marker_conditions(
        ev_with_qualified_markers(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            None,
            Some(2500),
            Some(1),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        only_one_qualifies,
        Classification::NotEligible,
    );
    let below_minimum = with_marker_conditions(
        ev_with_qualified_markers(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            None,
            Some(2500),
            Some(999),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        below_minimum,
        Classification::NotEligible,
    );
    let e = with_marker_conditions(
        ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(2500),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    let c = Classification::NotAssessed(NotAssessedReason::MissingMarkerRate);
    assert_classification!(CheckId::ExpiredDeleteMarkers, e, c);
    assert_no_guidance(c, e, CheckId::ExpiredDeleteMarkers);
    let r = with_marker_conditions(
        ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(999),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    assert_classification!(CheckId::ExpiredDeleteMarkers, r, Classification::NotEligible);
    let at_unit_boundary = with_marker_conditions(
        ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(1000),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        at_unit_boundary,
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate),
    );
}

fn witness_marker_lifecycle_condition() {
    let enabled = with_marker_conditions(
        ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(2500),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    let disabled = with_marker_conditions(
        ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(2500),
            Some(false),
        ),
        Some(true),
        Some(true),
    );
    let missing = with_marker_conditions(
        ev(VersioningState::Enabled, BucketProtection::Unprotected, None, None, Some(2500), None),
        Some(true),
        Some(true),
    );
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        enabled,
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate),
    );
    assert_classification!(CheckId::ExpiredDeleteMarkers, disabled, Classification::NotEligible);
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        missing,
        Classification::NotAssessed(NotAssessedReason::MissingMarkerLifecycle),
    );
    let missing_assessment = assess(CheckId::ExpiredDeleteMarkers, missing, S3Rates::unresolved());
    let disabled_assessment = assess(
        CheckId::ExpiredDeleteMarkers,
        disabled,
        S3Rates::unresolved(),
    );
    assert(missing_assessment.outcome == AssessmentOutcome::Unpriced(
        UnpricedReason::NotAssessed(NotAssessedReason::MissingMarkerLifecycle),
    ));
    assert(disabled_assessment.outcome == AssessmentOutcome::Unpriced(UnpricedReason::NotEligible));
    assert_no_guidance(
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate),
        enabled,
        CheckId::ExpiredDeleteMarkers,
    );
}

fn witness_adverse_inputs_never_price() {
    let missing_age = ev(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(100),
        None,
        None,
        None,
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        missing_age,
        Classification::NotAssessed(NotAssessedReason::MissingNoncurrentAge),
    );
    let suspended = ev(
        VersioningState::Suspended,
        BucketProtection::Unprotected,
        Some(100),
        Some(95),
        None,
        None,
    );
    assert_classification!(CheckId::StaleNoncurrentVersions, suspended, Classification::NotEligible);
    let priced_e = ev(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(100),
        Some(95),
        None,
        None,
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        priced_e,
        Classification::NotAssessed(NotAssessedReason::MissingStaleRate),
    );
}

fn witness_protection_does_not_create_price() {
    let locked = ev(
        VersioningState::Enabled,
        BucketProtection::ObjectLockEnabled,
        Some(100),
        Some(95),
        None,
        None,
    );
    let priced = Classification::NotAssessed(NotAssessedReason::MissingStaleRate);
    assert_no_guidance(priced, locked, CheckId::StaleNoncurrentVersions);
    let hold = with_marker_conditions(
        ev(
            VersioningState::Enabled,
            BucketProtection::LegalHoldActive,
            None,
            None,
            Some(5000),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    assert_no_guidance(
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate),
        hold,
        CheckId::ExpiredDeleteMarkers,
    );
}

fn witness_minimum_billable_quantities() {
    let below_stale = ev(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(0),
        Some(95),
        None,
        None,
    );
    let minimum_stale = ev(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(1),
        Some(95),
        None,
        None,
    );
    let below_markers = with_marker_conditions(
        ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(999),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    let minimum_markers = with_marker_conditions(
        ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(1000),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        below_stale,
        Classification::NotEligible,
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        minimum_stale,
        Classification::NotAssessed(NotAssessedReason::MissingStaleRate),
    );
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        below_markers,
        Classification::NotEligible,
    );
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        minimum_markers,
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate),
    );
}

fn witness_public_assessment_keeps_distinct_ids_unpriced() {
    let stale_evidence = ev(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(100),
        Some(95),
        None,
        None,
    );
    let marker_evidence = with_marker_conditions(
        ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(2500),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    let rates = S3Rates::unresolved();
    let stale = assess(CheckId::StaleNoncurrentVersions, stale_evidence, rates);
    let markers = assess(CheckId::ExpiredDeleteMarkers, marker_evidence, rates);
    proof! {
        assert(assessment_matches_spec(
            stale,
            CheckId::StaleNoncurrentVersions,
            stale_evidence,
            rates,
        ));
        assert(assessment_matches_spec(
            markers,
            CheckId::ExpiredDeleteMarkers,
            marker_evidence,
            rates,
        ));
    }
    let stale_id = CheckId::StaleNoncurrentVersions.as_str();
    let marker_id = CheckId::ExpiredDeleteMarkers.as_str();
    proof! {
        reveal(check_id_spec);
        reveal(policy_for_spec);
        reveal(assess_spec);
        reveal(classify_spec);
        reveal(stale_quantities_valid);
        reveal(marker_quantities_valid);
        reveal(guidance);
        assert(stale.id@ == stale_id@) by {
            reveal(assess_spec);
            reveal(check_id_spec);
        }
        assert(markers.id@ == marker_id@) by {
            reveal(assess_spec);
            reveal(check_id_spec);
        }
        assert(stale.evidence == stale_evidence) by {
            reveal(assess_spec);
        }
        assert(markers.evidence == marker_evidence) by {
            reveal(assess_spec);
        }
        assert(stale.check == CheckId::StaleNoncurrentVersions) by {
            reveal(assess_spec);
        }
        assert(markers.check == CheckId::ExpiredDeleteMarkers) by {
            reveal(assess_spec);
        }
        assert(stale.outcome == AssessmentOutcome::Unpriced(
            UnpricedReason::NotAssessed(NotAssessedReason::MissingStaleRate),
        )) by {
            reveal(assess_spec);
            reveal(classify_spec);
        }
        assert(markers.outcome == AssessmentOutcome::Unpriced(
            UnpricedReason::NotAssessed(NotAssessedReason::MissingMarkerRate),
        )) by {
            reveal(assess_spec);
            reveal(classify_spec);
        }
        assert(markers.check == CheckId::ExpiredDeleteMarkers) by {
            reveal(assess_spec);
        }
        assert(stale.remediation == None && markers.remediation == None) by {
            reveal(assess_spec);
            reveal(guidance);
        }
    }
}

fn witness_custom_policy_cannot_override_stable_id() {
    let stale = policy_for_verified(CheckId::StaleNoncurrentVersions);
    let altered = CheckPolicy { minimum_billable_quantity: 0, ..stale };
    let evidence = ev(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(100),
        Some(95),
        None,
        None,
    );
    let rates = S3Rates::unresolved();
    let result = classify_with_policy(CheckId::StaleNoncurrentVersions, evidence, rates, altered);
    assert!(result == Classification::NotEligible);
    assert(Classification::NotEligible == classify_with_policy_spec(
        CheckId::StaleNoncurrentVersions,
        evidence,
        altered,
    ));
}

fn witness_policy_rows_are_distinct_and_complete() {
    let stale = policy_for_verified(CheckId::StaleNoncurrentVersions);
    let markers = policy_for_verified(CheckId::ExpiredDeleteMarkers);
    proof! {
        reveal(check_id_spec);
        assert(stale.id@ == check_id_spec(CheckId::StaleNoncurrentVersions)@);
        assert(markers.id@ == check_id_spec(CheckId::ExpiredDeleteMarkers)@);
    }
    assert(stale.id@ != markers.id@);
    proof! {
        reveal(policy_for_spec);
        assert(stale.aws_source@ == policy_for_spec(CheckId::StaleNoncurrentVersions).aws_source@);
        assert(markers.aws_source@ == policy_for_spec(CheckId::ExpiredDeleteMarkers).aws_source@);
        assert(stale.priced_quantity_units@ == policy_for_spec(CheckId::StaleNoncurrentVersions).priced_quantity_units@);
        assert(markers.priced_quantity_units@ == policy_for_spec(CheckId::ExpiredDeleteMarkers).priced_quantity_units@);
    }
    proof! {
        reveal(policy_for_spec);
        assert(stale.pricing_unit_authority@ == policy_for_spec(CheckId::StaleNoncurrentVersions).pricing_unit_authority@);
        assert(markers.pricing_unit_authority@ == policy_for_spec(CheckId::ExpiredDeleteMarkers).pricing_unit_authority@);
        assert(stale.pricing_authority@ == policy_for_spec(CheckId::StaleNoncurrentVersions).pricing_authority@);
        assert(markers.pricing_authority@ == policy_for_spec(CheckId::ExpiredDeleteMarkers).pricing_authority@);
        assert(stale.pricing_source@ == policy_for_spec(CheckId::StaleNoncurrentVersions).pricing_source@);
        assert(markers.pricing_source@ == policy_for_spec(CheckId::ExpiredDeleteMarkers).pricing_source@);
        assert(stale.pricing_effective_date@ == policy_for_spec(CheckId::StaleNoncurrentVersions).pricing_effective_date@);
        assert(markers.pricing_effective_date@ == policy_for_spec(CheckId::ExpiredDeleteMarkers).pricing_effective_date@);
        assert(stale.pricing_scope@ == policy_for_spec(CheckId::StaleNoncurrentVersions).pricing_scope@);
        assert(markers.pricing_scope@ == policy_for_spec(CheckId::ExpiredDeleteMarkers).pricing_scope@);
        assert(stale.pricing_currency@ == policy_for_spec(CheckId::StaleNoncurrentVersions).pricing_currency@);
        assert(markers.pricing_currency@ == policy_for_spec(CheckId::ExpiredDeleteMarkers).pricing_currency@);
    }
    assert(stale.minimum_billable_quantity == 1 && stale.lookback_days == 90);
    assert(markers.minimum_billable_quantity == 1000 && markers.lookback_days == 0);
    assert(stale.eligible_kind@ == "s3.bucket.versioning_enabled"@);
    assert(markers.eligible_kind@ == "s3.bucket.versioning_enabled"@);
}

fn witness_marker_lifecycle_has_no_day_lookback() {
    let qualifying = with_marker_conditions(
        ev_with_qualified_markers(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            None,
            Some(2500),
            Some(1000),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    let result = assess(CheckId::ExpiredDeleteMarkers, qualifying, rates_all());
    proof! {
        reveal(check_id_spec);
        reveal(policy_for_spec);
        reveal(assess_spec);
        reveal(classify_spec);
        reveal(marker_quantities_valid);
        reveal(guidance);
        assert(result.outcome == AssessmentOutcome::Unpriced(
            UnpricedReason::NotAssessed(NotAssessedReason::MissingMarkerRate)
        )) by {
            reveal(assess_spec);
            reveal(classify_spec);
        }
        assert(result.id@ == check_id_spec(CheckId::ExpiredDeleteMarkers)@) by {
            reveal(assess_spec);
            reveal(check_id_spec);
        }
        assert(result.evidence == qualifying) by {
            reveal(assess_spec);
        }
    }
}

fn witness_stale_price_requires_catalog_resolution() {
    let mut gib: i128 = 1;
    let mut age: i128 = 90;
    while gib < 2
        invariant
            gib >= 1 && gib <= 2 && age == gib + 89,
        decreases 2 - gib,
    {
        let e = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            Some(gib),
            Some(age),
            None,
            None,
        );
        let result = classify(CheckId::StaleNoncurrentVersions, e, rates_all());
        proof! {
            reveal(classify_spec);
            reveal(stale_quantities_valid);
            assert(result == Classification::NotAssessed(NotAssessedReason::MissingStaleRate)) by {
                reveal(classify_spec);
            }
        }
        gib = gib + 1;
        age = age + 1;
    }
}

fn witness_marker_quantity_requires_catalog_resolution() {
    let mut count: i128 = 1000;
    while count < 1002
        invariant
            count >= 1000 && count <= 1002,
        decreases 1002 - count,
    {
        let e = with_marker_conditions(
            ev(
                VersioningState::Enabled,
                BucketProtection::Unprotected,
                None,
                None,
                Some(count),
                Some(true),
            ),
            Some(true),
            Some(true),
        );
        let result = classify(CheckId::ExpiredDeleteMarkers, e, rates_all());
        proof! {
            reveal(classify_spec);
            reveal(marker_quantities_valid);
            assert(result == Classification::NotAssessed(NotAssessedReason::MissingMarkerRate)) by {
                reveal(classify_spec);
            }
        }
        count = count + 1;
    }
}

fn main() {
}

}
