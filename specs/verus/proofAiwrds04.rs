#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wrds04/decision.rs"]
mod decision;

use decision::{
    CheckId, Classification, NotAssessedReason, PolicySlot, SavingsRate, WorkloadEvidence,
    WorkloadKind,
};
use vstd::prelude::*;

verus! {

pub open spec fn some_units(units: i128) -> Option<i128> {
    Some(units)
}

/// Positive configured-capacity headroom is priced; equality or excess use
/// cannot be projected as savings.
proof fn threshold_boundary_exact(observed: i128, configured: i128, threshold: i128)
    requires
        configured > 0,
        threshold > 0,
        observed * threshold <= i128::MAX,
    ensures
        match decision::threshold_split_spec(observed, configured, threshold).1 {
            Classification::Priced { excess_units, .. } => {
                excess_units > 0 && configured > observed * threshold
            },
            Classification::BelowThreshold { headroom_units } => {
                headroom_units <= 0 && configured <= observed * threshold
            },
            _ => false,
        },
{
    assert(decision::either_side_spec(observed, configured, threshold));
}

/// A priced serverless-minimum classification uses exactly configured capacity
/// headroom beyond threshold-adjusted utilization, times the resolved rate.
proof fn priced_serverless_implies_proven_excess(
    e: WorkloadEvidence,
    rate: SavingsRate,
    threshold: i128,
)
    requires
        e.workload_kind == WorkloadKind::ServerlessCluster,
        rate.usd_micros_per_unit == Some(1_000i128),
        threshold == decision::SERVERLESS_POLICY_RULE.threshold,
        e.observed_utilization == some_units(4),
        e.lookback_hours == some_units(744),
        e.configured_capacity == some_units(64),
        e.deployed_resource_digest.is_some(),
    ensures
        match decision::classify_spec(CheckId::OversizedServerlessMinimum, e, rate, threshold) {
            Classification::Priced { excess_units, monthly_savings } => {
                excess_units == 56 && monthly_savings == 56_000
            },
            _ => false,
        },
{
    reveal(decision::checked_excess_spec);
    reveal(decision::checked_savings_spec);
    assert(decision::quantities_valid_spec(e));
    assert(decision::utilization_within_interval_spec(2, 744));
    assert(decision::classify_spec(CheckId::OversizedServerlessMinimum, e, rate, threshold) == (
    Classification::Priced { excess_units: 56, monthly_savings: 56_000 }));
}

/// A priced IOPS-headroom classification uses exactly configured capacity
/// headroom beyond threshold-adjusted utilization, times the resolved rate.
proof fn priced_iops_implies_proven_excess(e: WorkloadEvidence, rate: SavingsRate, threshold: i128)
    requires
        e.workload_kind == WorkloadKind::ProvisionedInstance,
        rate.usd_micros_per_unit == Some(1_000i128),
        threshold == decision::PROVISIONED_IOPS_POLICY_RULE.threshold,
        e.observed_utilization == some_units(4),
        e.lookback_hours == some_units(744),
        e.configured_capacity == some_units(64),
        e.deployed_resource_digest.is_some(),
    ensures
        match decision::classify_spec(CheckId::ProvisionedIopsHeadroom, e, rate, threshold) {
            Classification::Priced { excess_units, monthly_savings } => {
                excess_units == 56 && monthly_savings == 56_000
            },
            _ => false,
        },
{
    reveal(decision::checked_excess_spec);
    reveal(decision::checked_savings_spec);
    assert(decision::quantities_valid_spec(e));
    assert(decision::utilization_within_interval_spec(0, 744));
    assert(decision::classify_spec(CheckId::ProvisionedIopsHeadroom, e, rate, threshold) == (
    Classification::Priced { excess_units: 56, monthly_savings: 56_000 }));
}

pub open spec fn witness_serverless_evidence(
    deployed_resource_digest: [u8; 32],
) -> WorkloadEvidence {
    WorkloadEvidence {
        workload_kind: WorkloadKind::ServerlessCluster,
        observed_utilization: some_units(4),
        lookback_hours: some_units(744),
        configured_capacity: some_units(64),
        protected_duty: false,
        deployed_resource_digest: Some(deployed_resource_digest),
    }
}

pub open spec fn witness_iops_evidence(deployed_resource_digest: [u8; 32]) -> WorkloadEvidence {
    WorkloadEvidence {
        workload_kind: WorkloadKind::ProvisionedInstance,
        observed_utilization: some_units(4),
        lookback_hours: some_units(744),
        configured_capacity: some_units(64),
        protected_duty: false,
        deployed_resource_digest: Some(deployed_resource_digest),
    }
}

/// Pure classifier-only witness rate. Consumer quote proofs use the indexed
/// scaled rate and the same monthly conversion as the production consumer.
pub open spec fn witness_resolved_rate() -> SavingsRate {
    decision::SavingsRate { usd_micros_per_unit: Some(1_000i128) }
}

pub open spec fn witness_scaled_rate() -> i128 {
    10_000_000i128
}

pub open spec fn consumer_unit_price_spec(check: CheckId, scaled: i128) -> Option<i128> {
    let monthly_scaled = if check == CheckId::OversizedServerlessMinimum {
        scaled.checked_mul(744)
    } else {
        Some(scaled)
    };
    match monthly_scaled {
        Some(value) if value > 0 && value % 10_000 == 0 => Some(value / 10_000),
        _ => None,
    }
}

pub open spec fn consumer_scaled_rate(check: CheckId, scaled: i128) -> SavingsRate {
    match consumer_unit_price_spec(check, scaled) {
        Some(rate) => SavingsRate { usd_micros_per_unit: Some(rate) },
        None => SavingsRate { usd_micros_per_unit: None },
    }
}

proof fn witness_serverless_priced(deployed_resource_digest: [u8; 32])
    ensures
        decision::classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_serverless_evidence(deployed_resource_digest),
            witness_resolved_rate(),
            2,
        ) == (Classification::Priced { excess_units: 56, monthly_savings: 56_000 }),
{
    let e = witness_serverless_evidence(deployed_resource_digest);
    let result = decision::classify_spec(
        CheckId::OversizedServerlessMinimum,
        e,
        witness_resolved_rate(),
        2,
    );
    reveal(decision::checked_excess_spec);
    reveal(decision::checked_savings_spec);
    assert(decision::quantities_valid_spec(e));
    assert(decision::utilization_within_interval_spec(4, 744));
    assert(result == (Classification::Priced { excess_units: 56, monthly_savings: 56_000 }));
}

