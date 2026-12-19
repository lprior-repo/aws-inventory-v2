//! Kani harnesses for ws302 against the real pure classifier.

use super::{
    BucketEvidence, BucketProtection, CheckId, Classification, NotAssessedReason, S3Rates,
    VersioningState, cleanup_guidance, classify, policy_for,
};

fn stale(gib: i128, age: i128, protection: BucketProtection) -> BucketEvidence {
    BucketEvidence {
        versioning: VersioningState::Enabled,
        protection,
        noncurrent_gib: Some(gib),
        oldest_noncurrent_age_days: Some(age),
        delete_marker_count: None,
        oldest_marker_age_days: None,
        marker_expire_days: None,
    }
}

fn markers(count: i128, age: i128, window: i128, protection: BucketProtection) -> BucketEvidence {
    BucketEvidence {
        versioning: VersioningState::Enabled,
        protection,
        noncurrent_gib: None,
        oldest_noncurrent_age_days: None,
        delete_marker_count: Some(count),
        oldest_marker_age_days: Some(age),
        marker_expire_days: Some(window),
    }
}

fn rates(stale_rate: i128, marker_rate: i128) -> S3Rates {
    S3Rates {
        noncurrent_per_gib_month: Some(stale_rate),
        marker_per_1000_month: Some(marker_rate),
    }
}

/// The stale boundary is exact for every bounded positive integer rate.
#[kani::proof]
#[kani::unwind(8)]
fn stale_exact_threshold_and_one_below() {
    let rate: i128 = kani::any();
    kani::assume(rate >= 1 && rate <= 100);
    let threshold = rate * 80;
    let at = classify(
        CheckId::StaleNoncurrentVersions,
        stale(80, 90, BucketProtection::Unprotected),
        rates(rate, 30),
    );
    assert_eq!(at, Classification::Priced { monthly_cents: threshold });
    let below = classify(
        CheckId::StaleNoncurrentVersions,
        stale(79, 90, BucketProtection::Unprotected),
        rates(rate, 30),
    );
    assert_eq!(below, Classification::BelowThreshold { delta_cents: rate * 79 });
}

/// The expired-marker boundary is exact; 999 remainder markers do not create
/// a priced quantity, and both outcomes remain isolated to the marker ID.
#[kani::proof]
#[kani::unwind(8)]
fn marker_exact_threshold_remainder_and_id_isolation() {
    let rate: i128 = kani::any();
    kani::assume(rate >= 1 && rate <= 100);
    let threshold = rate * 2;
    let at = classify(
        CheckId::ExpiredDeleteMarkers,
        markers(2000, 30, 30, BucketProtection::Unprotected),
        rates(5, rate),
    );
    assert_eq!(at, Classification::Priced { monthly_cents: threshold });
    let remainder = classify(
        CheckId::ExpiredDeleteMarkers,
        markers(999, 40, 30, BucketProtection::Unprotected),
        rates(5, rate),
    );
    assert_eq!(remainder, Classification::BelowThreshold { delta_cents: 0 });
    let stale_check_on_marker_evidence = classify(
        CheckId::StaleNoncurrentVersions,
        markers(2000, 30, 30, BucketProtection::Unprotected),
        rates(5, rate),
    );
    assert_eq!(
        stale_check_on_marker_evidence,
        Classification::NotAssessed(NotAssessedReason::MissingNoncurrentAge)
    );
}

/// Reprocessing one observation does not alter its single per-ID outcome.
#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_is_idempotent_per_check_id() {
    let gib: i128 = kani::any();
    let age: i128 = kani::any();
    let count: i128 = kani::any();
    let marker_age: i128 = kani::any();
    let window: i128 = kani::any();
    kani::assume(gib >= 0 && gib <= 1000);
    kani::assume(age >= 0 && age <= 365);
    kani::assume(count >= 0 && count <= 20_000);
    kani::assume(marker_age >= 0 && marker_age <= 365);
    kani::assume(window >= 0 && window <= 365);
    let evidence = BucketEvidence {
        versioning: VersioningState::Enabled,
        protection: BucketProtection::Unprotected,
        noncurrent_gib: Some(gib),
        oldest_noncurrent_age_days: Some(age),
        delete_marker_count: Some(count),
        oldest_marker_age_days: Some(marker_age),
        marker_expire_days: Some(window),
    };
    let price = rates(5, 30);
    let stale_first = classify(CheckId::StaleNoncurrentVersions, evidence, price);
    let stale_duplicate = classify(CheckId::StaleNoncurrentVersions, evidence, price);
    let marker_first = classify(CheckId::ExpiredDeleteMarkers, evidence, price);
    let marker_duplicate = classify(CheckId::ExpiredDeleteMarkers, evidence, price);
    assert_eq!(stale_first, stale_duplicate);
    assert_eq!(marker_first, marker_duplicate);
    assert!(matches!(
        stale_first,
        Classification::Priced { .. }
            | Classification::BelowThreshold { .. }
            | Classification::NotAssessed(_)
            | Classification::NotEligible
    ));
}

/// Protection and retention states block stale-expiry cleanup guidance while
/// leaving the independently priced marker signal unchanged.
#[kani::proof]
#[kani::unwind(8)]
fn protection_and_retention_block_stale_cleanup_guidance() {
    let locked = stale(100, 95, BucketProtection::ObjectLockEnabled);
    let held = stale(100, 95, BucketProtection::LegalHoldActive);
    let locked_result = classify(CheckId::StaleNoncurrentVersions, locked, rates(5, 30));
    let held_result = classify(CheckId::StaleNoncurrentVersions, held, rates(5, 30));
    assert_eq!(locked_result, Classification::Priced { monthly_cents: 500 });
    assert_eq!(held_result, Classification::Priced { monthly_cents: 500 });
    assert_eq!(cleanup_guidance(locked_result, locked, CheckId::StaleNoncurrentVersions), None);
    assert_eq!(cleanup_guidance(held_result, held, CheckId::StaleNoncurrentVersions), None);

    let markers = markers(5000, 40, 30, BucketProtection::LegalHoldActive);
    let marker_result = classify(CheckId::ExpiredDeleteMarkers, markers, rates(5, 30));
    assert_eq!(marker_result, Classification::Priced { monthly_cents: 150 });
    assert_eq!(
        cleanup_guidance(marker_result, markers, CheckId::ExpiredDeleteMarkers),
        Some(super::Remediation::RemoveExpiredMarkers)
    );
    assert_eq!(policy_for(CheckId::StaleNoncurrentVersions).check, CheckId::StaleNoncurrentVersions);
    assert_eq!(policy_for(CheckId::ExpiredDeleteMarkers).check, CheckId::ExpiredDeleteMarkers);
}
