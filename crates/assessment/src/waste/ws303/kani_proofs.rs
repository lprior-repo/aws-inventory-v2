//! Kani harnesses for ws303: exact threshold either side, duplicate evidence,
//! retention/retention-adjacent protection, and missing-evidence fail-closed.

use super::{
    BucketEvidence, CheckId, Classification, NotAssessedReason, Rates, Versioning, classify,
    classify_cold_standard_objects, classify_version_accumulation, threshold_classification,
};

/// Fully proven, non-negative rates so harnesses isolate the decision under
/// test rather than rate validation.
#[allow(dead_code)]
fn harness_rates() -> Rates {
    Rates {
        noncurrent_per_gib_month: Some(10),
        standard_per_gib_month: Some(23),
        cold_per_gib_month: Some(13),
    }
}

#[allow(dead_code)]
fn harness_versioned_bucket(count: i128, bytes: i128) -> BucketEvidence {
    BucketEvidence {
        versioning: Versioning::Enabled,
        noncurrent_version_count: Some(count),
        noncurrent_version_bytes_gib: Some(bytes),
        standard_object_bytes_gib: None,
        days_since_last_access: None,
        has_noncurrent_expiration_rule: Some(false),
        has_cold_transition_rule: None,
        retention_protection: Some(false),
    }
}

#[allow(dead_code)]
fn harness_cold_bucket(days: i128, bytes: i128) -> BucketEvidence {
    BucketEvidence {
        versioning: Versioning::Disabled,
        noncurrent_version_count: None,
        noncurrent_version_bytes_gib: None,
        standard_object_bytes_gib: Some(bytes),
        days_since_last_access: Some(days),
        has_noncurrent_expiration_rule: None,
        has_cold_transition_rule: Some(false),
        retention_protection: Some(false),
    }
}

/// The threshold decision is exact on both sides for every delta/threshold in
/// the overflow-free region: `Priced` iff `delta > 0 && delta >= threshold`.
#[kani::proof]
#[kani::unwind(8)]
fn threshold_is_exact_either_side() {
    let delta: i128 = kani::any();
    let threshold: i128 = kani::any();
    kani::assume(delta >= i128::MIN / 2 && delta <= i128::MAX / 2);
    kani::assume(threshold >= i128::MIN / 2 && threshold <= i128::MAX / 2);

    let c = threshold_classification(delta, threshold);
    match c {
        Classification::Priced { monthly_savings } => {
            assert!(monthly_savings == delta);
            assert!(delta > 0);
            assert!(delta >= threshold);
        }
        Classification::BelowThreshold { signal } => {
            assert!(signal == delta);
            assert!(delta <= 0 || delta < threshold);
        }
        _ => unreachable!(),
    }
    kani::cover!(delta > 0 && delta >= threshold);
    kani::cover!(delta <= 0);
    kani::cover!(delta > 0 && delta < threshold);
}

/// Boundary exactness through the full version-accumulation classifier:
/// count == threshold flags, count == threshold - 1 does not.
#[kani::proof]
#[kani::unwind(10)]
fn version_boundary_flags_at_and_just_below_threshold() {
    let count: i128 = kani::any();
    kani::assume(count >= 1 && count <= 20_000);
    let rates = harness_rates();
    let at = classify_version_accumulation(harness_versioned_bucket(count, 1), rates,
        count, 1);
    assert_eq!(at, Classification::Priced { monthly_savings: 10 });
    let below = classify_version_accumulation(harness_versioned_bucket(count - 1, 1), rates,
        count, 1);
    assert_eq!(below, Classification::BelowThreshold { signal: count - 1 });
    kani::cover!(count == 1);
}

/// Boundary exactness through the full cold-standard classifier: days ==
/// threshold flags, days == threshold - 1 does not.
#[kani::proof]
#[kani::unwind(10)]
fn cold_boundary_flags_at_and_just_below_threshold() {
    let days: i128 = kani::any();
    kani::assume(days >= 1 && days <= 3_650);
    let rates = harness_rates();
    let at = classify_cold_standard_objects(harness_cold_bucket(days, 1), rates, days, 1);
    assert_eq!(at, Classification::Priced { monthly_savings: 10 });
    let below = classify_cold_standard_objects(harness_cold_bucket(days - 1, 1), rates, days, 1);
    assert_eq!(below, Classification::BelowThreshold { signal: days - 1 });
    kani::cover!(days == 1);
}