proof fn witness_iops_priced(deployed_resource_digest: [u8; 32])
    ensures
        decision::classify_spec(
            CheckId::ProvisionedIopsHeadroom,
            witness_iops_evidence(deployed_resource_digest),
            witness_resolved_rate(),
            2,
        ) == (Classification::Priced { excess_units: 56, monthly_savings: 56_000 }),
{
    let e = witness_iops_evidence(deployed_resource_digest);
    let result = decision::classify_spec(
        CheckId::ProvisionedIopsHeadroom,
        e,
        witness_resolved_rate(),
        2,
    );
    reveal(decision::checked_excess_spec);
    reveal(decision::checked_savings_spec);
    assert(decision::quantities_valid_spec(e));
    assert(decision::utilization_within_interval_spec(4, 744));
    assert(result == (Classification::Priced { excess_units: 56, monthly_savings: 56_000 }));
}

proof fn witness_serverless_missing_rate_not_assessed(deployed_resource_digest: [u8; 32])
    ensures
        decision::classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_serverless_evidence(deployed_resource_digest),
            decision::SavingsRate { usd_micros_per_unit: None },
            2,
        ) == (Classification::NotAssessed(NotAssessedReason::MissingSavingsRate)),
{
    let e = witness_serverless_evidence(deployed_resource_digest);
    let result = decision::classify_spec(
        CheckId::OversizedServerlessMinimum,
        e,
        decision::SavingsRate { usd_micros_per_unit: None },
        2,
    );
    reveal(decision::checked_excess_spec);
    assert(decision::quantities_valid_spec(e));
    assert(decision::utilization_within_interval_spec(8, 744));
    assert(result == (Classification::NotAssessed(NotAssessedReason::MissingSavingsRate)));
}

proof fn witness_serverless_missing_lookback_not_assessed(deployed_resource_digest: [u8; 32])
    ensures
        decision::classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_no_lookback_evidence(deployed_resource_digest),
            witness_resolved_rate(),
            2,
        ) == (Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)),
{
    let e = witness_no_lookback_evidence(deployed_resource_digest);
    let result = decision::classify_spec(
        CheckId::OversizedServerlessMinimum,
        e,
        witness_resolved_rate(),
        2,
    );
    assert(decision::quantities_valid_spec(e));
    assert(result == (Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)));
}

