#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/ws305.rs"]
mod ws305;

use vstd::prelude::*;
use ws305::amount::{
    PricedAmountError, exact_classification, priced_amount_micros_from_classification,
};
use ws305::monthly_usage_numerator;
use ws305::*;

verus! {

fn witness_runtime_fixture_component_prices_reach_current_classification() {
    let transition = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: ObservedGib::Present(100),
        oldest_small_object_age_days: Some(45),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: ObservedGib::Missing,
        days_unused: None, object_billing: ObjectBillingEvidence { minimum_billable_size_bytes: Some(131_072), access_log_coverage: AccessLogCoverage::Complete, small_object_count: Some(1_000), small_object_bytes: Some(1_000 * 32_768), consumer_count: Some(0), reads_90d: Some(0) },
    };
    let transition_outcome = exact_classification(
        CheckId::SmallObjectTransitionOverhead,
        transition,
        995,
    );
    assert(transition_outcome == Classification::Priced { monthly_cents: 995 });
    let transition_amount = priced_amount_micros_from_classification(transition_outcome);
    assert(transition_amount == Ok(Some(9_950_000)));

    let replication = BucketEvidence {
        transition_rule: TransitionRule::NotObserved,
        small_object_gib: ObservedGib::Missing,
        oldest_small_object_age_days: None,
        replication: ReplicationConfig::Configured,
        replication_scope: Some(ReplicationScope::ReplicationOnly),
        cleanup_protected: false,
        retention_active: false,
        destination_gib: ObservedGib::Present(50),
        days_unused: Some(120), object_billing: ObjectBillingEvidence { minimum_billable_size_bytes: Some(131_072), access_log_coverage: AccessLogCoverage::Complete, small_object_count: Some(1_000), small_object_bytes: Some(1_000 * 32_768), consumer_count: Some(0), reads_90d: Some(0) },
    };
    let replication_outcome = exact_classification(
        CheckId::UnusedReplicationDestination,
        replication,
        123,
    );
    assert(replication_outcome == Classification::Priced { monthly_cents: 123 });
    let replication_amount = priced_amount_micros_from_classification(replication_outcome);
    assert(replication_amount == Ok(Some(1_230_000)));
}

fn witness_transition_interval_normalization_matches_monthly_result() {
    let observation_days: i128 = 365;
    let observed_usage_numerator: i128 = 12167;
    let storage_savings_cents: i128 = 5;
    let normalized_numerator = monthly_usage_numerator(observed_usage_numerator);
    let monthly_usage_cents = match normalized_numerator {
        Some(numerator) => numerator / observation_days,
        None => 0,
    };
    assert(normalized_numerator == Some(365010));
    let overflowing_numerator = monthly_usage_numerator(i128::MAX);
    assert(overflowing_numerator == None);
    assert(monthly_usage_cents == 1000);
    let monthly_cents = monthly_usage_cents - storage_savings_cents;
    assert(monthly_cents == 995);

    let evidence = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: ObservedGib::Present(100),
        oldest_small_object_age_days: Some(45),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: ObservedGib::Missing,
        days_unused: None, object_billing: ObjectBillingEvidence { minimum_billable_size_bytes: Some(131_072), access_log_coverage: AccessLogCoverage::Complete, small_object_count: Some(1_000), small_object_bytes: Some(1_000 * 32_768), consumer_count: Some(0), reads_90d: Some(0) },
    };
    let outcome = exact_classification(
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        monthly_cents,
    );
    assert(outcome == Classification::Priced { monthly_cents: 995 });
    let amount = priced_amount_micros_from_classification(outcome);
    assert(amount == Ok(Some(9_950_000)));
}

