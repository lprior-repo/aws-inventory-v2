#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcontainers04.rs"]
mod wcontainers04;

use vstd::prelude::*;
use wcontainers04::*;

verus! {

exec fn cluster_evidence(
    ended_days_ago: Option<i128>,
    hours: Option<i128>,
    protected: bool,
    retention: i128,
) -> ContainerEvidence {
    ContainerEvidence {
        resource_kind: ResourceKind::EksCluster,
        account_id: *b"123456789012",
        subject_id: 1,
        standard_support_ended_days_ago: ended_days_ago,
        extended_support_hours: hours,
        last_task_days_ago: None,
        running_tasks: None,
        dependency_scope_complete: true,
        deletion_protected: protected,
        retention_days: retention,
    }
}

exec fn profile_evidence(
    last_task_days_ago: Option<i128>,
    running_tasks: Option<i128>,
    dependency_scope_complete: bool,
    protected: bool,
    retention: i128,
) -> ContainerEvidence {
    ContainerEvidence {
        resource_kind: ResourceKind::FargateProfile,
        account_id: *b"123456789012",
        subject_id: 2,
        standard_support_ended_days_ago: None,
        extended_support_hours: None,
        last_task_days_ago,
        running_tasks,
        dependency_scope_complete,
        deletion_protected: protected,
        retention_days: retention,
    }
}

/// Deployed cluster example: 45 days past standard support, 100 proven hours
/// at a resolved premium of 2 per hour => cost 200 >= 100 threshold =>
/// Priced(200), the extended-support ID only.
exec fn witness_cluster_priced() {
    let result = classify(
        CheckId::ExtendedSupportPremium,
        cluster_evidence(Some(45), Some(100), false, 0),
        ContainerPolicy::default_policy(),
        ContainerRates::resolved(2),
    );
    assert(result == Classification::Priced { monthly_savings: 200 });
}

/// Deployed idle Fargate profile: last task 200 days ago (> 30 lookback),
/// zero running tasks and complete dependent scope => hygiene only, no billing claim.
exec fn witness_profile_hygiene_only() {
    let result = classify(
        CheckId::IdleFargateProfile,
        profile_evidence(Some(200), Some(0), true, false, 0),
        ContainerPolicy::default_policy(),
        ContainerRates { extended_support_premium_per_hour: None },
    );
    assert(result == Classification::HygieneOnly);
}

/// Missing extended-support rate makes the billing check NotAssessed;
/// profile hygiene is independent of any billing rate.
exec fn witness_missing_rate_not_assessed() {
    let rates = ContainerRates { extended_support_premium_per_hour: None };
    let result = classify(
        CheckId::ExtendedSupportPremium,
        cluster_evidence(Some(45), Some(100), false, 0),
        ContainerPolicy::default_policy(),
        rates,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

/// Missing quantity observation is NotAssessed, never recast as zero.
exec fn witness_missing_quantity_not_assessed() {
    let result = classify(
        CheckId::ExtendedSupportPremium,
        cluster_evidence(Some(45), None, false, 0),
        ContainerPolicy::default_policy(),
        ContainerRates::resolved(2),
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingQuantity));
}

/// Active counterexample: a Fargate profile run through the extended-support
/// check is NotEligible, so no savings is fabricated for the wrong kind.
exec fn witness_wrong_kind_not_eligible() {
    let result = classify(
        CheckId::ExtendedSupportPremium,
        profile_evidence(Some(200), Some(0), true, false, 0),
        ContainerPolicy::default_policy(),
        ContainerRates::resolved(2),
    );
    assert(result == Classification::NotEligible);
}

/// Incomplete dependent-resource discovery suppresses guidance and savings;
/// a successful complete-scope retry recovers hygiene guidance only.
exec fn witness_profile_scope_missing_then_recovered() {
    let missing = profile_evidence(Some(200), Some(0), false, false, 0);
    let recovered = profile_evidence(Some(200), Some(0), true, false, 0);
    let policy = ContainerPolicy::default_policy();
    let rates = ContainerRates { extended_support_premium_per_hour: None };
    let missing_result = classify(CheckId::IdleFargateProfile, missing, policy, rates);
    let recovered_result = classify(CheckId::IdleFargateProfile, recovered, policy, rates);
    assert(missing_result == Classification::NotAssessed(
        NotAssessedReason::MissingDependencyScope,
    ));
    assert(recovered_result == Classification::HygieneOnly);
}

/// Observed active tasks make the profile ineligible even when the profile
/// would otherwise satisfy the hygiene signal, regardless of rates.
exec fn witness_active_profile_not_eligible() {
    let result = classify(
        CheckId::IdleFargateProfile,
        profile_evidence(Some(200), Some(1), true, false, 0),
        ContainerPolicy::default_policy(),
        ContainerRates { extended_support_premium_per_hour: None },
    );
    assert(result == Classification::NotEligible);
}

/// Rates do not participate in a validated hygiene signal.
exec fn witness_profile_hygiene_needs_no_billing_inputs() {
    let result = classify(
        CheckId::IdleFargateProfile,
        profile_evidence(Some(200), Some(0), true, false, 0),
        ContainerPolicy::default_policy(),
        ContainerRates { extended_support_premium_per_hour: None },
    );
    assert(result == Classification::HygieneOnly);
}

/// Boundary exactness on the real executable gate: == flags, one below
/// does not.
exec fn witness_threshold_boundary() {
    let at_threshold = threshold_classification(100i128, 100i128);
    let below_threshold = threshold_classification(99i128, 100i128);
    let above_threshold = threshold_classification(101i128, 100i128);
    assert(at_threshold == Classification::Priced { monthly_savings: 100 });
    assert(below_threshold == Classification::BelowThreshold { monthly_cost: 99 });
    assert(above_threshold == Classification::Priced { monthly_savings: 101 });
}

exec fn witness_low_cost_uses_below_threshold_outcome() {
    let result = classify(
        CheckId::ExtendedSupportPremium,
        cluster_evidence(Some(45), Some(20), false, 0),
        ContainerPolicy::default_policy(),
        ContainerRates::resolved(2),
    );
    assert(result == Classification::BelowThreshold { monthly_cost: 40 });
}

/// Core either-side invariant, proven symbolically through the real
/// executable gate's contract: a Priced result always has positive
/// savings >= threshold and equals the cost; a BelowThreshold result
/// always has cost < threshold or a non-positive cost.
exec fn witness_threshold_either_side_symbolic(cost: i128, threshold: i128) {
    let result = threshold_classification(cost, threshold);
    assert(match result {
        Classification::Priced { monthly_savings } => monthly_savings == cost && cost > 0 && cost
            >= threshold,
        Classification::BelowThreshold { monthly_cost: c } => c == cost && (cost <= 0 || cost
            < threshold),
        _ => false,
    });
}

/// Deletion protection or a positive retention hold blocks the priced path
/// with CleanupBlocked — guidance suppressed, savings suppressed.
exec fn witness_protection_blocks_pricing() {
    let cluster = classify(
        CheckId::ExtendedSupportPremium,
        cluster_evidence(Some(45), Some(100), true, 0),
        ContainerPolicy::default_policy(),
        ContainerRates::resolved(2),
    );
    let profile = classify(
        CheckId::IdleFargateProfile,
        profile_evidence(Some(200), Some(0), true, false, 7),
        ContainerPolicy::default_policy(),
        ContainerRates::resolved(2),
    );
    assert(cluster == Classification::NotAssessed(NotAssessedReason::CleanupBlocked));
    assert(profile == Classification::NotAssessed(NotAssessedReason::CleanupBlocked));
}

/// A cluster still inside standard support (ended 0 days ago) is
/// NotEligible — no premium is claimed before it exists.
exec fn witness_inside_standard_support_not_eligible() {
    let result = classify(
        CheckId::ExtendedSupportPremium,
        cluster_evidence(Some(0), Some(100), false, 0),
        ContainerPolicy::default_policy(),
        ContainerRates::resolved(2),
    );
    assert(result == Classification::NotEligible);
}

/// Negative support age means standard support has not ended yet; this
/// lifecycle gate takes precedence over otherwise invalid billing quantity.
exec fn witness_future_support_not_eligible_before_quantity_validation() {
    let result = classify(
        CheckId::ExtendedSupportPremium,
        cluster_evidence(Some(-3i128), Some(-1i128), false, 0),
        ContainerPolicy::default_policy(),
        ContainerRates::resolved(2),
    );
    assert(result == Classification::NotEligible);
    let expired_with_invalid_quantity = classify(
        CheckId::ExtendedSupportPremium,
        cluster_evidence(Some(45), Some(-1i128), false, 0),
        ContainerPolicy::default_policy(),
        ContainerRates::resolved(2),
    );
    assert(expired_with_invalid_quantity == Classification::NotAssessed(
        NotAssessedReason::InvalidQuantity,
    ));
}

/// A negative threshold never turns a zero or negative cost into a claim.
exec fn witness_non_positive_threshold_no_claim() {
    let result = threshold_classification(0i128, -10i128);
    assert(result == Classification::BelowThreshold { monthly_cost: 0 });
    let negative_cost = threshold_classification(-5i128, -10i128);
    assert(negative_cost == Classification::BelowThreshold { monthly_cost: -5i128 });
}

exec fn main() {
}

} // verus!
