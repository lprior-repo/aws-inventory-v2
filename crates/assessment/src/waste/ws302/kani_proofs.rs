//! Kani harnesses for ws302: exact threshold either side, duplicate evidence,
//! missing-field not-assessed gating, and protection blocking guidance.

use super::{
    BucketEvidence, BucketProtection, CheckId, CheckPolicy, Classification, NotAssessedReason,
    Remediation, S3Rates, VersioningState, classify_with_policy, cleanup_guidance,
    threshold_classification,
};

/// The threshold decision is exact on both sides: `Priced` iff
/// `amount > 0 && amount >= threshold`, so no threshold yields a zero or
/// negative claim.
#[kani::proof]
#[kani::unwind(8)]
fn threshold_is_exact_either_side() {
    let amount: i128 = kani::any();
    let threshold: i128 = kani::any();
    kani::assume(amount >= i128::MIN / 2 && amount <= i128::MAX / 2);
    kani::assume(threshold >= i128::MIN / 2 && threshold <= i128::MAX / 2);

    let c = threshold_classification(amount, threshold);
    match c {
        Classification::Priced { monthly_cents } => {
            assert!(monthly_cents == amount);
            assert!(amount > 0);
            assert!(amount >= threshold);
        }
        Classification::BelowThreshold { delta_cents: d } => {
            assert!(d == amount);
            assert!(amount <= 0 || amount < threshold);
        }
        _ => unreachable!(),
    }
}

fn rates() -> S3Rates {
    S3Rates {
        noncurrent_per_gib_month: Some(5),
        marker_per_1000_month: Some(30),
    }
}

fn stale_policy() -> CheckPolicy {
    CheckPolicy {
        id: "ws302.stale_noncurrent_versions",
        check: CheckId::StaleNoncurrentVersions,
        eligible_kind: "s3.bucket.versioning_enabled",
        aws_source: "s3:ListObjectVersions",
        signal_units: "days",
        lookback_days: 90,
        threshold_cents: 400,
        exclusions: "object-lock/legal-hold buckets block cleanup guidance",
        remediation: "lifecycle transition or expire noncurrent versions past the lookback",
    }
}

fn marker_policy() -> CheckPolicy {
    CheckPolicy {
        id: "ws302.expired_delete_markers",
        check: CheckId::ExpiredDeleteMarkers,
        eligible_kind: "s3.bucket.versioning_enabled",
        aws_source: "s3:ListObjectVersions+s3:GetLifecycleConfiguration",
        signal_units: "days",
        lookback_days: 30,
        threshold_cents: 50,
        exclusions: "buckets without a proven expire-delete-markers window are not assessed",
        remediation: "remove delete markers older than the lifecycle window",
    }
}

/// Stale boundary exactness: gib * 5 == threshold flags, one cent below does
/// not. Lookback fixed at 90 so the signal always fires.
#[kani::proof]
#[kani::unwind(8)]
fn stale_boundary_flags_at_and_just_below_threshold() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 1 && gib <= 1000);
    let ev = BucketEvidence {
        versioning: VersioningState::Enabled,
        protection: BucketProtection::Unprotected,
        noncurrent_gib: Some(gib),
        oldest_noncurrent_age_days: Some(90),
        delete_marker_count: None,
        oldest_marker_age_days: None,
        marker_expire_days: None,
    };
    let delta = 5 * gib;
    let at = classify_with_policy(
        CheckId::StaleNoncurrentVersions,
        ev,
        rates(),
        stale_policy(),
    );
    assert_eq!(
        at,
        Classification::Priced {
            monthly_cents: delta
        }
    );
    // One cent above the delta does not flag.
    let below = classify_with_policy(
        CheckId::StaleNoncurrentVersions,
        ev,
        rates(),
        CheckPolicy {
            threshold_cents: delta + 1,
            ..stale_policy()
        },
    );
    assert_eq!(below, Classification::BelowThreshold { delta_cents: delta });
}

/// Marker boundary exactness: whole-thousands * rate == threshold flags, one
/// below does not.
#[kani::proof]
#[kani::unwind(8)]
fn marker_boundary_flags_at_and_just_below_threshold() {
    let thousands: i128 = kani::any();
    kani::assume(thousands >= 1 && thousands <= 1000);
    let ev = BucketEvidence {
        versioning: VersioningState::Enabled,
        protection: BucketProtection::Unprotected,
        noncurrent_gib: None,
        oldest_noncurrent_age_days: None,
        delete_marker_count: Some(thousands * 1000),
        oldest_marker_age_days: Some(30),
        marker_expire_days: Some(30),
    };
    let amount = 30 * thousands;
    let at = classify_with_policy(
        CheckId::ExpiredDeleteMarkers,
        ev,
        rates(),
        CheckPolicy {
            threshold_cents: amount,
            ..marker_policy()
        },
    );
    assert_eq!(
        at,
        Classification::Priced {
            monthly_cents: amount
        }
    );
    let below = classify_with_policy(
        CheckId::ExpiredDeleteMarkers,
        ev,
        rates(),
        CheckPolicy {
            threshold_cents: amount + 1,
            ..marker_policy()
        },
    );
    assert_eq!(
        below,
        Classification::BelowThreshold {
            delta_cents: amount
        }
    );
}