pub open spec fn witness_no_lookback_evidence(
    deployed_resource_digest: [u8; 32],
) -> WorkloadEvidence {
    WorkloadEvidence {
        workload_kind: WorkloadKind::ServerlessCluster,
        observed_utilization: some_units(8),
        lookback_hours: None,
        configured_capacity: some_units(2),
        protected_duty: false,
        deployed_resource_digest: Some(deployed_resource_digest),
    }
}

proof fn witness_iops_missing_configured_not_assessed(deployed_resource_digest: [u8; 32])
    ensures
        decision::classify_spec(
            CheckId::ProvisionedIopsHeadroom,
            witness_no_configured_evidence(deployed_resource_digest),
            witness_resolved_rate(),
            2,
        ) == (Classification::NotAssessed(NotAssessedReason::MissingConfiguredCapacity)),
{
    let e = witness_no_configured_evidence(deployed_resource_digest);
    let result = decision::classify_spec(
        CheckId::ProvisionedIopsHeadroom,
        e,
        witness_resolved_rate(),
        2,
    );
    assert(decision::quantities_valid_spec(e));
    assert(result == (Classification::NotAssessed(NotAssessedReason::MissingConfiguredCapacity)));
}

pub open spec fn witness_no_configured_evidence(
    deployed_resource_digest: [u8; 32],
) -> WorkloadEvidence {
    WorkloadEvidence {
        workload_kind: WorkloadKind::ProvisionedInstance,
        observed_utilization: some_units(12_000),
        lookback_hours: some_units(744),
        configured_capacity: None,
        protected_duty: false,
        deployed_resource_digest: Some(deployed_resource_digest),
    }
}

proof fn witness_protected_is_protected(deployed_resource_digest: [u8; 32])
    ensures
        decision::classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_protected_evidence(deployed_resource_digest),
            witness_resolved_rate(),
            2,
        ) == (Classification::Protected),
{
    let e = witness_protected_evidence(deployed_resource_digest);
    let result = decision::classify_spec(
        CheckId::OversizedServerlessMinimum,
        e,
        witness_resolved_rate(),
        2,
    );
    assert(e.protected_duty);
    assert(result == (Classification::Protected));
}

pub open spec fn witness_protected_evidence(
    deployed_resource_digest: [u8; 32],
) -> WorkloadEvidence {
    WorkloadEvidence {
        workload_kind: WorkloadKind::ServerlessCluster,
        observed_utilization: some_units(8),
        lookback_hours: some_units(744),
        configured_capacity: some_units(2),
        protected_duty: true,
        deployed_resource_digest: Some(deployed_resource_digest),
    }
}

proof fn witness_wrong_kind_not_eligible(deployed_resource_digest: [u8; 32])
    ensures
        decision::classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_wrong_kind_evidence(deployed_resource_digest),
            witness_resolved_rate(),
            2,
        ) == (Classification::NotEligible),
{
    let e = witness_wrong_kind_evidence(deployed_resource_digest);
    let result = decision::classify_spec(
        CheckId::OversizedServerlessMinimum,
        e,
        witness_resolved_rate(),
        2,
    );
    assert(!decision::eligible_spec(e.workload_kind, CheckId::OversizedServerlessMinimum));
    assert(result == (Classification::NotEligible));
}

pub open spec fn witness_wrong_kind_evidence(
    deployed_resource_digest: [u8; 32],
) -> WorkloadEvidence {
    WorkloadEvidence {
        workload_kind: WorkloadKind::ProvisionedInstance,
        observed_utilization: some_units(8),
        lookback_hours: some_units(744),
        configured_capacity: some_units(2),
        protected_duty: false,
        deployed_resource_digest: Some(deployed_resource_digest),
    }
}

// Executable witnesses call the production exec functions.  The spec theorems
// above remain as symbolic properties; these functions exercise the exec/spec
// postconditions with concrete evidence and an unbound rate. Genuine quote
// binding and CSV projection are covered by native tests, not this proof.
fn exec_witness_serverless_priced() -> (result: Classification)
    ensures
        result == (Classification::Priced { excess_units: 56, monthly_savings: 84_000_000 }),
{
    proof! {
        reveal(decision::checked_excess_spec);
        reveal(decision::checked_savings_spec);
    }
    decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(4),
            lookback_hours: Some(744),
            configured_capacity: Some(64),
            protected_duty: false,
            deployed_resource_digest: Some([8;32]),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    )
}

