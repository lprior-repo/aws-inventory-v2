#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wrds05/consumer/binding.rs"]
mod binding;
#[path = "../../crates/assessment/src/waste/wrds05.rs"]
mod wrds05;

use vstd::prelude::*;
use wrds05::*;

verus! {

exec fn throughput_db(
    provisioned: Option<i128>,
    observed: Option<i128>,
    hours: Option<i128>,
    scope: bool,
) -> (db: DbEvidence)
    ensures
        db.db_kind == DbKind::ProvisionedThroughput,
        db.allocated_gib == 1000,
        db.provisioned_throughput_mbps == provisioned,
        db.observed_peak_throughput_mbps == observed,
        db.observed_max_used_gib.is_none(),
        db.lookback_hours == hours,
        db.dependency_scope_proven == scope,
{
    DbEvidence {
        db_kind: DbKind::ProvisionedThroughput,
        allocated_gib: 1000,
        provisioned_throughput_mbps: provisioned,
        observed_peak_throughput_mbps: observed,
        observed_max_used_gib: None,
        dependency_scope_proven: scope,
        lookback_hours: hours,
    }
}

exec fn storage_db(allocated: i128, max_used: Option<i128>, hours: Option<i128>, scope: bool) -> (db:
    DbEvidence)
    ensures
        db.db_kind == DbKind::GeneralPurpose,
        db.allocated_gib == allocated,
        db.observed_max_used_gib == max_used,
        db.provisioned_throughput_mbps.is_none(),
        db.observed_peak_throughput_mbps.is_none(),
        db.lookback_hours == hours,
        db.dependency_scope_proven == scope,
{
    DbEvidence {
        db_kind: DbKind::GeneralPurpose,
        allocated_gib: allocated,
        provisioned_throughput_mbps: None,
        observed_peak_throughput_mbps: None,
        observed_max_used_gib: max_used,
        dependency_scope_proven: scope,
        lookback_hours: hours,
    }
}

exec fn resource_digest() -> (digest: [u8; 32])
    ensures
        digest[0] == 1,
{
    [
        1u8,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
        1,
    ]
}

exec fn foreign_resource_digest() -> (digest: [u8; 32])
    ensures
        digest[0] == 3,
{
    [
        3u8,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
        3,
    ]
}

exec fn evidence_reference() -> (digest: [u8; 32])
    ensures
        digest[0] == 2,
{
    [
        2u8,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
        2,
    ]
}

exec fn foreign_evidence_reference() -> (digest: [u8; 32])
    ensures
        digest[0] == 4,
{
    [
        4u8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
    ]
}

exec fn witness_consumer_rejects_foreign_resource_or_observation() {
    let expected_resource = resource_digest();
    let expected_reference = evidence_reference();
    let accepted = binding::evidence_binding_matches(
        &expected_resource,
        &expected_resource,
        &expected_reference,
        &expected_reference,
    );
    let foreign_resource_value = foreign_resource_digest();
    let foreign_reference_value = foreign_evidence_reference();
    let foreign_resource = binding::evidence_binding_matches(
        &expected_resource,
        &foreign_resource_value,
        &expected_reference,
        &expected_reference,
    );
    let foreign_observation = binding::evidence_binding_matches(
        &expected_resource,
        &expected_resource,
        &expected_reference,
        &foreign_reference_value,
    );
    proof {
        assert(accepted);
        assert(expected_resource[0] == 1);
        assert(foreign_resource_value[0] == 3);
        assert(expected_reference[0] == 2);
        assert(foreign_reference_value[0] == 4);
        assert(!foreign_resource);
        assert(!foreign_observation);
    }
}

exec fn rates_all_exec() -> (rates: Rates)
    ensures
        rates.storage_per_gib_month == Some(1_000_000),
        rates.throughput_per_mbps_month == Some(2_000_000),
{
    Rates { storage_per_gib_month: Some(1_000_000), throughput_per_mbps_month: Some(2_000_000) }
}

exec fn witness_storage_rate_precedes_overflow() {
    let storage_observation = storage_db(1000, Some(200), Some(720), true);
    let no_rates = Rates { storage_per_gib_month: None, throughput_per_mbps_month: None };
    let result = classify(CheckId::UnderusedStorage, storage_observation, no_rates, 100);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingStorageRate));
}

exec fn witness_classifier_reports_missing_rates() {
    let throughput_observation = throughput_db(Some(1000), Some(250), Some(720), true);
    let storage_observation = storage_db(1000, Some(200), Some(720), true);
    let no_rates = Rates { storage_per_gib_month: None, throughput_per_mbps_month: None };
    let throughput_result = classify(
        CheckId::ExcessThroughput,
        throughput_observation,
        no_rates,
        100,
    );
    let storage_result = classify(CheckId::UnderusedStorage, storage_observation, no_rates, 100);
    assert(throughput_result == Classification::NotAssessed(
        NotAssessedReason::MissingThroughputRate,
    ));
    assert(storage_result == Classification::NotAssessed(NotAssessedReason::MissingStorageRate));
}

exec fn witness_classifier_excess_throughput_only() {
    let db = throughput_db(Some(1000), Some(250), Some(720), true);
    let rates = rates_all_exec();
    let throughput_result = classify(CheckId::ExcessThroughput, db, rates, 100);
    let storage_result = classify(CheckId::UnderusedStorage, db, rates, 100);
    assert(throughput_result == Classification::Priced { monthly_savings: 1_500_000_000 });
    assert(storage_result == Classification::NotEligible);
}

