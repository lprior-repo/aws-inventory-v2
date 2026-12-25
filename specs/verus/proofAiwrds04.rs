#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wrds04/decision.rs"]
mod decision;

use decision::{
    CheckId, Classification, NotAssessedReason, SavingsRate, WorkloadEvidence, WorkloadKind,
};
use vstd::prelude::*;

verus! {

const DIGEST: [u8; 32] = [8u8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8];

pub open spec fn ev(
    kind: WorkloadKind,
    digest: Option<[u8; 32]>,
    observed: Option<i128>,
    lookback: Option<i128>,
    configured: Option<i128>,
    protected_duty: bool,
) -> WorkloadEvidence {
    WorkloadEvidence {
        workload_kind: kind,
        observed_utilization: observed,
        lookback_hours: lookback,
        configured_capacity: configured,
        protected_duty,
        deployed_resource_digest: digest,
    }
}

pub open spec fn savings_rate(usd_micros_per_unit: Option<i128>) -> SavingsRate {
    SavingsRate { usd_micros_per_unit }
}

proof fn priced_has_positive_excess(
    check: CheckId,
    e: WorkloadEvidence,
    rate: SavingsRate,
    threshold: i128,
    units: i128,
    savings: i128,
)
    requires
        decision::classify_spec(check, e, rate, threshold)
            == (Classification::Priced { excess_units: units, monthly_savings: savings }),
    ensures
        units > 0,
{
}

proof fn acu_priced_p95_4() {
    assert(decision::classify_spec(
        CheckId::OversizedServerlessMinimum,
        ev(WorkloadKind::ServerlessCluster, Some(DIGEST), Some(40), Some(720), Some(16), false),
        savings_rate(Some(2)),
        16,
    ) == (Classification::Priced { excess_units: 11, monthly_savings: 22 })) by (compute_only);
}

proof fn acu_priced_p95_12_0() {
    assert(decision::classify_spec(
        CheckId::OversizedServerlessMinimum,
        ev(WorkloadKind::ServerlessCluster, Some(DIGEST), Some(120), Some(720), Some(16), false),
        savings_rate(Some(2)),
        16,
    ) == (Classification::Priced { excess_units: 1, monthly_savings: 2 })) by (compute_only);
}

proof fn acu_below_p95_12_1() {
    assert(decision::classify_spec(
        CheckId::OversizedServerlessMinimum,
        ev(WorkloadKind::ServerlessCluster, Some(DIGEST), Some(121), Some(720), Some(16), false),
        savings_rate(Some(2)),
        16,
    ) == (Classification::BelowThreshold { headroom_units: 0 })) by (compute_only);
}

proof fn iops_priced_p95_2500() {
    assert(decision::classify_spec(
        CheckId::ProvisionedIopsHeadroom,
        ev(WorkloadKind::ProvisionedInstance, Some(DIGEST), Some(2500), Some(720), Some(10000), false),
        savings_rate(Some(2)),
        10000,
    ) == (Classification::Priced { excess_units: 6875, monthly_savings: 13750 })) by (compute_only);
}

proof fn iops_priced_p95_7999() {
    assert(decision::classify_spec(
        CheckId::ProvisionedIopsHeadroom,
        ev(WorkloadKind::ProvisionedInstance, Some(DIGEST), Some(7999), Some(720), Some(10000), false),
        savings_rate(Some(2)),
        10000,
    ) == (Classification::Priced { excess_units: 1, monthly_savings: 2 })) by (compute_only);
}

proof fn iops_below_p95_8000() {
    assert(decision::classify_spec(
        CheckId::ProvisionedIopsHeadroom,
        ev(WorkloadKind::ProvisionedInstance, Some(DIGEST), Some(8000), Some(720), Some(10000), false),
        savings_rate(Some(2)),
        10000,
    ) == (Classification::BelowThreshold { headroom_units: 0 })) by (compute_only);
}

proof fn checked_excess_iops_2500() {
    assert(decision::checked_excess_spec(CheckId::ProvisionedIopsHeadroom, 2500, 10000, 10000) == Some(6875i128)) by (compute_only);
}

proof fn protected_serverless_is_protected() {
    assert(decision::classify_spec(
        CheckId::OversizedServerlessMinimum,
        ev(WorkloadKind::ServerlessCluster, Some(DIGEST), Some(40), Some(720), Some(16), true),
        savings_rate(Some(2)),
        16,
    ) == Classification::Protected) by (compute_only);
}

proof fn wrong_kind_is_not_eligible() {
    assert(decision::classify_spec(
        CheckId::OversizedServerlessMinimum,
        ev(WorkloadKind::ProvisionedInstance, Some(DIGEST), Some(40), Some(720), Some(16), false),
        savings_rate(Some(2)),
        16,
    ) == Classification::NotEligible) by (compute_only);
}

proof fn missing_identity_not_assessed() {
    assert(decision::classify_spec(
        CheckId::OversizedServerlessMinimum,
        ev(WorkloadKind::ServerlessCluster, None, Some(40), Some(720), Some(16), false),
        savings_rate(Some(2)),
        16,
    ) == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)) by (compute_only);
}

proof fn missing_rate_not_assessed() {
    assert(decision::classify_spec(
        CheckId::OversizedServerlessMinimum,
        ev(WorkloadKind::ServerlessCluster, Some(DIGEST), Some(40), Some(720), Some(16), false),
        savings_rate(None),
        16,
    ) == Classification::NotAssessed(NotAssessedReason::MissingSavingsRate)) by (compute_only);
}

proof fn missing_lookback_not_assessed() {
    assert(decision::classify_spec(
        CheckId::OversizedServerlessMinimum,
        ev(WorkloadKind::ServerlessCluster, Some(DIGEST), Some(40), None, Some(16), false),
        savings_rate(Some(2)),
        16,
    ) == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)) by (compute_only);
}

proof fn missing_utilization_not_assessed() {
    assert(decision::classify_spec(
        CheckId::OversizedServerlessMinimum,
        ev(WorkloadKind::ServerlessCluster, Some(DIGEST), None, Some(720), Some(16), false),
        savings_rate(Some(2)),
        16,
    ) == Classification::NotAssessed(NotAssessedReason::MissingUtilization)) by (compute_only);
}

proof fn negative_observed_is_invalid() {
    assert(decision::classify_spec(
        CheckId::OversizedServerlessMinimum,
        ev(WorkloadKind::ServerlessCluster, Some(DIGEST), Some(-1i128), Some(720), Some(16), false),
        savings_rate(Some(2)),
        16,
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)) by (compute_only);
}

proof fn zero_lookback_is_invalid() {
    assert(decision::classify_spec(
        CheckId::OversizedServerlessMinimum,
        ev(WorkloadKind::ServerlessCluster, Some(DIGEST), Some(40), Some(0), Some(16), false),
        savings_rate(Some(2)),
        16,
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)) by (compute_only);
}

proof fn wrong_threshold_is_invalid() {
    assert(decision::classify_spec(
        CheckId::OversizedServerlessMinimum,
        ev(WorkloadKind::ServerlessCluster, Some(DIGEST), Some(40), Some(720), Some(15), false),
        savings_rate(Some(2)),
        15,
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)) by (compute_only);
}

proof fn savings_overflow_not_assessed() {
    assert(decision::classify_spec(
        CheckId::OversizedServerlessMinimum,
        ev(WorkloadKind::ServerlessCluster, Some(DIGEST), Some(0), Some(720), Some(16), false),
        savings_rate(Some(i128::MAX)),
        16,
    ) == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)) by (compute_only);
}

}
