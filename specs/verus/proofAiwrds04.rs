#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wrds04/decision.rs"]
mod decision;

use decision::{
    CheckId, Classification, NotAssessedReason, PolicySlot, SavingsRate, WorkloadEvidence,
    WorkloadKind,
};
use vstd::prelude::*;
use vstd::string::StringSliceAdditionalSpecFns;

verus! {

const WITNESS_DIGEST: [u8; 32] = [
    8u8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
];

const WITNESS_OTHER_DIGEST: [u8; 32] = [
    9u8,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
];

pub open spec fn some_units(units: i128) -> Option<i128> {
    Some(units)
}

proof fn threshold_boundary_exact(observed: i128, configured: i128, threshold: i128)
    requires
        observed >= 0,
        configured > 0,
        threshold > 0,
        i128::MIN <= observed * threshold,
        observed * threshold <= i128::MAX,
        threshold == 8,
    ensures
        match decision::threshold_split_spec(CheckId::OversizedServerlessMinimum, observed, configured, threshold).1 {
            Classification::Priced { excess_units, .. } => {
                excess_units > 0 && configured > observed * threshold
            },
            Classification::BelowThreshold { headroom_units } => {
                headroom_units <= 0 && configured <= observed * threshold
            },
            _ => false,
        },
{
    assert(observed >= 0);
    assert(decision::checked_product_spec(observed, threshold).is_some());
    assert(observed * threshold <= i128::MAX);
    assert(observed * threshold >= i128::MIN);
    assert(decision::checked_difference_spec(configured, (observed * threshold) as i128).is_some());
    assert(decision::either_side_spec(CheckId::OversizedServerlessMinimum, observed, configured, threshold));
}

proof fn priced_serverless_implies_proven_excess(
    e: WorkloadEvidence,
    rate: SavingsRate,
    threshold: i128,
)
    requires
        e.workload_kind == WorkloadKind::ServerlessCluster,
        rate.usd_micros_per_unit == Some(720_000i128),
        threshold == decision::SERVERLESS_POLICY_RULE.threshold,
        e.observed_utilization == some_units(40),
        e.lookback_hours == some_units(720),
        e.configured_capacity == some_units(16),
        e.protected_duty == false,
        e.deployed_resource_digest.is_some(),
    ensures
        match decision::classify_spec(CheckId::OversizedServerlessMinimum, e, rate, threshold) {
            Classification::Priced { excess_units, monthly_savings } => {
                excess_units == 11 && monthly_savings == 7_920_000
            },
            _ => false,
        },
{
    reveal(decision::checked_excess_spec);
    reveal(decision::checked_savings_spec);
    assert(decision::quantities_valid_spec(e));
    assert(decision::utilization_within_interval_spec(40, 720));
    assert(decision::classify_spec(CheckId::OversizedServerlessMinimum, e, rate, threshold) == (
    Classification::Priced { excess_units: 11, monthly_savings: 7_920_000 }));
}

proof fn priced_iops_implies_proven_excess(e: WorkloadEvidence, rate: SavingsRate, threshold: i128)
    requires
        e.workload_kind == WorkloadKind::ProvisionedInstance,
        rate.usd_micros_per_unit == Some(1_000i128),
        threshold == decision::PROVISIONED_IOPS_POLICY_RULE.threshold,
        e.observed_utilization == some_units(2_500),
        e.lookback_hours == some_units(720),
        e.configured_capacity == some_units(10_000),
        e.protected_duty == false,
        e.deployed_resource_digest.is_some(),
    ensures
        match decision::classify_spec(CheckId::ProvisionedIopsHeadroom, e, rate, threshold) {
            Classification::Priced { excess_units, monthly_savings } => {
                excess_units == 6_875 && monthly_savings == 6_875_000
            },
            _ => false,
        },
{
    reveal(decision::checked_excess_spec);
    reveal(decision::checked_savings_spec);
    assert(decision::quantities_valid_spec(e));
    assert(decision::utilization_within_interval_spec(2_500, 720));
    assert(decision::classify_spec(CheckId::ProvisionedIopsHeadroom, e, rate, threshold) == (
    Classification::Priced { excess_units: 6_875, monthly_savings: 6_875_000 }));
}

pub exec fn exec_witness_serverless_evidence(deployed_resource_digest: [u8; 32]) -> (result:
    WorkloadEvidence)
    ensures
        result.workload_kind == WorkloadKind::ServerlessCluster,
        result.observed_utilization == Some(4),
        result.lookback_hours == Some(720),
        result.configured_capacity == Some(64),
        result.deployed_resource_digest == Some(deployed_resource_digest),
{
    WorkloadEvidence {
        workload_kind: WorkloadKind::ServerlessCluster,
        observed_utilization: Some(4),
        lookback_hours: Some(720),
        configured_capacity: Some(64),
        protected_duty: false,
        deployed_resource_digest: Some(deployed_resource_digest),
    }
}

pub open spec fn witness_serverless_evidence(
    deployed_resource_digest: [u8; 32],
) -> WorkloadEvidence {
    WorkloadEvidence {
        workload_kind: WorkloadKind::ServerlessCluster,
        observed_utilization: some_units(4),
        lookback_hours: some_units(720),
        configured_capacity: some_units(64),
        protected_duty: false,
        deployed_resource_digest: Some(deployed_resource_digest),
    }
}

pub open spec fn witness_iops_evidence(deployed_resource_digest: [u8; 32]) -> WorkloadEvidence {
    WorkloadEvidence {
        workload_kind: WorkloadKind::ProvisionedInstance,
        observed_utilization: some_units(4),
        lookback_hours: some_units(720),
        configured_capacity: some_units(64),
        protected_duty: false,
        deployed_resource_digest: Some(deployed_resource_digest),
    }
}

pub open spec fn witness_resolved_rate() -> SavingsRate {
    decision::SavingsRate { usd_micros_per_unit: Some(720_000i128) }
}

pub open spec fn witness_scaled_rate() -> i128 {
    10_000_000i128
}

pub open spec fn consumer_unit_price_spec(check: CheckId, scaled: i128) -> Option<i128> {
    let serverless = check == CheckId::OversizedServerlessMinimum;
    let monthly_scaled = if serverless {
        decision::checked_product_spec(scaled, 720)
    } else {
        Some(scaled)
    };
    match monthly_scaled {
        Some(value) if value > 0 && value % 10_000 == 0 => Some((value / 10_000) as i128),
        _ => None,
    }
}

exec fn exec_consumer_unit_price(check: CheckId, scaled: i128) -> (result: Option<i128>)
    ensures
        result.is_some() == consumer_unit_price_spec(check, scaled).is_some(),
        result.is_some() ==> result->Some_0 as int == consumer_unit_price_spec(
            check,
            scaled,
        )->Some_0 as int,
{
    proof! {
        reveal(consumer_unit_price_spec);
        reveal(decision::checked_product_spec);
    }
    let result = decision::flux_core::monthly_micros_unit_price(
        scaled,
        check == CheckId::OversizedServerlessMinimum,
    );
    assert(result.is_some() == consumer_unit_price_spec(check, scaled).is_some());
    if let Some(price) = result {
        assert(price as int == consumer_unit_price_spec(check, scaled)->Some_0 as int);
    }
    result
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
        ) == (Classification::Priced { excess_units: 56, monthly_savings: 40_320_000 }),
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
    assert(decision::utilization_within_interval_spec(4, 720));
    assert(result == (Classification::Priced { excess_units: 56, monthly_savings: 40_320_000 }));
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
    assert(decision::utilization_within_interval_spec(4, 720));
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
    assert(decision::utilization_within_interval_spec(4, 720));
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
        lookback_hours: some_units(720),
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
        lookback_hours: some_units(720),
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
        lookback_hours: some_units(720),
        configured_capacity: some_units(2),
        protected_duty: false,
        deployed_resource_digest: Some(deployed_resource_digest),
    }
}