fn exec_witness_iops_priced() -> (result: Classification)
    ensures
        result == (Classification::Priced { excess_units: 56, monthly_savings: 84_000_000i128 }),
{
    proof! {
        reveal(decision::checked_excess_spec);
        reveal(decision::checked_savings_spec);
    }
    decision::classify(
        CheckId::ProvisionedIopsHeadroom,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ProvisionedInstance,
            observed_utilization: Some(4),
            lookback_hours: Some(744),
            configured_capacity: Some(64),
            protected_duty: false,
            deployed_resource_digest: Some([8;32]),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    )
}

fn exec_witness_serverless_observed_exceeds_capacity() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { headroom_units: -6 }),
{
    proof! {
        reveal(decision::checked_excess_spec);
        reveal(decision::checked_savings_spec);
    }
    decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(4),
            lookback_hours: Some(744),
            configured_capacity: Some(2),
            protected_duty: false,
            deployed_resource_digest: Some([8;32]),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    )
}

fn exec_witness_iops_observed_exceeds_capacity() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { headroom_units: -6 }),
{
    proof! {
        reveal(decision::checked_excess_spec);
        reveal(decision::checked_savings_spec);
    }
    decision::classify(
        CheckId::ProvisionedIopsHeadroom,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ProvisionedInstance,
            observed_utilization: Some(4),
            lookback_hours: Some(744),
            configured_capacity: Some(2),
            protected_duty: false,
            deployed_resource_digest: Some([8;32]),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    )
}

fn exec_witness_serverless_just_below_boundary() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { headroom_units: -1 }),
{
    proof! {
        reveal(decision::checked_excess_spec);
        reveal(decision::checked_savings_spec);
    }
    decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(3),
            lookback_hours: Some(744),
            configured_capacity: Some(5),
            protected_duty: false,
            deployed_resource_digest: Some([8;32]),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    )
}

fn exec_witness_serverless_protected() -> (result: Classification)
    ensures
        result == Classification::Protected,
{
    decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(2),
            lookback_hours: Some(744),
            configured_capacity: Some(8),
            protected_duty: true,
            deployed_resource_digest: Some([8;32]),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    )
}

fn exec_witness_serverless_missing_rate_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingSavingsRate),
{
    proof! {
        reveal(decision::checked_excess_spec);
        reveal(decision::checked_savings_spec);
    }
    decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(4),
            lookback_hours: Some(744),
            configured_capacity: Some(64),
            protected_duty: false,
            deployed_resource_digest: Some([8;32]),
        },
        SavingsRate::unbound(None),
        2,
    )
}

fn exec_witness_serverless_missing_lookback_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
{
    decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(2),
            lookback_hours: None,
            configured_capacity: Some(8),
            protected_duty: false,
            deployed_resource_digest: Some([8;32]),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    )
}

fn exec_witness_iops_missing_configured_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingConfiguredCapacity),
{
    decision::classify(
        CheckId::ProvisionedIopsHeadroom,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ProvisionedInstance,
            observed_utilization: Some(4),
            lookback_hours: Some(744),
            configured_capacity: None,
            protected_duty: false,
            deployed_resource_digest: Some([8;32]),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    )
}

fn exec_witness_serverless_missing_observed_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingUtilization),
{
    decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: None,
            lookback_hours: Some(744),
            configured_capacity: Some(8),
            protected_duty: false,
            deployed_resource_digest: Some([8;32]),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    )
}

fn exec_witness_missing_deployed_identity_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
{
    decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(2),
            lookback_hours: Some(744),
            configured_capacity: Some(8),
            protected_duty: false,
            deployed_resource_digest: None,
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    )
}

fn exec_witness_negative_observed_invalid_quantity() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(-1),
            lookback_hours: Some(744),
            configured_capacity: Some(2),
            protected_duty: false,
            deployed_resource_digest: Some([8;32]),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    )
}

fn exec_witness_zero_configured_invalid_quantity() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(8),
            lookback_hours: Some(744),
            configured_capacity: Some(0),
            protected_duty: false,
            deployed_resource_digest: Some([8;32]),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    )
}

fn exec_witness_zero_lookback_invalid_quantity() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(8),
            lookback_hours: Some(0),
            configured_capacity: Some(2),
            protected_duty: false,
            deployed_resource_digest: Some([8;32]),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    )
}