fn witness_transition_priced() {
    let evidence = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: ObservedGib::Present(100),
        oldest_small_object_age_days: Some(45),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: ObservedGib::Missing,
        days_unused: None, object_billing: ObjectBillingEvidence { minimum_billable_size_bytes: Some(131_072), access_log_coverage: AccessLogCoverage::Complete, small_object_count: Some(1_000), small_object_bytes: Some(1_000 * 32_768), consumer_count: Some(0), reads_90d: Some(0) },
    };
    let outcome = exact_classification(CheckId::SmallObjectTransitionOverhead, evidence, 300);
    assert(outcome == Classification::Priced { monthly_cents: 300 });
    let amount = priced_amount_micros_from_classification(outcome);
    assert(amount == Ok(Some(3_000_000)));
    let guidance = cleanup_guidance(
        Classification::Priced { monthly_cents: 300 },
        CheckId::SmallObjectTransitionOverhead,
    );
    assert(guidance == Some(Remediation::RemoveSmallObjectTransitionRule));
}

fn witness_replication_priced() {
    let evidence = BucketEvidence {
        transition_rule: TransitionRule::NotObserved,
        small_object_gib: ObservedGib::Missing,
        oldest_small_object_age_days: None,
        replication: ReplicationConfig::Configured,
        replication_scope: Some(ReplicationScope::ReplicationOnly),
        cleanup_protected: false,
        retention_active: false,
        destination_gib: ObservedGib::Present(50),
        days_unused: Some(120), object_billing: ObjectBillingEvidence { minimum_billable_size_bytes: Some(131_072), access_log_coverage: AccessLogCoverage::Complete, small_object_count: Some(1_000), small_object_bytes: Some(1_000 * 32_768), consumer_count: Some(0), reads_90d: Some(0) },
    };
    let outcome = exact_classification(CheckId::UnusedReplicationDestination, evidence, 250);
    assert(outcome == Classification::Priced { monthly_cents: 250 });
    let amount = priced_amount_micros_from_classification(outcome);
    assert(amount == Ok(Some(2_500_000)));
    let guidance = cleanup_guidance(
        Classification::Priced { monthly_cents: 250 },
        CheckId::UnusedReplicationDestination,
    );
    assert(guidance == Some(Remediation::RemoveUnusedReplicationDestination));
}

fn witness_zero_quantity_componentized_charge_is_priced() {
    let evidence = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: ObservedGib::Present(0),
        oldest_small_object_age_days: Some(45),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: ObservedGib::Missing,
        days_unused: None, object_billing: ObjectBillingEvidence { minimum_billable_size_bytes: Some(131_072), access_log_coverage: AccessLogCoverage::Complete, small_object_count: Some(1_000), small_object_bytes: Some(1_000 * 32_768), consumer_count: Some(0), reads_90d: Some(0) },
    };
    let outcome = exact_classification(CheckId::SmallObjectTransitionOverhead, evidence, 300);
    assert(outcome == Classification::Priced { monthly_cents: 300 });
    let amount = priced_amount_micros_from_classification(outcome);
    assert(amount == Ok(Some(3_000_000)));
}

fn witness_zero_quantity_inside_lookback_is_unpriced() {
    let evidence = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: ObservedGib::Present(0),
        oldest_small_object_age_days: Some(10),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: ObservedGib::Missing,
        days_unused: None, object_billing: ObjectBillingEvidence { minimum_billable_size_bytes: Some(131_072), access_log_coverage: AccessLogCoverage::Complete, small_object_count: Some(1_000), small_object_bytes: Some(1_000 * 32_768), consumer_count: Some(0), reads_90d: Some(0) },
    };
    let outcome = exact_classification(CheckId::SmallObjectTransitionOverhead, evidence, 300);
    assert(outcome == Classification::BelowThreshold { delta_cents: 0 });
    let amount = priced_amount_micros_from_classification(outcome);
    assert(amount == Ok(None));
}

fn witness_missing_quantity_is_unknown() {
    let evidence = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: ObservedGib::Missing,
        oldest_small_object_age_days: Some(45),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: ObservedGib::Missing,
        days_unused: None, object_billing: ObjectBillingEvidence { minimum_billable_size_bytes: Some(131_072), access_log_coverage: AccessLogCoverage::Complete, small_object_count: Some(1_000), small_object_bytes: Some(1_000 * 32_768), consumer_count: Some(0), reads_90d: Some(0) },
    };
    let outcome = exact_classification(CheckId::SmallObjectTransitionOverhead, evidence, 300);
    assert(outcome == Classification::NotAssessed(NotAssessedReason::MissingSmallObjectGib));
    let amount = priced_amount_micros_from_classification(outcome);
    assert(amount == Ok(None));
    let guidance = cleanup_guidance(
        Classification::NotAssessed(NotAssessedReason::MissingSmallObjectGib),
        CheckId::SmallObjectTransitionOverhead,
    );
    assert(guidance == None);
}