fn exec_witness_serverless_priced() -> (result: Classification)
    ensures
        result == (Classification::Priced { excess_units: 56, monthly_savings: 40_320_000i128 }),
        consumer_boundary_classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_serverless_evidence(WITNESS_DIGEST),
            SavingsRate { usd_micros_per_unit: Some(720_000) },
            decision::SERVERLESS_POLICY_RULE.threshold,
            true,
            true,
            true,
        ) == result,
{
    proof! {
        reveal(decision::checked_excess_spec);
        reveal(decision::checked_savings_spec);
    }
    let serverless_rate = decision::flux_core::monthly_micros_unit_price(10_000_000, true);
    assert(serverless_rate == Some(720_000));
    let result = decision::classify_with_policy_lookback(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(4),
            lookback_hours: Some(720),
            configured_capacity: Some(64),
            protected_duty: false,
            deployed_resource_digest: Some(WITNESS_DIGEST),
        },
        SavingsRate::unbound(serverless_rate),
    );
    assert(result == (Classification::Priced {
        excess_units: 56,
        monthly_savings: 40_320_000i128,
    }));
    result
}

fn exec_witness_iops_priced() -> (result: Classification)
    ensures
        result == (Classification::Priced { excess_units: 56, monthly_savings: 56_000i128 }),
        consumer_boundary_classify_spec(
            CheckId::ProvisionedIopsHeadroom,
            witness_iops_evidence(WITNESS_DIGEST),
            SavingsRate { usd_micros_per_unit: Some(1_000) },
            decision::PROVISIONED_IOPS_POLICY_RULE.threshold,
            true,
            true,
            true,
        ) == result,
{
    proof! {
        reveal(decision::checked_excess_spec);
        reveal(decision::checked_savings_spec);
    }
    let result = decision::classify_with_policy_lookback(
        CheckId::ProvisionedIopsHeadroom,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ProvisionedInstance,
            observed_utilization: Some(4),
            lookback_hours: Some(720),
            configured_capacity: Some(64),
            protected_duty: false,
            deployed_resource_digest: Some(WITNESS_DIGEST),
        },
        SavingsRate::unbound(Some(1_000)),
    );
    assert(result == (Classification::Priced { excess_units: 56, monthly_savings: 56_000i128 }));
    result
}