fn exec_witness_policy_table_and_rule_ids() -> (result: bool)
    ensures
        result,
{
    let serverless = decision::SERVERLESS_POLICY_RULE;
    let iops = decision::PROVISIONED_IOPS_POLICY_RULE;
    assert(serverless.slot == PolicySlot::ServerlessMinimum);
    assert(serverless.check == CheckId::OversizedServerlessMinimum);
    assert(serverless.threshold == PolicySlot::ServerlessMinimum.threshold());
    assert(iops.slot == PolicySlot::ProvisionedIops);
    assert(iops.check == CheckId::ProvisionedIopsHeadroom);
    assert(iops.threshold == PolicySlot::ProvisionedIops.threshold());
    assert(serverless.threshold == 2);
    assert(iops.threshold == 2);
    assert(serverless.eligible_kind == "AWS::RDS::DBCluster");
    assert(serverless.aws_source == "rds:DescribeDBClusters+cloudwatch:GetMetricData");
    assert(serverless.units == "ACU-Hr");
    assert(serverless.signal == "configured minimum ACU exceeds twice observed average ACU");
    assert(serverless.lookback_hours == 744);
    assert(serverless.exclusion == "protection or retention duty observed for the cluster");
    assert(serverless.remediation
        == "lower the Aurora Serverless minimum ACU capacity toward twice observed utilization");
    assert(iops.eligible_kind == "AWS::RDS::DBInstance");
    assert(iops.aws_source == "rds:DescribeDBInstances+cloudwatch:GetMetricData");
    assert(iops.units == "IOPS-Mo");
    assert(iops.signal == "provisioned IOPS exceeds twice observed peak IOPS");
    assert(iops.lookback_hours == 744);
    assert(iops.exclusion == "protection or retention duty observed for the instance");
    assert(iops.remediation == "reduce provisioned IOPS toward twice observed peak utilization");
    assert(PolicySlot::ServerlessMinimum.as_str() == "wrds04.oversized_serverless_minimum");
    assert(PolicySlot::ServerlessMinimum.finding_rule_id()
        == b"wrds04.oversized_serverless_minimum");
    assert(PolicySlot::ProvisionedIops.as_str() == "wrds04.provisioned_iops_headroom");
    assert(PolicySlot::ProvisionedIops.finding_rule_id() == b"wrds04.provisioned_iops_headroom");
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_rule_id_and_threshold_contracts_are_verified() {
        assert_eq!(
            PolicySlot::ServerlessMinimum.finding_rule_id(),
            b"wrds04.oversized_serverless_minimum"
        );
        assert_eq!(
            PolicySlot::ProvisionedIops.finding_rule_id(),
            b"wrds04.provisioned_iops_headroom"
        );
        assert_eq!(
            decision::SERVERLESS_POLICY_RULE.check,
            PolicySlot::ServerlessMinimum.check()
        );
        assert_eq!(
            decision::PROVISIONED_IOPS_POLICY_RULE.check,
            PolicySlot::ProvisionedIops.check()
        );
        assert_eq!(
            decision::SERVERLESS_POLICY_RULE.threshold,
            PolicySlot::ServerlessMinimum.threshold()
        );
        assert_eq!(
            decision::PROVISIONED_IOPS_POLICY_RULE.threshold,
            PolicySlot::ProvisionedIops.threshold()
        );
    }

}

fn exec_witness_large_observed_is_below_threshold() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { headroom_units: -95_170 }),
{
    proof! { reveal(decision::checked_excess_spec); }
    decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(47_617),
            lookback_hours: Some(744),
            configured_capacity: Some(64),
            protected_duty: false,
            deployed_resource_digest: Some([8;32]),
        },
        SavingsRate::unbound(Some(1_500_000)),
        decision::SERVERLESS_POLICY_RULE.threshold,
    )
}

fn exec_witness_nonpositive_threshold_invalid_quantity() -> (result: (
    Classification,
    Classification,
))
    ensures
        result.0 == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        result.1 == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    let evidence = WorkloadEvidence {
        workload_kind: WorkloadKind::ServerlessCluster,
        observed_utilization: Some(8),
        lookback_hours: Some(744),
        configured_capacity: Some(2),
        protected_duty: false,
        deployed_resource_digest: Some([8;32]),
    };
    (
        decision::classify(
            CheckId::OversizedServerlessMinimum,
            evidence,
            SavingsRate::unbound(Some(1_500_000)),
            0,
        ),
        decision::classify(
            CheckId::OversizedServerlessMinimum,
            evidence,
            SavingsRate::unbound(Some(1_500_000)),
            -2,
        ),
    )
}