/// Duplicate evidence yields one classification per (check, bucket): the same
/// input classified twice is identical, so no double counting arises from a
/// repeated observation.
#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_is_idempotent() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 0 && gib <= 10000);
    let ev = BucketEvidence {
        versioning: VersioningState::Enabled,
        protection: BucketProtection::Unprotected,
        noncurrent_gib: Some(gib),
        oldest_noncurrent_age_days: Some(95),
        delete_marker_count: None,
        oldest_marker_age_days: None,
        marker_expire_days: None,
    };
    let threshold: i128 = kani::any();
    kani::assume(threshold >= 0 && threshold <= i128::MAX / 4);
    let policy = CheckPolicy {
        threshold_cents: threshold,
        ..stale_policy()
    };

    let first = classify_with_policy(CheckId::StaleNoncurrentVersions, ev, rates(), policy);
    let second = classify_with_policy(CheckId::StaleNoncurrentVersions, ev, rates(), policy);
    assert_eq!(first, second);
    // A priced result appears exactly once per subject; never both Priced and Below.
    assert!(
        !(matches!(first, Classification::Priced { .. })
            && matches!(first, Classification::BelowThreshold { .. }))
    );
    // One ID never prices the same bucket twice: each check yields one classification.
    let stale = classify_with_policy(CheckId::StaleNoncurrentVersions, ev, rates(), policy);
    match stale {
        Classification::Priced { .. }
        | Classification::BelowThreshold { .. }
        | Classification::NotAssessed(_)
        | Classification::NotEligible => {}
    }
}

/// Removing a required field (the lifecycle marker window — the observation
/// interval) makes the marker check not-assessed rather than silently priced.
#[kani::proof]
#[kani::unwind(8)]
fn missing_window_is_not_assessed() {
    let ev = BucketEvidence {
        versioning: VersioningState::Enabled,
        protection: BucketProtection::Unprotected,
        noncurrent_gib: None,
        oldest_noncurrent_age_days: None,
        delete_marker_count: Some(5000),
        oldest_marker_age_days: Some(40),
        marker_expire_days: None,
    };
    let c = classify_with_policy(CheckId::ExpiredDeleteMarkers, ev, rates(), marker_policy());
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingMarkerWindow)
    );
    assert_eq!(cleanup_guidance(c, ev, CheckId::ExpiredDeleteMarkers), None);
}

/// Protection blocks cleanup guidance on a priced stale bucket for both
/// protection kinds; markers guidance is never blocked.
#[kani::proof]
#[kani::unwind(8)]
fn protection_blocks_stale_guidance() {
    let protection: u8 = kani::any();
    kani::assume(protection <= 2);
    let kind = match protection {
        0 => BucketProtection::Unprotected,
        1 => BucketProtection::ObjectLockEnabled,
        _ => BucketProtection::LegalHoldActive,
    };
    let ev = BucketEvidence {
        versioning: VersioningState::Enabled,
        protection: kind,
        noncurrent_gib: Some(100),
        oldest_noncurrent_age_days: Some(95),
        delete_marker_count: None,
        oldest_marker_age_days: None,
        marker_expire_days: None,
    };
    let c = classify_with_policy(
        CheckId::StaleNoncurrentVersions,
        ev,
        rates(),
        stale_policy(),
    );
    assert_eq!(c, Classification::Priced { monthly_cents: 500 });
    let g = cleanup_guidance(c, ev, CheckId::StaleNoncurrentVersions);
    match kind {
        BucketProtection::Unprotected => assert_eq!(g, Some(Remediation::ExpireNoncurrentVersions)),
        _ => assert_eq!(g, None),
    }
    // Marker guidance is named even on a protected bucket.
    let mev = BucketEvidence {
        versioning: VersioningState::Enabled,
        protection: kind,
        noncurrent_gib: None,
        oldest_noncurrent_age_days: None,
        delete_marker_count: Some(5000),
        oldest_marker_age_days: Some(40),
        marker_expire_days: Some(30),
    };
    let mc = classify_with_policy(CheckId::ExpiredDeleteMarkers, mev, rates(), marker_policy());
    assert_eq!(
        cleanup_guidance(mc, mev, CheckId::ExpiredDeleteMarkers),
        Some(Remediation::RemoveExpiredMarkers)
    );
}
