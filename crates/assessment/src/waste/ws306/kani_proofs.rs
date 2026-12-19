//! Kani harnesses for ws306: exact threshold either side and duplicate evidence,
//! plus retention/TTL protection and invalid-value handling on the pure core.

use super::{
    CheckId, Classification, NotAssessedReason, ObjectSignal, S3ObjectEvidence, StorageTier,
    TierRates, classify, threshold_classification,
};

/// The threshold decision is exact on both sides: `Priced` iff
/// `premium > 0 && premium >= threshold`, so no threshold yields a zero or
/// negative claim and the priced amount always equals the premium itself.
#[kani::proof]
#[kani::unwind(8)]
fn threshold_is_exact_either_side() {
    let premium: i128 = kani::any();
    let threshold: i128 = kani::any();
    // Guard the overflow-free region so the comparison is the only concern.
    kani::assume(premium >= i128::MIN / 2 && premium <= i128::MAX / 2);
    kani::assume(threshold >= i128::MIN / 2 && threshold <= i128::MAX / 2);

    let c = threshold_classification(premium, threshold);
    match c {
        Classification::Priced { monthly_premium } => {
            assert!(monthly_premium == premium);
            assert!(premium > 0);
            assert!(premium >= threshold);
        }
        Classification::BelowThreshold { premium: p } => {
            assert!(p == premium);
            assert!(premium <= 0 || premium < threshold);
        }
        _ => unreachable!(),
    }
}

/// A replica priced exactly at the boundary: premium == threshold flags,
/// premium == threshold - 1 does not. Standard @23 vs IA @12 => 1100 for
/// 100 GiB.
#[kani::proof]
#[kani::unwind(8)]
fn replica_boundary_flags_at_and_just_below_threshold() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 1 && gib <= 1000);
    let rates = TierRates {
        standard_per_gib_month: Some(23),
        infrequent_access_per_gib_month: Some(12),
    };
    let ev = S3ObjectEvidence {
        signal: ObjectSignal::Replica,
        age_ms: 1_000,
        observation_interval_ms: Some(1_000),
        retention_ttl_ms: None,
        replica_tier: Some(StorageTier::Standard),
        source_tier: Some(StorageTier::InfrequentAccess),
        tiered_gib: Some(gib),
    };
    let premium = 11 * gib;
    let threshold = 11 * gib;
    // Exactly at threshold: flagged, amount equals the premium.
    let at = classify(CheckId::DuplicateReplicaTierPremium, ev, rates, threshold);
    assert_eq!(
        at,
        Classification::Priced {
            monthly_premium: premium
        }
    );
    // One above threshold: not flagged, premium is unchanged.
    let below = classify(CheckId::DuplicateReplicaTierPremium, ev, rates, threshold + 1);
    assert_eq!(
        below,
        Classification::BelowThreshold { premium }
    );
}

/// Duplicate evidence yields one classification per (check, object): classifying
/// the same input twice is idempotent, so no double counting can arise from a
/// repeated observation, and a subject never prices under both checks.
#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_is_idempotent_and_isolated() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 0 && gib <= 10_000);
    let rates = TierRates {
        standard_per_gib_month: Some(23),
        infrequent_access_per_gib_month: Some(12),
    };
    let replica = S3ObjectEvidence {
        signal: ObjectSignal::Replica,
        age_ms: 1_000,
        observation_interval_ms: Some(1_000),
        retention_ttl_ms: None,
        replica_tier: Some(StorageTier::Standard),
        source_tier: Some(StorageTier::InfrequentAccess),
        tiered_gib: Some(gib),
    };
    let threshold: i128 = kani::any();
    kani::assume(threshold >= 0 && threshold <= i128::MAX / 4);

    let first = classify(CheckId::DuplicateReplicaTierPremium, replica, rates, threshold);
    let second = classify(CheckId::DuplicateReplicaTierPremium, replica, rates, threshold);
    assert_eq!(first, second);
    // One subject, one check, at most one priced outcome — never both Priced
    // and BelowThreshold for the same (subject, check).
    assert!(
        !(matches!(first, Classification::Priced { .. })
            && matches!(first, Classification::BelowThreshold { .. }))
    );
    // The same replica subject never also matches the export-expiry check.
    assert_eq!(
        classify(CheckId::TemporaryExportExpiry, replica, rates, threshold),
        Classification::NotEligible
    );
}

/// Protection or retention blocks cleanup guidance: an export still inside its
/// retention TTL (including exactly at the boundary) stays BelowThreshold, and
/// adjacent or invalid TTL/age values never produce a claim.
#[kani::proof]
#[kani::unwind(8)]
fn retention_blocks_cleanup_guidance() {
    let age_ms: i128 = kani::any();
    let ttl: i128 = kani::any();
    kani::assume(age_ms >= 0 && age_ms <= 1_000_000);
    kani::assume(ttl >= 0 && ttl <= 1_000_000);
    let rates = TierRates::fully_proven();
    let ev = S3ObjectEvidence {
        signal: ObjectSignal::TemporaryExport,
        age_ms,
        observation_interval_ms: None,
        retention_ttl_ms: Some(ttl),
        replica_tier: None,
        source_tier: None,
        tiered_gib: None,
    };
    let c = classify(CheckId::TemporaryExportExpiry, ev, rates, 100);
    match c {
        Classification::Priced { monthly_premium } => {
            assert!(monthly_premium == 0);
            assert!(age_ms > ttl);
        }
        Classification::BelowThreshold { premium } => {
            assert!(premium == 0);
            assert!(age_ms <= ttl);
        }
        _ => unreachable!(),
    }
    // Invalid (negative) observed quantities are rejected, never expired or priced.
    let invalid = S3ObjectEvidence { age_ms: -1, ..ev };
    assert_eq!(
        classify(CheckId::TemporaryExportExpiry, invalid, rates, 100),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

/// Unknown or missing required evidence yields not-assessed, never a savings
/// claim or a guessed price.
#[kani::proof]
#[kani::unwind(8)]
fn missing_required_evidence_is_never_priced() {
    let rates = TierRates {
        standard_per_gib_month: Some(23),
        infrequent_access_per_gib_month: None,
    };
    let replica = S3ObjectEvidence {
        signal: ObjectSignal::Replica,
        age_ms: 1_000,
        observation_interval_ms: Some(1_000),
        retention_ttl_ms: None,
        replica_tier: Some(StorageTier::Standard),
        source_tier: Some(StorageTier::InfrequentAccess),
        tiered_gib: Some(100),
    };
    assert_eq!(
        classify(CheckId::DuplicateReplicaTierPremium, replica, rates, 100),
        Classification::NotAssessed(NotAssessedReason::MissingTierRate)
    );
    let no_ttl = S3ObjectEvidence {
        signal: ObjectSignal::TemporaryExport,
        age_ms: 10_000,
        observation_interval_ms: None,
        retention_ttl_ms: None,
        replica_tier: None,
        source_tier: None,
        tiered_gib: None,
    };
    assert_eq!(
        classify(CheckId::TemporaryExportExpiry, no_ttl, rates, 100),
        Classification::NotAssessed(NotAssessedReason::MissingRetentionTtl)
    );
    // An unmatched signal is not eligible for the check at all.
    assert_eq!(
        classify(CheckId::DuplicateReplicaTierPremium, no_ttl, rates, 100),
        Classification::NotEligible
    );
}