fn exec_witness_serverless_observed_exceeds_capacity() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { headroom_units: -6i128 }),
{
    proof! {
        reveal(decision::checked_excess_spec);
        reveal(decision::checked_savings_spec);
    }
    let result = decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(4),
            lookback_hours: Some(720),
            configured_capacity: Some(2),
            protected_duty: false,
            deployed_resource_digest: Some(WITNESS_DIGEST),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    );
    assert(result == (Classification::BelowThreshold { headroom_units: -6i128 }));
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
fn exec_witness_iops_observed_exceeds_capacity() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { headroom_units: -6i128 }),
{
    proof! {
        reveal(decision::checked_excess_spec);
        reveal(decision::checked_savings_spec);
    }
    let result = decision::classify(
        CheckId::ProvisionedIopsHeadroom,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ProvisionedInstance,
            observed_utilization: Some(4),
            lookback_hours: Some(720),
            configured_capacity: Some(2),
            protected_duty: false,
            deployed_resource_digest: Some(WITNESS_DIGEST),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    );
    assert(result == (Classification::BelowThreshold { headroom_units: -6i128 }));
    result
}

fn exec_witness_serverless_just_below_boundary() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { headroom_units: -1i128 }),
{
    proof! {
        reveal(decision::checked_excess_spec);
        reveal(decision::checked_savings_spec);
    }
    let result = decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(2),
            lookback_hours: Some(720),
            configured_capacity: Some(3),
            protected_duty: false,
            deployed_resource_digest: Some(WITNESS_DIGEST),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    );
    assert(result == (Classification::BelowThreshold { headroom_units: -1i128 }));
    result
}

fn exec_witness_serverless_protected() -> (result: Classification)
    ensures
        result == Classification::Protected,
{
    let result = decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(2),
            lookback_hours: Some(720),
            configured_capacity: Some(8),
            protected_duty: true,
            deployed_resource_digest: Some(WITNESS_DIGEST),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    );
    assert(result == Classification::Protected);
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
fn exec_witness_serverless_no_excess_does_not_need_rate() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { headroom_units: 0 }),
{
    proof! { reveal(decision::checked_excess_spec); }
    let result = decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(4),
            lookback_hours: Some(720),
            configured_capacity: Some(8),
            protected_duty: false,
            deployed_resource_digest: Some(WITNESS_DIGEST),
        },
        SavingsRate::unbound(None),
        2,
    );
    assert(result == Classification::BelowThreshold { headroom_units: 0 });
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
fn exec_witness_serverless_missing_lookback_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
{
    proof! {
        reveal(decision::checked_excess_spec);
        reveal(decision::checked_savings_spec);
    }
    let result = decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(4),
            lookback_hours: None,
            configured_capacity: Some(64),
            protected_duty: false,
            deployed_resource_digest: Some(WITNESS_DIGEST),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours));
    result
}

fn exec_witness_iops_missing_configured_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingConfiguredCapacity),
{
    let result = decision::classify(
        CheckId::ProvisionedIopsHeadroom,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ProvisionedInstance,
            observed_utilization: Some(4),
            lookback_hours: Some(720),
            configured_capacity: None,
            protected_duty: false,
            deployed_resource_digest: Some(WITNESS_DIGEST),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingConfiguredCapacity));
    result
}

fn exec_witness_serverless_missing_observed_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingUtilization),
{
    let result = decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: None,
            lookback_hours: Some(720),
            configured_capacity: Some(8),
            protected_duty: false,
            deployed_resource_digest: Some(WITNESS_DIGEST),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingUtilization));
    result
}