fn witness_wrong_check_is_not_eligible() {
    let evidence = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: ObservedGib::Present(100),
        oldest_small_object_age_days: Some(45),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: ObservedGib::Missing,
        days_unused: None, object_billing: ObjectBillingEvidence { minimum_billable_size_bytes: Some(131_072), access_log_coverage: AccessLogCoverage::Complete, small_object_count: Some(1_000), small_object_bytes: Some(1_000 * 32_768), consumer_count: Some(0), reads_90d: Some(0) },
    };
    let outcome = exact_classification(CheckId::UnusedReplicationDestination, evidence, 250);
    assert(outcome == Classification::NotEligible);
    let amount = priced_amount_micros_from_classification(outcome);
    assert(amount == Ok(None));
}

fn witness_missing_dependency_scope_is_unknown() {
    let evidence = BucketEvidence {
        transition_rule: TransitionRule::NotObserved,
        small_object_gib: ObservedGib::Missing,
        oldest_small_object_age_days: None,
        replication: ReplicationConfig::Configured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: ObservedGib::Present(50),
        days_unused: Some(120), object_billing: ObjectBillingEvidence { minimum_billable_size_bytes: Some(131_072), access_log_coverage: AccessLogCoverage::Complete, small_object_count: Some(1_000), small_object_bytes: Some(1_000 * 32_768), consumer_count: Some(0), reads_90d: Some(0) },
    };
    let outcome = exact_classification(CheckId::UnusedReplicationDestination, evidence, 250);
    assert(outcome == Classification::NotAssessed(NotAssessedReason::MissingReplicationScope));
    let amount = priced_amount_micros_from_classification(outcome);
    assert(amount == Ok(None));
}

fn witness_protected_or_retained_has_no_remediation() {
    let mut evidence = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: ObservedGib::Present(100),
        oldest_small_object_age_days: Some(45),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: true,
        retention_active: false,
        destination_gib: ObservedGib::Missing,
        days_unused: None, object_billing: ObjectBillingEvidence { minimum_billable_size_bytes: Some(131_072), access_log_coverage: AccessLogCoverage::Complete, small_object_count: Some(1_000), small_object_bytes: Some(1_000 * 32_768), consumer_count: Some(0), reads_90d: Some(0) },
    };
    let rates = RateTable {
        transition_overhead_per_gib_month: Some(3),
        destination_per_gib_month: None,
    };
    let protected = classify(CheckId::SmallObjectTransitionOverhead, evidence, rates);
    assert(protected == Classification::NotEligible);
    let protected_guidance = cleanup_guidance(protected, CheckId::SmallObjectTransitionOverhead);
    assert(protected_guidance == None);
    evidence.cleanup_protected = false;
    evidence.retention_active = true;
    let retained = classify(CheckId::SmallObjectTransitionOverhead, evidence, rates);
    assert(retained == Classification::NotEligible);
    let retained_guidance = cleanup_guidance(retained, CheckId::SmallObjectTransitionOverhead);
    assert(retained_guidance == None);
}

fn witness_threshold_either_side() {
    let at = threshold_classification(100i128, 100i128);
    assert(at == Classification::Priced { monthly_cents: 100 });
    let below = threshold_classification(99i128, 100i128);
    assert(below == Classification::BelowThreshold { delta_cents: 99 });
    let above = threshold_classification(101i128, 100i128);
    assert(above == Classification::Priced { monthly_cents: 101 });
    assert(forall|amount: i128, threshold: i128| either_side(amount, threshold));
}

