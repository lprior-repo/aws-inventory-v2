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

/// Both tier rates resolved.
pub open spec fn rates_all() -> TierRates {
    TierRates { standard_per_gib_month: Some(23), infrequent_access_per_gib_month: Some(12) }
}

/// Unresolved infrequent-access rate.
pub open spec fn rates_missing_ia() -> TierRates {
    TierRates { standard_per_gib_month: Some(23), infrequent_access_per_gib_month: None }
}

/// Deployed replica example: 100 GiB standard @23/GiB-mo vs IA @12/GiB-mo
/// => premium 1100 >= 100 threshold => Priced(1100), the replica ID only.
fn witness_replica_priced() {
    assert(classify(CheckId::DuplicateReplicaTierPremium, replica_ev(100), rates_all(), 100)
        == Classification::Priced { monthly_premium: 1100 });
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
    ) == Classification::Priced { monthly_premium: 0 });
}

/// Replica-only interval evidence cannot suppress a valid export TTL decision.
fn witness_replica_interval_does_not_contaminate_export() {
    let zero_interval_export = S3ObjectEvidence {
        observation_interval_ms: Some(0),
        ..export_ev(10_000, Some(5_000))
    };
    assert(classify(
        CheckId::TemporaryExportExpiry,
        zero_interval_export,
        rates_all(),
        100,
    ) == Classification::Priced { monthly_premium: 0 });

    let invalid_interval_export = S3ObjectEvidence {
        observation_interval_ms: Some(-1),
        ..export_ev(1_000, Some(5_000))
    };
    assert(classify(
        CheckId::TemporaryExportExpiry,
        invalid_interval_export,
        rates_all(),
        100,
    ) == Classification::BelowThreshold { premium: 0 });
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
    let no_replica_tier = S3ObjectEvidence {
        replica_tier: None,
        ..replica_ev(100)
    };
    assert(classify(
        CheckId::DuplicateReplicaTierPremium,
        no_replica_tier,
        rates_all(),
        100,
    ) == Classification::NotAssessed(NotAssessedReason::MissingReplicaTier));

    let no_source_tier = S3ObjectEvidence {
        source_tier: None,
        ..replica_ev(100)
    };
    assert(classify(
        CheckId::DuplicateReplicaTierPremium,
        no_source_tier,
        rates_all(),
        100,
    ) == Classification::NotAssessed(NotAssessedReason::MissingSourceTier));

    let no_tiered_quantity = S3ObjectEvidence {
        tiered_gib: None,
        ..replica_ev(100)
    };
    assert(classify(
        CheckId::DuplicateReplicaTierPremium,
        no_tiered_quantity,
        rates_all(),
        100,
    ) == Classification::NotAssessed(NotAssessedReason::MissingTieredQuantity));
}

/// Missing, zero, and negative intervals are independent of tiered quantity;
/// restoring a positive interval recovers the real premium.
fn witness_observation_interval_rejection_and_recovery() {
    let missing = S3ObjectEvidence {
        observation_interval_ms: None,
        ..replica_ev(100)
    };
    assert(classify(
        CheckId::DuplicateReplicaTierPremium,
        missing,
        rates_all(),
        100,
    ) == Classification::NotAssessed(NotAssessedReason::MissingObservationInterval));

    let zero = S3ObjectEvidence {
        observation_interval_ms: Some(0),
        ..replica_ev(100)
    };
    assert(classify(
        CheckId::DuplicateReplicaTierPremium,
        zero,
        rates_all(),
        100,
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));

    let invalid = S3ObjectEvidence {
        observation_interval_ms: Some(-1),
        ..replica_ev(100)
    };
    assert(classify(
        CheckId::DuplicateReplicaTierPremium,
        invalid,
        rates_all(),
        100,
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));

    let recovered = S3ObjectEvidence {
        observation_interval_ms: Some(1_000),
        ..missing
    };
    assert(classify(
        CheckId::DuplicateReplicaTierPremium,
        recovered,
        rates_all(),
        100,
    ) == Classification::Priced { monthly_premium: 1100 });

    let recovered_zero = S3ObjectEvidence {
        observation_interval_ms: Some(1_000),
        ..zero
    };
    assert(classify(
        CheckId::DuplicateReplicaTierPremium,
        recovered_zero,
        rates_all(),
        100,
    ) == Classification::Priced { monthly_premium: 1100 });

    let recovered_invalid = S3ObjectEvidence {
        observation_interval_ms: Some(1_000),
        ..invalid
    };
    assert(classify(
        CheckId::DuplicateReplicaTierPremium,
        recovered_invalid,
        rates_all(),
        100,
    ) == Classification::Priced { monthly_premium: 1100 });
}

/// Unresolved infrequent-access rate: MissingTierRate, no priced guess.
fn witness_unresolved_rate_not_assessed() {
    assert(classify(CheckId::DuplicateReplicaTierPremium, replica_ev(100), rates_missing_ia(), 100)
        == Classification::NotAssessed(NotAssessedReason::MissingTierRate));
}

/// Core either-side invariant, proven symbolically for every premium/threshold
/// pair: Priced iff premium >= threshold and savings == premium; BelowThreshold
/// iff premium < threshold or non-positive.
fn witness_threshold_either_side_symbolic() {
    assert(forall|premium: i128, threshold: i128| either_side(premium, threshold));
}

/// Boundary exactness on concrete values: == flags, one below does not.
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

/// Overflow witness on the real shared core: `classify` models the same
/// checked i128 arithmetic as cargo and maps an overflowing multiply to
/// `ArithmeticOverflow` (not-assessed) — no wraparound can ever be priced.
fn witness_overflow_not_assessed() {
    let max: i128 = i128::MAX;
    assert(replica_premium_spec(max, max, 1)
        == Err(NotAssessedReason::ArithmeticOverflow));
    let ev = S3ObjectEvidence {
        signal: ObjectSignal::Replica,
        age_ms: 1_000,
        observation_interval_ms: Some(1_000),
        retention_ttl_ms: None,
        replica_tier: Some(StorageTier::Standard),
        source_tier: Some(StorageTier::InfrequentAccess),
        tiered_gib: Some(max),
    };
    let rates = TierRates {
        standard_per_gib_month: Some(max),
        infrequent_access_per_gib_month: Some(1),
    };
    assert(classify(CheckId::DuplicateReplicaTierPremium, ev, rates, 100)
        == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
}

/// A bounded example exactly at the i128-checked boundary still prices the
/// true delta: premium = 100 GiB * (23 - 12) = 1100.
fn witness_bounded_premium_matches_checked_math() {
    assert(replica_premium_spec(100, 23, 12) == Ok(1100));
    assert(classify(CheckId::DuplicateReplicaTierPremium, replica_ev(100), rates_all(), 100)
        == Classification::Priced { monthly_premium: 1100 });
}

fn main() {
}

} // verus!