fn exec_witness_missing_deployed_identity_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
{
    let result = decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(2),
            lookback_hours: Some(720),
            configured_capacity: Some(8),
            protected_duty: false,
            deployed_resource_digest: None,
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity));
    result
}

fn exec_witness_negative_observed_invalid_quantity() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    let result = decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(-1),
            lookback_hours: Some(720),
            configured_capacity: Some(2),
            protected_duty: false,
            deployed_resource_digest: Some(WITNESS_DIGEST),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    result
}

fn exec_witness_zero_configured_invalid_quantity() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    let result = decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(8),
            lookback_hours: Some(720),
            configured_capacity: Some(0),
            protected_duty: false,
            deployed_resource_digest: Some(WITNESS_DIGEST),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    result
}

fn exec_witness_zero_lookback_invalid_quantity() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    let result = decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(8),
            lookback_hours: Some(0),
            configured_capacity: Some(2),
            protected_duty: false,
            deployed_resource_digest: Some(WITNESS_DIGEST),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    result
}

fn exec_witness_wrong_lookback_is_rejected() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    let result = decision::classify_with_policy_lookback(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(4),
            lookback_hours: Some(1),
            configured_capacity: Some(64),
            protected_duty: false,
            deployed_resource_digest: Some(WITNESS_DIGEST),
        },
        SavingsRate::unbound(Some(720_000)),
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    result
}

fn exec_witness_policy_table_and_rule_ids() -> (result: bool)
    ensures
        result,
{
    let serverless = decision::SERVERLESS_POLICY_RULE;
    let iops = decision::PROVISIONED_IOPS_POLICY_RULE;
    assert(serverless.slot == PolicySlot::ServerlessMinimum);
    assert(serverless.check == CheckId::OversizedServerlessMinimum);
    assert(serverless.threshold == 2);
    assert(iops.slot == PolicySlot::ProvisionedIops);
    assert(iops.check == CheckId::ProvisionedIopsHeadroom);
    assert(iops.threshold == 2);
    assert(serverless.threshold == 2);
    assert(iops.threshold == 2);
    assert(serverless.eligible_kind == "AWS::RDS::DBCluster");
    assert(serverless.aws_source == "rds:DescribeDBClusters+cloudwatch:GetMetricData");
    assert(serverless.units == "ACU-Hr");
    assert(serverless.signal == "configured minimum ACU exceeds twice observed average ACU");
    assert(serverless.lookback_hours == 720);
    assert(serverless.exclusion == "protection or retention duty observed for the cluster");
    assert(serverless.remediation
        == "lower the Aurora Serverless minimum ACU capacity toward twice observed utilization");
    assert(iops.eligible_kind == "AWS::RDS::DBInstance");
    assert(iops.aws_source == "rds:DescribeDBInstances+cloudwatch:GetMetricData");
    assert(iops.units == "IOPS-Mo");
    assert(iops.signal == "provisioned IOPS exceeds twice observed peak IOPS");
    assert(iops.lookback_hours == 720);
    assert(iops.exclusion == "protection or retention duty observed for the instance");
    assert(iops.remediation == "reduce provisioned IOPS toward twice observed peak utilization");
    assert(serverless.slot == PolicySlot::ServerlessMinimum);
    assert(iops.slot == PolicySlot::ProvisionedIops);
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
        result == (Classification::BelowThreshold { headroom_units: -95_170i128 }),
{
    proof! { reveal(decision::checked_excess_spec); }
    let result = decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(47_617),
            lookback_hours: Some(720),
            configured_capacity: Some(64),
            protected_duty: false,
            deployed_resource_digest: Some(WITNESS_DIGEST),
        },
        SavingsRate::unbound(Some(1_500_000)),
        decision::SERVERLESS_POLICY_RULE.threshold,
    );
    assert(result == (Classification::BelowThreshold { headroom_units: -95_170i128 }));
    result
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
        lookback_hours: Some(720),
        configured_capacity: Some(2),
        protected_duty: false,
        deployed_resource_digest: Some(WITNESS_DIGEST),
    };
    let zero = decision::classify(
        CheckId::OversizedServerlessMinimum,
        evidence,
        SavingsRate::unbound(Some(1_500_000)),
        0,
    );
    let negative = decision::classify(
        CheckId::OversizedServerlessMinimum,
        evidence,
        SavingsRate::unbound(Some(1_500_000)),
        -2,
    );
    assert(zero == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    assert(negative == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    (zero, negative)
}

fn exec_witness_serverless_overflow_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
{
    proof! {
        reveal(decision::checked_excess_spec);
        reveal(decision::checked_savings_spec);
    }
    let result = decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ServerlessCluster,
            observed_utilization: Some(i128::MAX),
            lookback_hours: Some(720),
            configured_capacity: Some(i128::MAX),
            protected_duty: false,
            deployed_resource_digest: Some(WITNESS_DIGEST),
        },
        SavingsRate::unbound(Some(1_000)),
        2,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
    result
}

