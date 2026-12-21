#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/ws305.rs"]
mod ws305;

use vstd::prelude::*;
use ws305::amount::{
    exact_classification, priced_amount_micros_from_classification, PricedAmountError,
};
use ws305::monthly_usage_numerator;
use ws305::*;

verus! {

fn witness_runtime_fixture_component_prices_reach_current_classification() {
    let transition = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: Some(100),
        oldest_small_object_age_days: Some(45),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: None,
        days_unused: None,
    };
    let transition_outcome = exact_classification(
        CheckId::SmallObjectTransitionOverhead,
        transition,
        995,
    );
    assert(transition_outcome == Classification::Priced { monthly_cents: 995 });
    assert(priced_amount_micros_from_classification(transition_outcome) == Ok(Some(9_950_000)));

    let replication = BucketEvidence {
        transition_rule: TransitionRule::NotObserved,
        small_object_gib: None,
        oldest_small_object_age_days: None,
        replication: ReplicationConfig::Configured,
        replication_scope: Some(ReplicationScope::ReplicationOnly),
        cleanup_protected: false,
        retention_active: false,
        destination_gib: Some(50),
        days_unused: Some(60),
    };
    let replication_outcome = exact_classification(
        CheckId::UnusedReplicationDestination,
        replication,
        123,
    );
    assert(replication_outcome == Classification::Priced { monthly_cents: 123 });
    assert(priced_amount_micros_from_classification(replication_outcome) == Ok(Some(1_230_000)));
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
    assert(monthly_usage_numerator(i128::MAX) == None);
    assert(monthly_usage_cents == 1000);
    let monthly_cents = monthly_usage_cents - storage_savings_cents;
    assert(monthly_cents == 995);

    let evidence = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: Some(100),
        oldest_small_object_age_days: Some(45),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: None,
        days_unused: None,
    };
    let outcome = exact_classification(
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        monthly_cents,
    );
    assert(outcome == Classification::Priced { monthly_cents: 995 });
    assert(priced_amount_micros_from_classification(outcome) == Ok(Some(9_950_000)));
}

fn witness_transition_priced() {
    let evidence = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: Some(100),
        oldest_small_object_age_days: Some(45),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: None,
        days_unused: None,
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
        small_object_gib: None,
        oldest_small_object_age_days: None,
        replication: ReplicationConfig::Configured,
        replication_scope: Some(ReplicationScope::ReplicationOnly),
        cleanup_protected: false,
        retention_active: false,
        destination_gib: Some(50),
        days_unused: Some(60),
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
        small_object_gib: Some(0),
        oldest_small_object_age_days: Some(45),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: None,
        days_unused: None,
    };
    let outcome = exact_classification(CheckId::SmallObjectTransitionOverhead, evidence, 300);
    assert(outcome == Classification::Priced { monthly_cents: 300 });
    assert(priced_amount_micros_from_classification(outcome) == Ok(Some(3_000_000)));
}

fn witness_zero_quantity_inside_lookback_is_unpriced() {
    let evidence = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: Some(0),
        oldest_small_object_age_days: Some(10),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: None,
        days_unused: None,
    };
    let outcome = exact_classification(CheckId::SmallObjectTransitionOverhead, evidence, 300);
    assert(outcome == Classification::BelowThreshold { delta_cents: 0 });
    assert(priced_amount_micros_from_classification(outcome) == Ok(None));
}

fn witness_missing_quantity_is_unknown() {
    let evidence = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: None,
        oldest_small_object_age_days: Some(45),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: None,
        days_unused: None,
    };
    let outcome = exact_classification(CheckId::SmallObjectTransitionOverhead, evidence, 300);
    assert(outcome == Classification::NotAssessed(NotAssessedReason::MissingSmallObjectGib));
    assert(priced_amount_micros_from_classification(outcome) == Ok(None));
    let guidance = cleanup_guidance(
        Classification::NotAssessed(NotAssessedReason::MissingSmallObjectGib),
        CheckId::SmallObjectTransitionOverhead,
    );
    assert(guidance == None);
}

fn witness_wrong_check_is_not_eligible() {
    let evidence = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: Some(100),
        oldest_small_object_age_days: Some(45),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: None,
        days_unused: None,
    };
    let outcome = exact_classification(CheckId::UnusedReplicationDestination, evidence, 250);
    assert(outcome == Classification::NotEligible);
    assert(priced_amount_micros_from_classification(outcome) == Ok(None));
}

fn witness_missing_dependency_scope_is_unknown() {
    let evidence = BucketEvidence {
        transition_rule: TransitionRule::NotObserved,
        small_object_gib: None,
        oldest_small_object_age_days: None,
        replication: ReplicationConfig::Configured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: Some(50),
        days_unused: Some(60),
    };
    let outcome = exact_classification(CheckId::UnusedReplicationDestination, evidence, 250);
    assert(outcome == Classification::NotAssessed(NotAssessedReason::MissingReplicationScope));
    assert(priced_amount_micros_from_classification(outcome) == Ok(None));
}

fn witness_protected_or_retained_has_no_remediation() {
    let mut evidence = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: Some(100),
        oldest_small_object_age_days: Some(45),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: true,
        retention_active: false,
        destination_gib: None,
        days_unused: None,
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

fn witness_invalid_priced_amount_is_rejected() {
    let outcome = Classification::Priced { monthly_cents: i128::MAX };
    assert(priced_amount_micros_from_classification(outcome) == Err(
        PricedAmountError::InvalidPricedAmount,
    ));
}

fn witness_lookback_has_no_savings() {
    let evidence = BucketEvidence {
        transition_rule: TransitionRule::Observed,
        small_object_gib: Some(100),
        oldest_small_object_age_days: Some(10),
        replication: ReplicationConfig::NotConfigured,
        replication_scope: None,
        cleanup_protected: false,
        retention_active: false,
        destination_gib: None,
        days_unused: None,
    };
    let outcome = exact_classification(CheckId::SmallObjectTransitionOverhead, evidence, 300);
    assert(outcome == Classification::BelowThreshold { delta_cents: 0 });
    assert(priced_amount_micros_from_classification(outcome) == Ok(None));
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
    witness_invalid_priced_amount_is_rejected();
    witness_lookback_has_no_savings();
}

} // verus!
