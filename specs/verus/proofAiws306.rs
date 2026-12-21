#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/ws306.rs"]
mod ws306;

use vstd::prelude::*;
use ws306::*;

verus! {

/// Mirrors cargo test fixture `replica`.
pub open spec fn replica_ev(gib: i128) -> S3ObjectEvidence {
    S3ObjectEvidence {
        signal: ObjectSignal::Replica,
        age_ms: 1_000,
        observation_interval_ms: Some(1_000),
        retention_ttl_ms: None,
        replica_tier: Some(StorageTier::Standard),
        source_tier: Some(StorageTier::InfrequentAccess),
        tiered_gib: Some(gib),
    }
}

/// Mirrors cargo test fixture `export`.
pub open spec fn export_ev(age_ms: i128, ttl: Option<i128>) -> S3ObjectEvidence {
    S3ObjectEvidence {
        signal: ObjectSignal::TemporaryExport,
        age_ms,
        observation_interval_ms: None,
        retention_ttl_ms: ttl,
        replica_tier: None,
        source_tier: None,
        tiered_gib: None,
    }
}

/// No production source-class quote is currently resolvable.
pub open spec fn rates_all() -> TierRates {
    TierRates::unavailable()
}

/// Production-facing replica inputs remain not-assessed without a scoped quote.
fn witness_replica_unpriced_without_quote() {
    assert(classify(CheckId::DuplicateReplicaTierPremium, replica_ev(100), rates_all(), 100)
        == Classification::NotAssessed(NotAssessedReason::MissingTierRate));
}

/// A temporary export is NotEligible for the replica premium check.
fn witness_export_not_eligible_for_replica_check() {
    assert(classify(
        CheckId::DuplicateReplicaTierPremium,
        export_ev(10_000, Some(5_000)),
        rates_all(),
        100,
    ) == Classification::NotEligible);
}

/// Expired export flags with a zero premium — the expiry is a hygiene flag,
/// never a billing claim.
fn witness_expired_export_flags_without_amount() {
    assert(classify(
        CheckId::TemporaryExportExpiry,
        export_ev(10_000, Some(5_000)),
        rates_all(),
        100,
    ) == Classification::HygieneFlag);
}

/// Replica-only interval evidence cannot suppress a valid export TTL decision.
fn witness_replica_interval_does_not_contaminate_export() {
    let zero_interval_export = S3ObjectEvidence {
        observation_interval_ms: Some(0),
        ..export_ev(10_000, Some(5_000))
    };
    assert(classify(CheckId::TemporaryExportExpiry, zero_interval_export, rates_all(), 100)
        == Classification::HygieneFlag);

    let invalid_interval_export = S3ObjectEvidence {
        observation_interval_ms: Some(-1),
        ..export_ev(1_000, Some(5_000))
    };
    assert(classify(CheckId::TemporaryExportExpiry, invalid_interval_export, rates_all(), 100)
        == Classification::BelowThreshold { premium: 0 });
}

/// Unexpired export stays BelowThreshold with a zero premium.
fn witness_unexpired_export_below_threshold() {
    assert(classify(CheckId::TemporaryExportExpiry, export_ev(1_000, Some(5_000)), rates_all(), 100)
        == Classification::BelowThreshold { premium: 0 });
}

/// Unknown TTL is never recast as expired: MissingRetentionTtl, no claim.
fn witness_missing_ttl_not_assessed() {
    assert(classify(CheckId::TemporaryExportExpiry, export_ev(10_000, None), rates_all(), 100)
        == Classification::NotAssessed(NotAssessedReason::MissingRetentionTtl));
}

/// Removing any required replica observation makes the affected ID unknown;
/// it cannot silently become a zero or a guessed savings amount.
fn witness_missing_replica_observations_not_assessed() {
    let no_replica_tier = S3ObjectEvidence { replica_tier: None, ..replica_ev(100) };
    assert(classify(CheckId::DuplicateReplicaTierPremium, no_replica_tier, rates_all(), 100)
        == Classification::NotAssessed(NotAssessedReason::MissingReplicaTier));

    let no_source_tier = S3ObjectEvidence { source_tier: None, ..replica_ev(100) };
    assert(classify(CheckId::DuplicateReplicaTierPremium, no_source_tier, rates_all(), 100)
        == Classification::NotAssessed(NotAssessedReason::MissingSourceTier));

    let no_tiered_quantity = S3ObjectEvidence { tiered_gib: None, ..replica_ev(100) };
    assert(classify(CheckId::DuplicateReplicaTierPremium, no_tiered_quantity, rates_all(), 100)
        == Classification::NotAssessed(NotAssessedReason::MissingTieredQuantity));
}

/// Missing, zero, and negative intervals are independently rejected. Restoring
/// a positive interval removes that defect, while absent rates still block price.
fn witness_observation_interval_rejection_and_recovery() {
    let missing = S3ObjectEvidence { observation_interval_ms: None, ..replica_ev(100) };
    assert(classify(CheckId::DuplicateReplicaTierPremium, missing, rates_all(), 100)
        == Classification::NotAssessed(NotAssessedReason::MissingObservationInterval));

    let zero = S3ObjectEvidence { observation_interval_ms: Some(0), ..replica_ev(100) };
    assert(classify(CheckId::DuplicateReplicaTierPremium, zero, rates_all(), 100)
        == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));

    let invalid = S3ObjectEvidence { observation_interval_ms: Some(-1), ..replica_ev(100) };
    assert(classify(CheckId::DuplicateReplicaTierPremium, invalid, rates_all(), 100)
        == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));

    let recovered = S3ObjectEvidence { observation_interval_ms: Some(1_000), ..missing };
    assert(classify(CheckId::DuplicateReplicaTierPremium, recovered, rates_all(), 100)
        == Classification::NotAssessed(NotAssessedReason::MissingTierRate));

    let recovered_zero = S3ObjectEvidence { observation_interval_ms: Some(1_000), ..zero };
    assert(classify(CheckId::DuplicateReplicaTierPremium, recovered_zero, rates_all(), 100)
        == Classification::NotAssessed(NotAssessedReason::MissingTierRate));

    let recovered_invalid = S3ObjectEvidence { observation_interval_ms: Some(1_000), ..invalid };
    assert(classify(CheckId::DuplicateReplicaTierPremium, recovered_invalid, rates_all(), 100)
        == Classification::NotAssessed(NotAssessedReason::MissingTierRate));
}

