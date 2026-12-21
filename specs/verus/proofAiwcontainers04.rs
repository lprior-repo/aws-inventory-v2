#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcontainers04.rs"]
mod wcontainers04;

use vstd::prelude::*;
use wcontainers04::*;

verus! {
    pub open spec fn cluster_evidence(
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

    pub open spec fn profile_evidence(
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
    fn witness_cluster_priced() {
        assert(classify(
            CheckId::ExtendedSupportPremium,
            cluster_evidence(Some(45), Some(100), false, 0),
            ContainerPolicy::default_policy(),
            ContainerRates::resolved(2),
        ) == Classification::Priced { monthly_savings: 200 });
    }

    /// Deployed idle Fargate profile: last task 200 days ago (> 30 lookback),
    /// zero running tasks and complete dependent scope => hygiene only, no billing claim.
    fn witness_profile_hygiene_only() {
        assert(classify(
            CheckId::IdleFargateProfile,
            profile_evidence(Some(200), Some(0), true, false, 0),
            ContainerPolicy::default_policy(),
            ContainerRates { extended_support_premium_per_hour: None },
        ) == Classification::HygieneOnly);
    }

    /// Missing extended-support rate makes the billing check NotAssessed;
    /// profile hygiene is independent of any billing rate.
    fn witness_missing_rate_not_assessed() {
        let rates = ContainerRates {
            extended_support_premium_per_hour: None,
        };
        assert(classify(
            CheckId::ExtendedSupportPremium,
            cluster_evidence(Some(45), Some(100), false, 0),
            ContainerPolicy::default_policy(),
            rates,
        ) == Classification::NotAssessed(NotAssessedReason::MissingRate));
    }

    /// Missing quantity observation is NotAssessed, never recast as zero.
    fn witness_missing_quantity_not_assessed() {
        assert(classify(
            CheckId::ExtendedSupportPremium,
            cluster_evidence(Some(45), None, false, 0),
            ContainerPolicy::default_policy(),
            ContainerRates::resolved(2),
        ) == Classification::NotAssessed(NotAssessedReason::MissingQuantity));
    }

    /// Active counterexample: a Fargate profile run through the extended-support
    /// check is NotEligible, so no savings is fabricated for the wrong kind.
    fn witness_wrong_kind_not_eligible() {
        assert(classify(
            CheckId::ExtendedSupportPremium,
            profile_evidence(Some(200), Some(0), true, false, 0),
            ContainerPolicy::default_policy(),
            ContainerRates::resolved(2),
        ) == Classification::NotEligible);
    }

    /// Incomplete dependent-resource discovery suppresses guidance and savings;
    /// a successful complete-scope retry recovers hygiene guidance only.
    fn witness_profile_scope_missing_then_recovered() {
        let missing = profile_evidence(Some(200), Some(0), false, false, 0);
        let recovered = profile_evidence(Some(200), Some(0), true, false, 0);
        let policy = ContainerPolicy::default_policy();
        let rates = ContainerRates { extended_support_premium_per_hour: None };
        assert(classify(CheckId::IdleFargateProfile, missing, policy, rates)
            == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope));
        assert(classify(CheckId::IdleFargateProfile, recovered, policy, rates)
            == Classification::HygieneOnly);
    }

    /// Observed active tasks make the profile ineligible even when the profile
    /// would otherwise satisfy the hygiene signal, regardless of rates.
    fn witness_active_profile_not_eligible() {
        assert(classify(
            CheckId::IdleFargateProfile,
            profile_evidence(Some(200), Some(1), true, false, 0),
            ContainerPolicy::default_policy(),
            ContainerRates { extended_support_premium_per_hour: None },
        ) == Classification::NotEligible);
    }

    /// Rates do not participate in a validated hygiene signal.
    fn witness_profile_hygiene_needs_no_billing_inputs() {
        assert(classify(
            CheckId::IdleFargateProfile,
            profile_evidence(Some(200), Some(0), true, false, 0),
            ContainerPolicy::default_policy(),
            ContainerRates { extended_support_premium_per_hour: None },
        ) == Classification::HygieneOnly);
    }

    /// Boundary exactness on the real executable gate: == flags, one below
    /// does not.
    fn witness_threshold_boundary() {
        assert(threshold_classification(100i128, 100i128) == Classification::Priced { monthly_savings: 100 });
        assert(threshold_classification(99i128, 100i128) == Classification::BelowThreshold { monthly_cost: 99 });
        assert(threshold_classification(101i128, 100i128) == Classification::Priced { monthly_savings: 101 });
    }

    fn witness_low_cost_uses_below_threshold_outcome() {
        assert(classify(
            CheckId::ExtendedSupportPremium,
            cluster_evidence(Some(45), Some(20), false, 0),
            ContainerPolicy::default_policy(),
            ContainerRates::resolved(2),
        ) == Classification::BelowThreshold { monthly_cost: 40 });
    }

    /// Core either-side invariant, proven symbolically through the real
    /// executable gate's contract: a Priced result always has positive
    /// savings >= threshold and equals the cost; a BelowThreshold result
    /// always has cost < threshold or a non-positive cost.
    fn witness_threshold_either_side_symbolic(cost: i128, threshold: i128) {
        let result = threshold_classification(cost, threshold);
        assert(match result {
            Classification::Priced { monthly_savings } =>
                monthly_savings == cost && cost > 0 && cost >= threshold,
            Classification::BelowThreshold { monthly_cost: c } =>
                c == cost && (cost <= 0 || cost < threshold),
            _ => false,
        });
    }

    /// Deletion protection or a positive retention hold blocks the priced path
    /// with CleanupBlocked — guidance suppressed, savings suppressed.
    fn witness_protection_blocks_pricing() {
        assert(classify(
            CheckId::ExtendedSupportPremium,
            cluster_evidence(Some(45), Some(100), true, 0),
            ContainerPolicy::default_policy(),
            ContainerRates::resolved(2),
        ) == Classification::NotAssessed(NotAssessedReason::CleanupBlocked));
        assert(classify(
            CheckId::IdleFargateProfile,
            profile_evidence(Some(200), Some(0), true, false, 7),
            ContainerPolicy::default_policy(),
            ContainerRates::resolved(2),
        ) == Classification::NotAssessed(NotAssessedReason::CleanupBlocked));
    }

    /// A cluster still inside standard support (ended 0 days ago) is
    /// NotEligible — no premium is claimed before it exists.
    fn witness_inside_standard_support_not_eligible() {
        assert(classify(
            CheckId::ExtendedSupportPremium,
            cluster_evidence(Some(0), Some(100), false, 0),
            ContainerPolicy::default_policy(),
            ContainerRates::resolved(2),
        ) == Classification::NotEligible);
    }

    /// Negative support age means standard support has not ended yet; this
    /// lifecycle gate takes precedence over otherwise invalid billing quantity.
    fn witness_future_support_not_eligible_before_quantity_validation() {
        assert(classify(
            CheckId::ExtendedSupportPremium,
            cluster_evidence(Some(-3), Some(-1), false, 0),
            ContainerPolicy::default_policy(),
            ContainerRates::resolved(2),
        ) == Classification::NotEligible);
        assert(classify(
            CheckId::ExtendedSupportPremium,
            cluster_evidence(Some(45), Some(-1), false, 0),
            ContainerPolicy::default_policy(),
            ContainerRates::resolved(2),
        ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    }

    /// A negative threshold never turns a zero or negative cost into a claim.
    fn witness_non_positive_threshold_no_claim() {
        assert(threshold_classification(0i128, -10i128) == Classification::BelowThreshold { monthly_cost: 0 });
        assert(threshold_classification(-5i128, -10i128) == Classification::BelowThreshold { monthly_cost: -5i128 });
    }

    fn main() {}
}