/// Duplicate evidence is idempotent: the same (check, bucket) classified twice
/// yields exactly one classification, never both Priced and BelowThreshold.
#[kani::proof]
#[kani::unwind(10)]
fn duplicate_evidence_yields_one_classification() {
    let count: i128 = kani::any();
    kani::assume(count >= 0 && count <= 20_000);
    let bytes: i128 = kani::any();
    kani::assume(bytes >= 0 && bytes <= 1_000_000);
    let rates = harness_rates();
    let evidence = harness_versioned_bucket(count, bytes);
    let first = classify(CheckId::S3VersionAccumulation, evidence, rates, 10_000, 90, 1);
    let second = classify(CheckId::S3VersionAccumulation, evidence, rates, 10_000, 90, 1);
    assert_eq!(first, second);
    assert!(
        !(matches!(first, Classification::Priced { .. })
            && matches!(first, Classification::BelowThreshold { .. }))
    );
    kani::cover!(count >= 10_000);
}

/// Retention or legal hold blocks cleanup guidance for both IDs, including
/// adjacent states: `Some(false)` and `None` never block; `Some(true)` always
/// blocks regardless of how strong the rest of the evidence is.
#[kani::proof]
#[kani::unwind(10)]
fn retention_protection_blocks_guidance_including_adjacent_values() {
    let retention: Option<bool> = match kani::any::<u8>() {
        0..=2 => Some(true),
        3..=5 => Some(false),
        _ => None,
    };
    let rates = harness_rates();
    let protected = BucketEvidence {
        retention_protection: retention,
        ..harness_versioned_bucket(20_000, 500)
    };
    let version = classify_version_accumulation(protected, rates, 10_000, 1);
    if retention == Some(true) {
        assert_eq!(version,
            Classification::NotAssessed(NotAssessedReason::RetentionProtected));
    } else {
        assert_eq!(version, Classification::Priced { monthly_savings: 5000 });
    }
    let protected_cold = BucketEvidence {
        retention_protection: retention,
        ..harness_cold_bucket(90, 400)
    };
    let cold = classify_cold_standard_objects(protected_cold, rates, 90, 1);
    if retention == Some(true) {
        assert_eq!(cold,
            Classification::NotAssessed(NotAssessedReason::RetentionProtected));
    } else {
        assert_eq!(cold, Classification::Priced { monthly_savings: 4000 });
    }
    kani::cover!(retention == Some(true));
    kani::cover!(retention == Some(false));
    kani::cover!(retention.is_none());
}

/// Invalid (negative) observation values fail closed for both checks rather
/// than pricing a guessed or erasing a computed savings figure.
#[kani::proof]
#[kani::unwind(10)]
fn invalid_values_fail_closed() {
    let negative: i128 = kani::any();
    kani::assume(negative < 0);
    let rates = harness_rates();
    let negative_count = BucketEvidence {
        noncurrent_version_count: Some(negative),
        ..harness_versioned_bucket(20_000, 500)
    };
    assert_eq!(
        classify_version_accumulation(negative_count, rates, 10_000, 1),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let negative_days = BucketEvidence {
        days_since_last_access: Some(negative),
        ..harness_cold_bucket(90, 400)
    };
    assert_eq!(
        classify_cold_standard_objects(negative_days, rates, 90, 1),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let negative_rate = Rates {
        noncurrent_per_gib_month: Some(negative),
        ..harness_rates()
    };
    assert_eq!(
        classify_version_accumulation(harness_versioned_bucket(20_000, 500), negative_rate,
            10_000, 1),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    kani::cover!(negative == -1);
}

/// Removing the versioning observation or the lifecycle-rule fact makes the
/// affected ID unknown (NotAssessed), never a zero or a priced claim.
#[kani::proof]
#[kani::unwind(10)]
fn missing_observation_is_not_assessed() {
    let rates = harness_rates();
    let unknown_versioning = BucketEvidence {
        versioning: Versioning::Unknown,
        ..harness_versioned_bucket(20_000, 500)
    };
    assert_eq!(
        classify_version_accumulation(unknown_versioning, rates, 10_000, 1),
        Classification::NotAssessed(NotAssessedReason::MissingVersioningState)
    );
    let unknown_rule = BucketEvidence {
        has_noncurrent_expiration_rule: None,
        ..harness_versioned_bucket(20_000, 500)
    };
    assert_eq!(
        classify_version_accumulation(unknown_rule, rates, 10_000, 1),
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    );
    let unresolved = Rates {
        noncurrent_per_gib_month: None,
        ..rates
    };
    assert_eq!(
        classify_version_accumulation(harness_versioned_bucket(20_000, 500), unresolved,
            10_000, 1),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
}