/// Missing production storage-class rates never produce a priced guess.
fn witness_unresolved_rate_not_assessed() {
    assert(classify(CheckId::DuplicateReplicaTierPremium, replica_ev(100), rates_all(), 100)
        == Classification::NotAssessed(NotAssessedReason::MissingTierRate));
}

/// Pure threshold helper invariant, proven symbolically for every supplied
/// premium/threshold pair; it is not the S3 assessment pricing adapter.
fn witness_threshold_either_side_symbolic() {
    assert(forall|premium: i128, threshold: i128| either_side(premium, threshold));
}

/// Boundary exactness for the pure helper only, not an AWS S3 cost claim.
fn witness_threshold_boundary() {
    assert(threshold_classification(1100, 1100) == Classification::Priced {
        monthly_premium: 1100,
    });
    assert(threshold_classification(1099, 1100) == Classification::BelowThreshold {
        premium: 1099,
    });
    assert(threshold_classification(1101, 1100) == Classification::Priced {
        monthly_premium: 1101,
    });
}

/// Negative tiered quantity is InvalidQuantity, never a priced delta.
fn witness_negative_quantity_invalid() {
    assert(classify(
        CheckId::DuplicateReplicaTierPremium,
        S3ObjectEvidence { tiered_gib: Some(-5i128), ..replica_ev(0) },
        rates_all(),
        100,
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

/// A non-positive threshold never turns a zero premium into a savings claim.
fn witness_zero_premium_zero_threshold() {
    assert(threshold_classification(0, 0) == Classification::BelowThreshold { premium: 0 });
    assert(threshold_classification(-5, -10) == Classification::BelowThreshold { premium: -5 });
}

/// The expiry check never prices a non-zero amount, for every evidence.
fn witness_expiry_never_prices() {
    assert(forall|ev: S3ObjectEvidence, rates: TierRates| expiry_never_prices(ev, rates));
}

/// Verifier-only arithmetic witness. Synthetic rates below are isolated from
/// production-facing inputs and do not serve as AWS evidence.
fn witness_overflow_not_assessed() {
    let max: i128 = i128::MAX;
    assert(replica_premium_spec(max, max, 1) == Err(NotAssessedReason::ArithmeticOverflow));
    let ev = S3ObjectEvidence {
        signal: ObjectSignal::Replica,
        age_ms: 1_000,
        observation_interval_ms: Some(1_000),
        retention_ttl_ms: None,
        replica_tier: Some(StorageTier::Standard),
        source_tier: Some(StorageTier::InfrequentAccess),
        tiered_gib: Some(max),
    };
    let rates = TierRates::proof_fixture(max, 1);
    assert(classify(CheckId::DuplicateReplicaTierPremium, ev, rates, 100)
        == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
}

fn main() {
}

} // verus!