fn exec_witness_savings_overflow_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
{
    proof! {
        reveal(decision::checked_excess_spec);
        reveal(decision::checked_savings_spec);
    }
    let result = decision::classify(
        CheckId::ProvisionedIopsHeadroom,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ProvisionedInstance,
            observed_utilization: Some(1),
            lookback_hours: Some(720),
            configured_capacity: Some(i128::MAX),
            protected_duty: false,
            deployed_resource_digest: Some(WITNESS_DIGEST),
        },
        SavingsRate::unbound(Some(2)),
        2,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
    result
}

pub open spec fn consumer_policy_lookback_spec(check: CheckId) -> i128 {
    match check {
        CheckId::OversizedServerlessMinimum => decision::SERVERLESS_POLICY_RULE.lookback_hours,
        CheckId::ProvisionedIopsHeadroom => decision::PROVISIONED_IOPS_POLICY_RULE.lookback_hours,
    }
}

pub open spec fn consumer_policy_classify_spec(
    check: CheckId,
    evidence: WorkloadEvidence,
    rate: SavingsRate,
) -> Classification {
    decision::policy_classify_spec(check, evidence, rate)
}

pub open spec fn consumer_boundary_lookback_error_spec(
    check: CheckId,
    lookback_hours: Option<i128>,
) -> Option<NotAssessedReason> {
    decision::lookback_error_spec(lookback_hours, consumer_policy_lookback_spec(check))
}

pub open spec fn consumer_public_classify_spec(
    check: CheckId,
    evidence: WorkloadEvidence,
    rate: SavingsRate,
    threshold: i128,
    aws_source_bound: bool,
    dependency_scope_bound: bool,
    observation_bound: bool,
) -> Classification {
    consumer_boundary_classify_spec(
        check,
        evidence,
        rate,
        threshold,
        aws_source_bound,
        dependency_scope_bound,
        observation_bound,
    )
}

pub open spec fn consumer_public_savings_spec(
    check: CheckId,
    evidence: WorkloadEvidence,
    rate: SavingsRate,
    threshold: i128,
    aws_source_bound: bool,
    dependency_scope_bound: bool,
    observation_bound: bool,
) -> i128 {
    consumer_boundary_savings_spec(
        consumer_public_classify_spec(
            check,
            evidence,
            rate,
            threshold,
            aws_source_bound,
            dependency_scope_bound,
            observation_bound,
        ),
    )
}