fn exec_witness_serverless_overflow_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
{
    proof! {
        reveal(decision::checked_excess_spec);
        reveal(decision::checked_savings_spec);
    }
    decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(8),
            lookback_hours: Some(744),
            configured_capacity: Some(i128::MAX),
            protected_duty: false,
            deployed_resource_digest: Some([8;32]),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    )
}

fn exec_witness_savings_overflow_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
{
    proof! {
        reveal(decision::checked_excess_spec);
        reveal(decision::checked_savings_spec);
    }
    decision::classify(
        CheckId::ProvisionedIopsHeadroom,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ProvisionedInstance,
            observed_utilization: Some(744 * 64),
            lookback_hours: Some(744),
            configured_capacity: Some(1),
            protected_duty: false,
            deployed_resource_digest: Some([8;32]),
        },
        SavingsRate::unbound(Some(i128::MAX)),
        2,
    )
}

pub open spec fn consumer_boundary_classify_spec(
    check: CheckId,
    evidence: WorkloadEvidence,
    rate: SavingsRate,
    threshold: i128,
    aws_source_bound: bool,
    dependency_scope_bound: bool,
    observation_bound: bool,
) -> Classification {
    if !aws_source_bound {
        Classification::NotAssessed(NotAssessedReason::MissingAwsSource)
    } else if !dependency_scope_bound {
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    } else if !observation_bound {
        Classification::NotAssessed(NotAssessedReason::MissingObservationBinding)
    } else {
        decision::classify_spec(check, evidence, rate, threshold)
    }
}

pub open spec fn consumer_observation_binding_spec(
    observation_reference: Option<i128>,
    provenance_reference: Option<i128>,
    observation_timestamp: Option<i128>,
    provenance_timestamp: Option<i128>,
) -> bool {
    observation_reference.is_some() && observation_timestamp.is_some() && observation_reference
        == provenance_reference && observation_timestamp == provenance_timestamp
}

pub open spec fn consumer_observation_classify_spec(
    check: CheckId,
    evidence: WorkloadEvidence,
    rate: SavingsRate,
    threshold: i128,
    observation_reference: Option<i128>,
    provenance_reference: Option<i128>,
    observation_timestamp: Option<i128>,
    provenance_timestamp: Option<i128>,
) -> Classification {
    if observation_reference.is_none() || observation_timestamp.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingObservationBinding)
    } else if !consumer_observation_binding_spec(
        observation_reference,
        provenance_reference,
        observation_timestamp,
        provenance_timestamp,
    ) {
        Classification::NotAssessed(NotAssessedReason::StaleObservationBinding)
    } else {
        decision::classify_spec(check, evidence, rate, threshold)
    }
}

proof fn stale_observation_is_rejected_and_matching_observation_recovers()
    ensures
        consumer_observation_classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_serverless_evidence([8;32]),
            consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
            2,
            Some(8),
            Some(7),
            Some(12),
            Some(12),
        ) == Classification::NotAssessed(NotAssessedReason::StaleObservationBinding),
        consumer_boundary_savings_spec(
            consumer_observation_classify_spec(
                CheckId::OversizedServerlessMinimum,
                witness_serverless_evidence([8;32]),
                consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
                2,
                Some(8),
                Some(7),
                Some(12),
                Some(12),
            ),
        ) == 0,
        consumer_observation_classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_serverless_evidence([8;32]),
            consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
            2,
            Some(7),
            Some(7),
            Some(12),
            Some(12),
        ) == (Classification::Priced { excess_units: 56, monthly_savings: 41_664_000 }),
        consumer_observation_classify_spec(
            CheckId::ProvisionedIopsHeadroom,
            witness_iops_evidence([8;32]),
            consumer_scaled_rate(CheckId::ProvisionedIopsHeadroom, witness_scaled_rate()),
            2,
            Some(7),
            Some(7),
            Some(13),
            Some(12),
        ) == Classification::NotAssessed(NotAssessedReason::StaleObservationBinding),
        consumer_observation_classify_spec(
            CheckId::ProvisionedIopsHeadroom,
            witness_iops_evidence([8;32]),
            consumer_scaled_rate(CheckId::ProvisionedIopsHeadroom, witness_scaled_rate()),
            2,
            Some(7),
            Some(7),
            Some(12),
            Some(12),
        ) == (Classification::Priced { excess_units: 56, monthly_savings: 56_000 }),
{
}