exec fn witness_classifier_underused_storage_only() {
    let db = storage_db(1000, Some(200), Some(720), true);
    let rates = rates_all_exec();
    let storage_result = classify(CheckId::UnderusedStorage, db, rates, 100);
    let throughput_result = classify(CheckId::ExcessThroughput, db, rates, 100);
    assert(storage_result == Classification::Priced { monthly_savings: 780_000_000 });
    assert(throughput_result == Classification::NotEligible);
}

exec fn witness_classifier_storage_above_max_used_not_eligible() {
    let result = classify(
        CheckId::UnderusedStorage,
        storage_db(1000, Some(201), Some(720), true),
        rates_all_exec(),
        0,
    );
    assert(result == Classification::NotEligible);
}

exec fn witness_missing_throughput_observation_is_unknown() {
    let result = classify(
        CheckId::ExcessThroughput,
        throughput_db(Some(1000), None, Some(720), true),
        rates_all_exec(),
        1,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingThroughputObservation));
}

exec fn witness_missing_scope_and_short_interval_are_unknown() {
    let missing_scope = classify(
        CheckId::UnderusedStorage,
        storage_db(1000, Some(200), Some(720), false),
        rates_all_exec(),
        1,
    );
    let short_interval = classify(
        CheckId::ExcessThroughput,
        throughput_db(Some(1000), Some(250), Some(719), true),
        rates_all_exec(),
        1,
    );
    assert(missing_scope == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope));
    assert(short_interval == Classification::NotAssessed(NotAssessedReason::InsufficientLookback));
}

exec fn witness_other_provisioned_sizes_are_priced() {
    proof {
        reveal(threshold_classification);
        reveal(excess_throughput_delta);
        reveal(quantities_valid);
        reveal(opt_nonneg);
    }
    let result = classify(
        CheckId::ExcessThroughput,
        throughput_db(Some(4000), Some(1000), Some(720), true),
        rates_all_exec(),
        0,
    );
    assert(result == Classification::Priced { monthly_savings: 6_000_000_000 });
}

exec fn witness_other_allocated_sizes_are_priced() {
    proof {
        reveal(threshold_classification);
        reveal(underused_storage_delta);
        reveal(underused_target_gib);
        reveal(quantities_valid);
        reveal(opt_nonneg);
    }
    let db = storage_db(400, Some(80), Some(720), true);
    assert(underused_target_gib(db) == 100);
    assert(db.allocated_gib - underused_target_gib(db) == 300);
    assert((i128::MAX as int) / 300 >= 1_000_000);
    assert(underused_storage_delta(db, 1_000_000) == 300_000_000);
    let result = classify(CheckId::UnderusedStorage, db, rates_all_exec(), 0);
    assert(result == Classification::Priced { monthly_savings: 300_000_000 });
}

exec fn witness_observed_use_counterexample_is_ineligible() {
    let result = classify(
        CheckId::ExcessThroughput,
        throughput_db(Some(1000), Some(251), Some(720), true),
        rates_all_exec(),
        0,
    );
    assert(result == Classification::NotEligible);
}

exec fn witness_use_at_or_above_provisioned_is_not_eligible() {
    let at_ceiling = classify(
        CheckId::ExcessThroughput,
        throughput_db(Some(8), Some(8), Some(720), true),
        rates_all_exec(),
        0,
    );
    let above_observed = classify(
        CheckId::ExcessThroughput,
        throughput_db(Some(5), Some(6), Some(720), true),
        rates_all_exec(),
        0,
    );
    assert(at_ceiling == Classification::NotEligible);
    assert(above_observed == Classification::NotEligible);
}

exec fn witness_active_counterexample_and_threshold_boundary() {
    proof {
        reveal(threshold_classification);
        reveal(excess_throughput_delta);
        reveal(quantities_valid);
        reveal(opt_nonneg);
    }
    let rates = rates_all_exec();
    let active = classify(
        CheckId::ExcessThroughput,
        throughput_db(Some(1000), Some(251), Some(720), true),
        rates,
        0,
    );
    let just_above_ratio = classify(
        CheckId::ExcessThroughput,
        throughput_db(Some(999), Some(250), Some(720), true),
        rates,
        0,
    );
    let storage_floor = classify(
        CheckId::UnderusedStorage,
        storage_db(1000, Some(201), Some(720), true),
        rates,
        0,
    );
    let exact_threshold = classify(
        CheckId::ExcessThroughput,
        throughput_db(Some(1000), Some(250), Some(720), true),
        rates,
        1_500_000_000,
    );
    let over_threshold = classify(
        CheckId::ExcessThroughput,
        throughput_db(Some(1000), Some(250), Some(720), true),
        rates,
        1_500_000_001,
    );
    assert(active == Classification::NotEligible);
    assert(just_above_ratio == Classification::NotEligible);
    assert(storage_floor == Classification::NotEligible);
    assert(exact_threshold == Classification::Priced { monthly_savings: 1_500_000_000 });
    assert(over_threshold == Classification::BelowThreshold { delta: 1_500_000_000 });
}

fn main() {
}

}