proof fn consumer_public_lookback_gate_matches_production_witnesses()
    ensures
        consumer_public_classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_serverless_evidence(WITNESS_DIGEST),
            consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
            decision::SERVERLESS_POLICY_RULE.threshold,
            true,
            true,
            true,
        ) == (Classification::Priced { excess_units: 56, monthly_savings: 40_320_000 }),
        consumer_public_savings_spec(
            CheckId::OversizedServerlessMinimum,
            witness_serverless_evidence(WITNESS_DIGEST),
            consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
            decision::SERVERLESS_POLICY_RULE.threshold,
            true,
            true,
            true,
        ) == 40_320_000,
        consumer_public_classify_spec(
            CheckId::OversizedServerlessMinimum,
            WorkloadEvidence {
                workload_kind: WorkloadKind::ServerlessCluster,
                observed_utilization: some_units(4),
                lookback_hours: some_units(1),
                configured_capacity: some_units(64),
                protected_duty: false,
                deployed_resource_digest: Some(WITNESS_DIGEST),
            },
            consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
            decision::SERVERLESS_POLICY_RULE.threshold,
            true,
            true,
            true,
        ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        consumer_public_savings_spec(
            CheckId::OversizedServerlessMinimum,
            WorkloadEvidence {
                workload_kind: WorkloadKind::ServerlessCluster,
                observed_utilization: some_units(4),
                lookback_hours: some_units(1),
                configured_capacity: some_units(64),
                protected_duty: false,
                deployed_resource_digest: Some(WITNESS_DIGEST),
            },
            consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
            decision::SERVERLESS_POLICY_RULE.threshold,
            true,
            true,
            true,
        ) == 0,
        consumer_public_classify_spec(
            CheckId::ProvisionedIopsHeadroom,
            witness_iops_evidence(WITNESS_DIGEST),
            consumer_scaled_rate(CheckId::ProvisionedIopsHeadroom, witness_scaled_rate()),
            decision::PROVISIONED_IOPS_POLICY_RULE.threshold,
            true,
            true,
            true,
        ) == (Classification::Priced { excess_units: 56, monthly_savings: 56_000 }),
        consumer_public_savings_spec(
            CheckId::ProvisionedIopsHeadroom,
            witness_iops_evidence(WITNESS_DIGEST),
            consumer_scaled_rate(CheckId::ProvisionedIopsHeadroom, witness_scaled_rate()),
            decision::PROVISIONED_IOPS_POLICY_RULE.threshold,
            true,
            true,
            true,
        ) == 56_000,
        consumer_public_classify_spec(
            CheckId::ProvisionedIopsHeadroom,
            WorkloadEvidence {
                workload_kind: WorkloadKind::ProvisionedInstance,
                observed_utilization: some_units(4),
                lookback_hours: some_units(1),
                configured_capacity: some_units(64),
                protected_duty: false,
                deployed_resource_digest: Some(WITNESS_DIGEST),
            },
            consumer_scaled_rate(CheckId::ProvisionedIopsHeadroom, witness_scaled_rate()),
            decision::PROVISIONED_IOPS_POLICY_RULE.threshold,
            true,
            true,
            true,
        ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        consumer_public_savings_spec(
            CheckId::ProvisionedIopsHeadroom,
            WorkloadEvidence {
                workload_kind: WorkloadKind::ProvisionedInstance,
                observed_utilization: some_units(4),
                lookback_hours: some_units(1),
                configured_capacity: some_units(64),
                protected_duty: false,
                deployed_resource_digest: Some(WITNESS_DIGEST),
            },
            consumer_scaled_rate(CheckId::ProvisionedIopsHeadroom, witness_scaled_rate()),
            decision::PROVISIONED_IOPS_POLICY_RULE.threshold,
            true,
            true,
            true,
        ) == 0,
        consumer_public_classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_no_lookback_evidence(WITNESS_DIGEST),
            consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
            decision::SERVERLESS_POLICY_RULE.threshold,
            true,
            true,
            true,
        ) == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
        consumer_public_savings_spec(
            CheckId::OversizedServerlessMinimum,
            witness_no_lookback_evidence(WITNESS_DIGEST),
            consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
            decision::SERVERLESS_POLICY_RULE.threshold,
            true,
            true,
            true,
        ) == 0,
{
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
        match consumer_boundary_lookback_error_spec(check, evidence.lookback_hours) {
            Some(reason) => Classification::NotAssessed(reason),
            None => decision::policy_classify_spec(check, evidence, rate),
        }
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

exec fn stale_observation_is_rejected_and_matching_observation_recovers() -> (result: bool)
    ensures
        result,
        consumer_observation_classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_serverless_evidence(WITNESS_DIGEST),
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
                witness_serverless_evidence(WITNESS_DIGEST),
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
            witness_serverless_evidence(WITNESS_DIGEST),
            consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
            2,
            Some(7),
            Some(7),
            Some(12),
            Some(12),
        ) == (Classification::Priced { excess_units: 56, monthly_savings: 40_320_000 }),
        consumer_observation_classify_spec(
            CheckId::ProvisionedIopsHeadroom,
            witness_iops_evidence(WITNESS_DIGEST),
            consumer_scaled_rate(CheckId::ProvisionedIopsHeadroom, witness_scaled_rate()),
            2,
            Some(7),
            Some(7),
            Some(13),
            Some(12),
        ) == Classification::NotAssessed(NotAssessedReason::StaleObservationBinding),
        consumer_observation_classify_spec(
            CheckId::ProvisionedIopsHeadroom,
            witness_iops_evidence(WITNESS_DIGEST),
            consumer_scaled_rate(CheckId::ProvisionedIopsHeadroom, witness_scaled_rate()),
            2,
            Some(7),
            Some(7),
            Some(12),
            Some(12),
        ) == (Classification::Priced { excess_units: 56, monthly_savings: 56_000 }),
{
    let stale_serverless = decision::observation_binding_error(
        WITNESS_DIGEST,
        Some(WITNESS_DIGEST),
        8,
        7,
        Some(8),
    );
    assert(stale_serverless == Some(NotAssessedReason::StaleObservationBinding));
    let valid_serverless = decision::observation_binding_error(
        WITNESS_DIGEST,
        Some(WITNESS_DIGEST),
        7,
        7,
        Some(7),
    );
    assert(valid_serverless == None);
    let serverless = exec_witness_serverless_priced();
    assert(serverless == (Classification::Priced {
        excess_units: 56,
        monthly_savings: 40_320_000,
    }));
    let stale_iops = decision::observation_binding_error(
        WITNESS_DIGEST,
        Some(WITNESS_DIGEST),
        7,
        7,
        Some(13),
    );
    assert(stale_iops == Some(NotAssessedReason::StaleObservationBinding));
    let valid_iops = decision::observation_binding_error(
        WITNESS_DIGEST,
        Some(WITNESS_DIGEST),
        7,
        7,
        Some(7),
    );
    assert(valid_iops == None);
    let iops = exec_witness_iops_priced();
    assert(iops == (Classification::Priced { excess_units: 56, monthly_savings: 56_000 }));
    true
}

pub open spec fn consumer_boundary_savings_spec(classification: Classification) -> i128 {
    match classification {
        Classification::Priced { monthly_savings, .. } => monthly_savings,
        _ => 0,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
exec fn exec_consumer_quote_conversion_and_unrepresentable_serverless_probe() -> (result: bool)
    ensures
        result,
{
    let scaled_rate = 10_000_000;
    let serverless = exec_consumer_unit_price(CheckId::OversizedServerlessMinimum, scaled_rate);
    let result = serverless == Some(720_000);
    assert(result);
    let iops = exec_consumer_unit_price(CheckId::ProvisionedIopsHeadroom, scaled_rate);
    let iops_result = iops == Some(1_000);
    assert(iops_result);
    let unrepresentable = exec_consumer_unit_price(CheckId::OversizedServerlessMinimum, 1);
    let unrepresentable_result = unrepresentable == None;
    assert(unrepresentable_result);
    true
}

fn exec_witness_stale_observation_is_not_priced() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::StaleObservationBinding),
        consumer_boundary_savings_spec(result) == 0,
        decision::classify_with_observation_spec(
            CheckId::OversizedServerlessMinimum,
            witness_serverless_evidence(WITNESS_DIGEST),
            witness_resolved_rate(),
            WITNESS_DIGEST,
            Some(WITNESS_OTHER_DIGEST),
            604_800_000,
            604_800_000,
            Some(604_800_000),
            Some(0),
            Some(604_800_000),
            Some(decision::ObservationAggregation::Average),
        ) == Classification::NotAssessed(NotAssessedReason::StaleObservationBinding),
        decision::classify_with_observation_spec(
            CheckId::OversizedServerlessMinimum,
            witness_serverless_evidence(WITNESS_DIGEST),
            witness_resolved_rate(),
            WITNESS_DIGEST,
            Some(WITNESS_DIGEST),
            604_800_000,
            604_800_000,
            Some(604_800_000),
            Some(0),
            Some(604_800_000),
            Some(decision::ObservationAggregation::Average),
        ) == (Classification::Priced { excess_units: 56, monthly_savings: 40_320_000 }),
{
    let evidence = exec_witness_serverless_evidence(WITNESS_DIGEST);
    let rate = SavingsRate::unbound(Some(720_000));
    let binding = decision::ObservationBinding {
        expected_reference: WITNESS_DIGEST,
        evidence_reference: Some(WITNESS_OTHER_DIGEST),
        provenance_observed_at_ms: 604_800_000,
        envelope_observed_at_ms: 604_800_000,
        evidence_observed_at_ms: Some(604_800_000),
        start_ms: Some(0),
        end_ms: Some(604_800_000),
        aggregation: Some(decision::ObservationAggregation::Average),
    };
    let result = decision::classify_with_observation(
        CheckId::OversizedServerlessMinimum,
        evidence,
        rate,
        binding,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::StaleObservationBinding));
    assert(consumer_boundary_savings_spec(result) == 0);
    assert(decision::classify_with_observation_spec(
        CheckId::OversizedServerlessMinimum,
        evidence,
        rate,
        WITNESS_DIGEST,
        Some(WITNESS_OTHER_DIGEST),
        604_800_000,
        604_800_000,
        Some(604_800_000),
        Some(0),
        Some(604_800_000),
        Some(decision::ObservationAggregation::Average),
    ) == result);
    let binding = decision::ObservationBinding {
        expected_reference: WITNESS_DIGEST,
        evidence_reference: Some(WITNESS_DIGEST),
        provenance_observed_at_ms: 604_800_000,
        envelope_observed_at_ms: 604_800_000,
        evidence_observed_at_ms: Some(604_800_000),
        start_ms: Some(0),
        end_ms: Some(604_800_000),
        aggregation: Some(decision::ObservationAggregation::Average),
    };
    let recovered = decision::classify_with_observation(
        CheckId::OversizedServerlessMinimum,
        evidence,
        rate,
        binding,
    );
    assert(recovered == (Classification::Priced { excess_units: 56, monthly_savings: 40_320_000 }));
    result
}

proof fn consumer_boundary_rejects_stale_evidence_and_recovers_for_both_checks()
    ensures
        consumer_boundary_classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_serverless_evidence(WITNESS_DIGEST),
            consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
            2,
            true,
            true,
            true,
        ) == (Classification::Priced { excess_units: 56, monthly_savings: 40_320_000 }),
        consumer_boundary_classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_serverless_evidence(WITNESS_DIGEST),
            consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
            2,
            false,
            true,
            true,
        ) == Classification::NotAssessed(NotAssessedReason::MissingAwsSource),
        consumer_boundary_classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_serverless_evidence(WITNESS_DIGEST),
            consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
            2,
            true,
            false,
            true,
        ) == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        consumer_boundary_classify_spec(
            CheckId::OversizedServerlessMinimum,
            witness_serverless_evidence(WITNESS_DIGEST),
            consumer_scaled_rate(CheckId::OversizedServerlessMinimum, witness_scaled_rate()),
            2,
            true,
            true,
            false,
        ) == Classification::NotAssessed(NotAssessedReason::MissingObservationBinding),
        consumer_boundary_classify_spec(
            CheckId::ProvisionedIopsHeadroom,
            witness_iops_evidence(WITNESS_DIGEST),
            consumer_scaled_rate(CheckId::ProvisionedIopsHeadroom, witness_scaled_rate()),
            2,
            true,
            true,
            true,
        ) == (Classification::Priced { excess_units: 56, monthly_savings: 56_000 }),
        consumer_boundary_classify_spec(
            CheckId::ProvisionedIopsHeadroom,
            witness_iops_evidence(WITNESS_DIGEST),
            consumer_scaled_rate(CheckId::ProvisionedIopsHeadroom, witness_scaled_rate()),
            2,
            false,
            true,
            true,
        ) == Classification::NotAssessed(NotAssessedReason::MissingAwsSource),
        consumer_boundary_classify_spec(
            CheckId::ProvisionedIopsHeadroom,
            witness_iops_evidence(WITNESS_DIGEST),
            consumer_scaled_rate(CheckId::ProvisionedIopsHeadroom, witness_scaled_rate()),
            2,
            true,
            false,
            true,
        ) == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        consumer_boundary_classify_spec(
            CheckId::ProvisionedIopsHeadroom,
            witness_iops_evidence(WITNESS_DIGEST),
            consumer_scaled_rate(CheckId::ProvisionedIopsHeadroom, witness_scaled_rate()),
            2,
            true,
            true,
            false,
        ) == Classification::NotAssessed(NotAssessedReason::MissingObservationBinding),
        consumer_boundary_savings_spec(
            consumer_boundary_classify_spec(
                CheckId::OversizedServerlessMinimum,
                witness_serverless_evidence(WITNESS_DIGEST),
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
                witness_iops_evidence(WITNESS_DIGEST),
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
    let result = decision::classify(
        CheckId::OversizedServerlessMinimum,
        WorkloadEvidence {
            workload_kind: WorkloadKind::ProvisionedInstance,
            observed_utilization: Some(2),
            lookback_hours: Some(720),
            configured_capacity: Some(8),
            protected_duty: false,
            deployed_resource_digest: Some(WITNESS_DIGEST),
        },
        SavingsRate::unbound(Some(1_500_000)),
        2,
    );
    assert(result == Classification::NotEligible);
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
pub fn rds_production_policy_witnesses() {
    let serverless = exec_witness_serverless_priced();
    assert(serverless == (Classification::Priced {
        excess_units: 56,
        monthly_savings: 40_320_000i128,
    }));
    let iops = exec_witness_iops_priced();
    assert(iops == (Classification::Priced { excess_units: 56, monthly_savings: 56_000i128 }));
    let adverse = exec_witness_serverless_observed_exceeds_capacity();
    assert(adverse == (Classification::BelowThreshold { headroom_units: -6i128 }));
    let stale = exec_witness_stale_observation_is_not_priced();
    assert(stale == Classification::NotAssessed(NotAssessedReason::StaleObservationBinding));
}

}