pub open spec fn consumer_boundary_savings_spec(classification: Classification) -> i128 {
    match classification {
        Classification::Priced { monthly_savings, .. } => monthly_savings,
        _ => 0,
    }
}

proof fn consumer_quote_conversion_and_unrepresentable_serverless_probe()
    ensures
        consumer_unit_price_spec(
            CheckId::OversizedServerlessMinimum,
            witness_scaled_rate(),
        ) == Some(744_000),
        consumer_unit_price_spec(
            CheckId::ProvisionedIopsHeadroom,
            witness_scaled_rate(),
        ) == Some(1_000),
        consumer_unit_price_spec(CheckId::OversizedServerlessMinimum, 1) == None,
{
}

proof fn consumer_boundary_rejects_stale_evidence_and_recovers_for_both_checks()
    ensures
        consumer_boundary_classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_serverless_evidence([8;32]),
            consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
            2,
            true,
            true,
            true,
        ) == (Classification::Priced { excess_units: 56, monthly_savings: 41_664_000 }),
        consumer_boundary_classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_serverless_evidence([8;32]),
            consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
            2,
            false,
            true,
            true,
        ) == Classification::NotAssessed(NotAssessedReason::MissingAwsSource),
        consumer_boundary_classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_serverless_evidence([8;32]),
            consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
            2,
            true,
            false,
            true,
        ) == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        consumer_boundary_classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_serverless_evidence([8;32]),
            consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
            2,
            true,
            true,
            false,
        ) == Classification::NotAssessed(NotAssessedReason::MissingObservationBinding),
        consumer_boundary_classify_spec(
            CheckId::ProvisionedIopsHeadroom,
            witness_iops_evidence([8;32]),
            consumer_scaled_rate(CheckId::ProvisionedIopsHeadroom, witness_scaled_rate()),
            2,
            true,
            true,
            true,
        ) == (Classification::Priced { excess_units: 56, monthly_savings: 56_000 }),
        consumer_boundary_classify_spec(
            CheckId::ProvisionedIopsHeadroom,
            witness_iops_evidence([8;32]),
            consumer_scaled_rate(CheckId::ProvisionedIopsHeadroom, witness_scaled_rate()),
            2,
            false,
            true,
            true,
        ) == Classification::NotAssessed(NotAssessedReason::MissingAwsSource),
        consumer_boundary_classify_spec(
            CheckId::ProvisionedIopsHeadroom,
            witness_iops_evidence([8;32]),
            consumer_scaled_rate(CheckId::ProvisionedIopsHeadroom, witness_scaled_rate()),
            2,
            true,
            false,
            true,
        ) == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        consumer_boundary_classify_spec(
            CheckId::ProvisionedIopsHeadroom,
            witness_iops_evidence([8;32]),
            consumer_scaled_rate(CheckId::ProvisionedIopsHeadroom, witness_scaled_rate()),
            2,
            true,
            true,
            false,
        ) == Classification::NotAssessed(NotAssessedReason::MissingObservationBinding),
        consumer_boundary_savings_spec(
            consumer_boundary_classify_spec(
                CheckId::OversizedServerlessMinimum,
                witness_serverless_evidence([8;32]),
                consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
                2,
                true,
                false,
                true,
            ),
        ) == 0,
        consumer_boundary_savings_spec(
            consumer_boundary_classify_spec(
                CheckId::ProvisionedIopsHeadroom,
                witness_iops_evidence([8;32]),
                consumer_scaled_rate(CheckId::ProvisionedIopsHeadroom, witness_scaled_rate()),
                2,
                true,
                true,
                false,
            ),
        ) == 0,
{
}

fn exec_witness_wrong_kind_not_eligible() -> (result: Classification)
    ensures
        result == Classification::NotEligible,
{
    decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ProvisionedInstance,
            observed_utilization: Some(2),
            lookback_hours: Some(744),
            configured_capacity: Some(8),
            protected_duty: false,
            deployed_resource_digest: Some([8;32]),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    )
}

} // verus!
fn main() {}
