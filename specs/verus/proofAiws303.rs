#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/ws303.rs"]
mod ws303;

use vstd::prelude::*;
use ws303::*;

verus! {

exec fn versioned_bucket(count: i128, bytes: i128) -> (result: BucketEvidence)
    requires
        count >= 0,
        bytes >= 0,
    ensures
        result.versioning == Versioning::Enabled,
        result.noncurrent_version_count == Some(count),
        result.noncurrent_version_bytes_gib == Some(bytes),
        result.standard_object_bytes_gib == None,
        result.days_since_last_access == None,
        result.lookback_coverage_days == None,
        result.has_noncurrent_expiration_rule == Some(false),
        result.retention_protection == Some(false),
{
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

exec fn cold_bucket(days: i128, bytes: i128) -> (result: BucketEvidence)
    requires
        days >= 0,
        bytes >= 0,
    ensures
        result.versioning == Versioning::Disabled,
        result.noncurrent_version_count == None,
        result.noncurrent_version_bytes_gib == None,
        result.standard_object_bytes_gib == Some(bytes),
        result.days_since_last_access == Some(days),
        result.lookback_coverage_days == Some(90),
        result.has_cold_transition_rule == Some(false),
        result.retention_protection == Some(false),
{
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

exec fn deployed_arithmetic_is_unpriced_without_a_resolver() {
    let version_evidence = versioned_bucket(10_000, 500);
    let rates = Rates::unresolved();
    let version_result = classify_version_accumulation(version_evidence, rates, 10_000, 1);
    assert(version_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let cold_evidence = cold_bucket(90, 400);
    let cold_result = classify_cold_standard_objects(cold_evidence, rates, 90, 1);
    assert(cold_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

exec fn public_api_unpriced_outcomes_are_exact() {
    let evidence = versioned_bucket(10_000, 500);
    let rates = Rates::unresolved();
    let version = classify(CheckId::S3VersionAccumulation, evidence, rates, 10_000, 90, 1);
    assert(version == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let cold_evidence = cold_bucket(90, 400);
    let cold = classify(CheckId::S3ColdStandardObjects, cold_evidence, rates, 10_000, 90, 1);
    assert(cold == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

exec fn versioned_unpriced_and_id_isolated() {
    let evidence = versioned_bucket(20_000, 500);
    let rates = Rates::unresolved();
    let result = classify_version_accumulation(evidence, rates, 10_000, 1);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let through_public_api = classify(
        CheckId::S3VersionAccumulation,
        evidence,
        rates,
        10_000,
        90,
        1,
    );
    let wrong_id = classify(CheckId::S3ColdStandardObjects, evidence, rates, 10_000, 90, 1);
    assert(through_public_api == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(wrong_id == Classification::NotAssessed(NotAssessedReason::MissingSignal));
}

exec fn cold_unpriced_and_id_isolated() {
    let evidence = cold_bucket(90, 400);
    let rates = Rates::unresolved();
    let result = classify_cold_standard_objects(evidence, rates, 90, 1);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let through_public_api = classify(
        CheckId::S3ColdStandardObjects,
        evidence,
        rates,
        10_000,
        90,
        1,
    );
    let wrong_id = classify(CheckId::S3VersionAccumulation, evidence, rates, 10_000, 90, 1);
    assert(through_public_api == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(wrong_id == Classification::NotEligible);
}

exec fn adverse_then_recovery_is_current() {
    let evidence = cold_bucket(90, 400);
    let unresolved = Rates::unresolved();
    let adverse = BucketEvidence { lookback_coverage_days: Some(30), ..evidence };
    let rejected = classify(CheckId::S3ColdStandardObjects, adverse, unresolved, 10_000, 90, 1);
    assert(rejected == Classification::NotAssessed(NotAssessedReason::MissingSignal));
    let recovery_rates = Rates::unresolved();
    let recovered = classify(
        CheckId::S3ColdStandardObjects,
        evidence,
        recovery_rates,
        10_000,
        90,
        1,
    );
    assert(recovered == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

exec fn missing_and_unresolved_evidence_fail_closed() {
    let evidence = versioned_bucket(20_000, 500);
    let missing_count = BucketEvidence { noncurrent_version_count: None, ..evidence };
    let no_count = classify_version_accumulation(missing_count, Rates::unresolved(), 10_000, 1);
    let no_price = classify_version_accumulation(evidence, Rates::unresolved(), 10_000, 1);
    let no_lookback = BucketEvidence { lookback_coverage_days: None, ..cold_bucket(90, 400) };
    let missing_rates = Rates::unresolved();
    let no_cold_observation = classify_cold_standard_objects(no_lookback, missing_rates, 90, 1);
    assert(no_count == Classification::NotAssessed(NotAssessedReason::MissingSignal));
    assert(no_price == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(no_cold_observation == Classification::NotAssessed(NotAssessedReason::MissingSignal));
}

exec fn unpriced_witness_outputs_are_executed() {
    let version_evidence = versioned_bucket(20_000, 500);
    let rates = Rates::unresolved();
    let version_result = classify_version_accumulation(version_evidence, rates, 10_000, 1);
    assert(version_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let cold_evidence = cold_bucket(90, 400);
    let cold_result = classify_cold_standard_objects(cold_evidence, rates, 90, 1);
    assert(cold_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

exec fn thresholds_and_retention_are_enforced() {
    let rates = Rates::unresolved();
    let exact = classify_version_accumulation(versioned_bucket(10_000, 100), rates, 10_000, 1);
    let below = classify_version_accumulation(versioned_bucket(9_999, 100), rates, 10_000, 1);
    let protected_evidence = BucketEvidence {
        retention_protection: Some(true),
        ..cold_bucket(90, 400)
    };
    let protected = classify_cold_standard_objects(protected_evidence, rates, 90, 1);
    let duplicate_evidence = cold_bucket(90, 400);
    let duplicate_first = classify_cold_standard_objects(duplicate_evidence, rates, 90, 1);
    let duplicate_second = classify_cold_standard_objects(duplicate_evidence, rates, 90, 1);
    assert(exact == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(below == Classification::BelowThreshold { signal: 9_999 });
    assert(protected == Classification::NotAssessed(NotAssessedReason::RetentionProtected));
    assert(duplicate_first == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(duplicate_second == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

exec fn main() {
    deployed_arithmetic_is_unpriced_without_a_resolver();
    public_api_unpriced_outcomes_are_exact();
    versioned_unpriced_and_id_isolated();
    cold_unpriced_and_id_isolated();
    adverse_then_recovery_is_current();
    missing_and_unresolved_evidence_fail_closed();
    unpriced_witness_outputs_are_executed();
    thresholds_and_retention_are_enforced();
}

}
