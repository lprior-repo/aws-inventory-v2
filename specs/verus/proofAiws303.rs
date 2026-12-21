#![feature(proc_macro_hygiene)]
//! Unit convention: rates are USD micros per GiB-month; savings, deltas, and
//! thresholds are USD micros per month. 1 USD = 1_000_000 USD micros.
#[path = "../../crates/assessment/src/waste/ws303.rs"]
mod ws303;

use vstd::prelude::*;
use ws303::*;

verus! {

pub open spec fn versioned_bucket(count: i128, bytes: i128) -> BucketEvidence {
    BucketEvidence {
        versioning: Versioning::Enabled,
        noncurrent_version_count: Some(count),
        noncurrent_version_bytes_gib: Some(bytes),
        standard_object_bytes_gib: None,
        days_since_last_access: None,
        lookback_coverage_days: None,
        has_noncurrent_expiration_rule: Some(false),
        has_cold_transition_rule: None,
        retention_protection: Some(false),
    }
}

pub open spec fn cold_bucket(days: i128, bytes: i128) -> BucketEvidence {
    BucketEvidence {
        versioning: Versioning::Disabled,
        noncurrent_version_count: None,
        noncurrent_version_bytes_gib: None,
        standard_object_bytes_gib: Some(bytes),
        days_since_last_access: Some(days),
        lookback_coverage_days: Some(90),
        has_noncurrent_expiration_rule: None,
        has_cold_transition_rule: Some(false),
        retention_protection: Some(false),
    }
}

/// Fixture rates are USD micros per GiB-month, not whole-USD rates.
pub open spec fn resolved_rates() -> Rates {
    Rates::proof_fixture()
}

/// Arithmetic fixture: 20_000 noncurrent versions (>= 10_000) over 500 GiB
/// @ 10 USD micros/(GiB·month) yields 5000 micros/month, the version ID only.
/// The private proof-only rates fixture does not represent deployed price data.
proof fn witness_version_accumulation_priced() {
    let evidence = versioned_bucket(20_000, 500);
    let rates = resolved_rates();
    let c = classify_version_accumulation(evidence, rates, 10_000, 1);
    assert(c == Classification::Priced { monthly_savings: 5000 });
    let c2 = classify(CheckId::S3VersionAccumulation, evidence, rates, 10_000, 90, 1);
    assert(c2 == c);
    assert(classify(CheckId::S3ColdStandardObjects, evidence, rates, 10_000, 90, 1)
        == Classification::NotAssessed(NotAssessedReason::MissingSignal));
}

/// Arithmetic fixture: 90 days untouched, 400 GiB with rates 23 -> 13 USD
/// micros/(GiB·month) yields 4000 micros/month, the cold ID only. The private
/// proof-only rates fixture does not represent deployed price data.
proof fn witness_cold_standard_priced() {
    let evidence = cold_bucket(90, 400);
    let rates = resolved_rates();
    let c = classify_cold_standard_objects(evidence, rates, 90, 1);
    assert(c == Classification::Priced { monthly_savings: 4000 });
    let c2 = classify(CheckId::S3ColdStandardObjects, evidence, rates, 10_000, 90, 1);
    assert(c2 == c);
    assert(classify(CheckId::S3VersionAccumulation, evidence, rates, 10_000, 90, 1)
        == Classification::NotEligible);
}

/// Checked arithmetic is the deployed behavior in both directions. The
/// adverse cold witness is the former spec/native divergence: MAX * 2
/// overflows before the subtraction, so the result is not a priced claim.
proof fn witness_checked_overflow_matches_deployed() {
    let huge = BucketEvidence {
        noncurrent_version_bytes_gib: Some(i128::MAX),
        ..versioned_bucket(20_000, 500)
    };
    let huge_rates = Rates { noncurrent_per_gib_month: Some(i128::MAX), ..resolved_rates() };
    assert(classify_version_accumulation(huge, huge_rates, 10_000, 1)
        == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
    assert(classify(CheckId::S3VersionAccumulation, huge, huge_rates, 10_000, 90, 1)
        == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));

    let cold = BucketEvidence {
        standard_object_bytes_gib: Some(i128::MAX),
        ..cold_bucket(90, 400)
    };
    let cold_rates = Rates {
        standard_per_gib_month: Some(2),
        cold_per_gib_month: Some(1),
        ..resolved_rates()
    };
    assert(classify_cold_standard_objects(cold, cold_rates, 90, 1) == Classification::NotAssessed(
        NotAssessedReason::ArithmeticOverflow,
    ));
    assert(classify(CheckId::S3ColdStandardObjects, cold, cold_rates, 10_000, 90, 1)
        == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
}

/// Removing a required observation (versioning state, lifecycle fact,
/// signal, lookback scope, quantity, or rate) makes the affected ID
/// NotAssessed — unknown is never a zero, a negative, or a priced claim.
proof fn witness_missing_evidence_not_assessed() {
    let rates = resolved_rates();
    let untrusted_rates = Rates {
        authoritative_s3_scope: false,
        ..resolved_rates()
    };
    assert(classify_version_accumulation(
        versioned_bucket(20_000, 500),
        untrusted_rates,
        10_000,
        1,
    ) == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(classify_cold_standard_objects(cold_bucket(90, 400), untrusted_rates, 90, 1)
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let unknown_versioning = BucketEvidence {
        versioning: Versioning::Unknown,
        ..versioned_bucket(20_000, 500)
    };
    assert(classify_version_accumulation(unknown_versioning, rates, 10_000, 1)
        == Classification::NotAssessed(NotAssessedReason::MissingVersioningState));
    let unknown_rule = BucketEvidence {
        has_noncurrent_expiration_rule: None,
        ..versioned_bucket(20_000, 500)
    };
    assert(classify_version_accumulation(unknown_rule, rates, 10_000, 1)
        == Classification::NotAssessed(NotAssessedReason::MissingSignal));
    let no_bytes = BucketEvidence {
        noncurrent_version_bytes_gib: None,
        ..versioned_bucket(20_000, 500)
    };
    assert(classify_version_accumulation(no_bytes, rates, 10_000, 1) == Classification::NotAssessed(
        NotAssessedReason::MissingQuantity,
    ));
    let unresolved = Rates { noncurrent_per_gib_month: None, ..resolved_rates() };
    assert(classify_version_accumulation(versioned_bucket(20_000, 500), unresolved, 10_000, 1)
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let no_days = BucketEvidence { days_since_last_access: None, ..cold_bucket(90, 400) };
    assert(classify_cold_standard_objects(no_days, rates, 90, 1) == Classification::NotAssessed(
        NotAssessedReason::MissingSignal,
    ));
    let short_lookback = BucketEvidence { lookback_coverage_days: Some(30), ..cold_bucket(90, 400) };
    assert(classify_cold_standard_objects(short_lookback, rates, 90, 1) == Classification::NotAssessed(
        NotAssessedReason::MissingSignal,
    ));
    let cold_scope_unknown = BucketEvidence {
        has_cold_transition_rule: None,
        ..cold_bucket(90, 400)
    };
    assert(classify_cold_standard_objects(cold_scope_unknown, rates, 90, 1)
        == Classification::NotAssessed(NotAssessedReason::MissingSignal));
    let cold_no_bytes = BucketEvidence { standard_object_bytes_gib: None, ..cold_bucket(90, 400) };
    assert(classify_cold_standard_objects(cold_no_bytes, rates, 90, 1)
        == Classification::NotAssessed(NotAssessedReason::MissingQuantity));
    let cold_unresolved = Rates { standard_per_gib_month: None, ..resolved_rates() };
    assert(classify_cold_standard_objects(cold_bucket(90, 400), cold_unresolved, 90, 1)
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let cold_rate_unresolved = Rates { cold_per_gib_month: None, ..resolved_rates() };
    assert(classify_cold_standard_objects(cold_bucket(90, 400), cold_rate_unresolved, 90, 1)
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let standard_rate_unresolved = Rates { standard_per_gib_month: None, ..resolved_rates() };
    assert(classify_cold_standard_objects(cold_bucket(90, 400), standard_rate_unresolved, 90, 1)
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(classify(
        CheckId::S3ColdStandardObjects,
        cold_bucket(90, 400),
        standard_rate_unresolved,
        10_000,
        90,
        1,
    ) == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(classify(
        CheckId::S3ColdStandardObjects,
        cold_bucket(90, 400),
        cold_rate_unresolved,
        10_000,
        90,
        1,
    ) == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

/// Active counterexamples never present unverified evidence as a match.
/// A version-only bucket lacks the cold observation and is therefore
/// NotAssessed for that ID; suspended versioning and an existing cold
/// transition rule are NotEligible for their respective checks.
proof fn witness_wrong_signal_is_not_priced() {
    let rates = resolved_rates();
    assert(classify_cold_standard_objects(versioned_bucket(20_000, 500), rates, 90, 1)
        == Classification::NotAssessed(NotAssessedReason::MissingSignal));
    assert(classify_version_accumulation(cold_bucket(90, 400), rates, 10_000, 1)
        == Classification::NotEligible);
    let suspended = BucketEvidence {
        versioning: Versioning::Suspended,
        ..versioned_bucket(20_000, 500)
    };
    assert(classify_version_accumulation(suspended, rates, 10_000, 1)
        == Classification::NotEligible);
    let managed = BucketEvidence { has_cold_transition_rule: Some(true), ..cold_bucket(90, 400) };
    assert(classify_cold_standard_objects(managed, rates, 90, 1) == Classification::NotEligible);
}

/// Retention or legal hold blocks cleanup guidance for both IDs.
proof fn witness_retention_protects() {
    let rates = resolved_rates();
    let protected_version = BucketEvidence {
        retention_protection: Some(true),
        ..versioned_bucket(20_000, 500)
    };
    assert(classify_version_accumulation(protected_version, rates, 10_000, 1)
        == Classification::NotAssessed(NotAssessedReason::RetentionProtected));
    let protected_cold = BucketEvidence {
        retention_protection: Some(true),
        ..cold_bucket(90, 400)
    };
    assert(classify_cold_standard_objects(protected_cold, rates, 90, 1)
        == Classification::NotAssessed(NotAssessedReason::RetentionProtected));
}

/// Core either-side invariant, proven symbolically for every delta and
/// threshold pair in USD micros per month: Priced iff delta > 0 and
/// delta >= threshold with savings == delta; BelowThreshold otherwise and
/// never priced.
proof fn witness_threshold_either_side_symbolic() {
    assert(forall|delta: i128, threshold: i128| either_side(delta, threshold));
}

/// Boundary exactness in USD micros per month: == flags, one below does not.
proof fn witness_threshold_boundary() {
    assert(threshold_classification(100, 100) == Classification::Priced { monthly_savings: 100 });
    assert(threshold_classification(99, 100) == Classification::BelowThreshold { signal: 99 });
    assert(threshold_classification(0, 0) == Classification::BelowThreshold { signal: 0 });
}

/// Negative quantities or rates are rejected before any pricing.
proof fn witness_negative_evidence_invalid() {
    let rates = resolved_rates();
    let negative_count = BucketEvidence {
        noncurrent_version_count: Some(-1),
        ..versioned_bucket(20_000, 500)
    };
    assert(classify_version_accumulation(negative_count, rates, 10_000, 1)
        == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    let negative_cold_rate = Rates { cold_per_gib_month: Some(-13), ..resolved_rates() };
    assert(classify_cold_standard_objects(cold_bucket(90, 400), negative_cold_rate, 90, 1)
        == Classification::NotAssessed(NotAssessedReason::InvalidRate));
}

/// Duplicate evidence is idempotent: the same bucket evidence classified
/// twice yields exactly one classification, so no double counting.
proof fn witness_duplicate_evidence_idempotent() {
    let rates = resolved_rates();
    let evidence = versioned_bucket(20_000, 500);
    let first = classify_version_accumulation(evidence, rates, 10_000, 1);
    let second = classify_version_accumulation(evidence, rates, 10_000, 1);
    assert(first == second);
    assert(first == Classification::Priced { monthly_savings: 5000 });
}

fn main() {
}

} // verus!