exec fn witness_production_component_arithmetic() {
    let protected = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: ObservedGib::Present(4),
        oldest_small_object_age_days: Some(30),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: ObservedGib::Missing,
        days_unused: None, object_billing: ObjectBillingEvidence { minimum_billable_size_bytes: Some(131_072), access_log_coverage: AccessLogCoverage::Complete, small_object_count: Some(1_000), small_object_bytes: Some(1_000 * 32_768), consumer_count: Some(0), reads_90d: Some(0) },
    };
    let protected_result = transition_overhead_cents(protected, 25);
    assert(protected_result == Ok(100));
    let transition = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: ObservedGib::Present(4),
        oldest_small_object_age_days: Some(30),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: ObservedGib::Missing,
        days_unused: None, object_billing: ObjectBillingEvidence { minimum_billable_size_bytes: Some(131_072), access_log_coverage: AccessLogCoverage::Complete, small_object_count: Some(1_000), small_object_bytes: Some(1_000 * 32_768), consumer_count: Some(0), reads_90d: Some(0) },
    };
    let transition_charge_result = transition_overhead_cents(transition, 25);
    assert(transition_charge_result == Ok(100));

    let replication = BucketEvidence {
        transition_rule: TransitionRule::NotObserved,
        small_object_gib: ObservedGib::Missing,
        oldest_small_object_age_days: None,
        replication: ReplicationConfig::Configured,
        replication_scope: Some(ReplicationScope::ReplicationOnly),
        cleanup_protected: false,
        retention_active: false,
        destination_gib: ObservedGib::Present(4),
        days_unused: Some(120), object_billing: ObjectBillingEvidence { minimum_billable_size_bytes: Some(131_072), access_log_coverage: AccessLogCoverage::Complete, small_object_count: Some(1_000), small_object_bytes: Some(1_000 * 32_768), consumer_count: Some(0), reads_90d: Some(0) },
    };
    let replication_charge_result = destination_waste_cents(replication, 25);
    assert(replication_charge_result == Ok(100));

    let mut missing_transition = transition;
    missing_transition.small_object_gib = ObservedGib::Missing;
    let missing_transition_charge_result = transition_overhead_cents(missing_transition, 25);
    assert(missing_transition_charge_result == Err(NotAssessedReason::MissingSmallObjectGib));

    let mut overflowing_replication = replication;
    overflowing_replication.destination_gib = ObservedGib::Present(i128::MAX);
    let overflowing_replication_charge_result = destination_waste_cents(overflowing_replication, 2);
    assert(overflowing_replication_charge_result == Err(NotAssessedReason::ArithmeticOverflow));
}

fn witness_invalid_priced_amount_is_rejected() {
    let outcome = Classification::Priced { monthly_cents: i128::MAX };
    let amount = priced_amount_micros_from_classification(outcome);
    assert(amount == Err(PricedAmountError::InvalidPricedAmount));
}

fn witness_lookback_has_no_savings() {
    let evidence = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: ObservedGib::Present(100),
        oldest_small_object_age_days: Some(10),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: ObservedGib::Missing,
        days_unused: None, object_billing: ObjectBillingEvidence { minimum_billable_size_bytes: Some(131_072), access_log_coverage: AccessLogCoverage::Complete, small_object_count: Some(1_000), small_object_bytes: Some(1_000 * 32_768), consumer_count: Some(0), reads_90d: Some(0) },
    };
    let outcome = exact_classification(CheckId::SmallObjectTransitionOverhead, evidence, 300);
    assert(outcome == Classification::BelowThreshold { delta_cents: 0 });
    let amount = priced_amount_micros_from_classification(outcome);
    assert(amount == Ok(None));
}

fn main() {
    witness_runtime_fixture_component_prices_reach_current_classification();
    witness_transition_interval_normalization_matches_monthly_result();
    witness_transition_priced();
    witness_replication_priced();
    witness_zero_quantity_componentized_charge_is_priced();
    witness_zero_quantity_inside_lookback_is_unpriced();
    witness_missing_quantity_is_unknown();
    witness_wrong_check_is_not_eligible();
    witness_missing_dependency_scope_is_unknown();
    witness_protected_or_retained_has_no_remediation();
    witness_threshold_either_side();
    witness_production_component_arithmetic();
    witness_invalid_priced_amount_is_rejected();
    witness_lookback_has_no_savings();
}

}
