#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wml04/decision.rs"]
mod decision;
#[path = "../../crates/assessment/src/waste/hourly.rs"]
mod hourly;
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;

use decision::{
    CheckId, Classification, NotAssessedReason, OnDemandRate, WorkloadEvidence, WorkloadKind,
};
use vstd::prelude::*;

verus! {

pub open spec fn some_hours(hours: i128) -> Option<i128> {
    Some(hours)
}

proof fn threshold_boundary_exact(delta: i128, threshold: i128)
    ensures
        match decision::threshold_classification_spec(delta, threshold) {
            Classification::Priced { monthly_savings } => {
                monthly_savings == delta && delta > 0 && delta >= threshold
            },
            Classification::BelowThreshold { delta: d } => {
                d == delta && (delta <= 0 || delta < threshold)
            },
            _ => false,
        },
{
    assert(decision::either_side_spec(delta, threshold));
}

proof fn witness_gpu_headroom_priced(e: WorkloadEvidence, rate: OnDemandRate, threshold: i128)
    requires
        decision::quantities_valid_spec(e),
        e.workload_kind == WorkloadKind::GpuInference,
        rate.usd_scaled_per_hour == Some(10_000_000i128),
        threshold == 500,
        e.observed_invocations == some_hours(500),
        e.lookback_hours == some_hours(744),
        e.gpu_utilization_observed,
        e.peak_gpu_utilization_percent == some_hours(30),
        e.min_gpu_utilization_percent == some_hours(0),
        e.instance_type_digest.is_some(),
        e.deployed_resource_digest.is_some(),
    ensures
        match decision::classify_spec(CheckId::GpuInferenceHeadroom, e, rate, threshold) {
            Classification::Priced { monthly_savings } => {
                monthly_savings > 0 && monthly_savings >= threshold && monthly_savings == (30 - 0)
                    * 744 / 100 * 10_000_000 / 10_000
            },
            _ => false,
        },
{
    reveal(decision::checked_idle_hours_spec);
    reveal(decision::checked_rate_delta_spec);
    assert(decision::quantities_valid_spec(e));
    assert(decision::classify_gpu_spec(e, 10_000_000, threshold) == (Classification::Priced {
        monthly_savings: 223_000,
    }));
}

proof fn witness_active_endpoint_not_eligible(e: WorkloadEvidence, rate: OnDemandRate)
    requires
        decision::quantities_valid_spec(e),
        e.workload_kind == WorkloadKind::AsyncEndpoint,
        rate.usd_scaled_per_hour == Some(10_000_000i128),
        e.endpoint_invocations_observed,
        e.observed_invocations == some_hours(1),
        e.endpoint_hours == some_hours(20),
        e.lookback_hours == some_hours(744),
        e.deployed_resource_digest.is_some(),
    ensures
        decision::classify_spec(CheckId::IdleAsyncEndpoint, e, rate, 500)
            == Classification::NotEligible,
{
    let result = decision::classify_spec(CheckId::IdleAsyncEndpoint, e, rate, 500);
    assert(decision::quantities_valid_spec(e));
    assert(result == Classification::NotEligible);
}

proof fn witness_async_endpoint_priced(e: WorkloadEvidence, rate: OnDemandRate, threshold: i128)
    requires
        decision::quantities_valid_spec(e),
        e.workload_kind == WorkloadKind::AsyncEndpoint,
        rate.usd_scaled_per_hour == Some(10_000_000i128),
        threshold == 500,
        e.endpoint_invocations_observed,
        e.observed_invocations == some_hours(0),
        e.retention_protection == false,
        e.endpoint_hours == some_hours(600),
        e.lookback_hours == some_hours(744),
        e.deployed_resource_digest.is_some(),
    ensures
        match decision::classify_spec(CheckId::IdleAsyncEndpoint, e, rate, threshold) {
            Classification::Priced { monthly_savings } => {
                monthly_savings > 0 && monthly_savings >= threshold && monthly_savings == 600
                    * 10_000_000 / 10_000
            },
            _ => false,
        },
{
    reveal(decision::checked_rate_delta_spec);
    assert(decision::quantities_valid_spec(e));
    assert(decision::classify_endpoint_spec(e, 10_000_000, threshold) == (Classification::Priced {
        monthly_savings: 600_000,
    }));
}

proof fn witness_gpu_missing_observation_not_assessed(e: WorkloadEvidence, rate: OnDemandRate)
    requires
        decision::quantities_valid_spec(e),
        e.workload_kind == WorkloadKind::GpuInference,
        rate.usd_scaled_per_hour == Some(10_000_000i128),
        e.observed_invocations.is_some(),
        e.lookback_hours.is_some(),
        !e.gpu_utilization_observed,
        e.instance_type_digest.is_some(),
        e.deployed_resource_digest.is_some(),
    ensures
        decision::classify_spec(CheckId::GpuInferenceHeadroom, e, rate, 500) == (
        Classification::NotAssessed(NotAssessedReason::MissingGpuUtilization)),
{
    let result = decision::classify_spec(CheckId::GpuInferenceHeadroom, e, rate, 500);
    assert(decision::quantities_valid_spec(e));
    assert(result == (Classification::NotAssessed(NotAssessedReason::MissingGpuUtilization)));
}

proof fn witness_gpu_missing_lookback_not_assessed(e: WorkloadEvidence, rate: OnDemandRate)
    requires
        decision::quantities_valid_spec(e),
        e.workload_kind == WorkloadKind::GpuInference,
        rate.usd_scaled_per_hour == Some(10_000_000i128),
        e.observed_invocations.is_some(),
        e.lookback_hours.is_none(),
        e.gpu_utilization_observed,
        e.peak_gpu_utilization_percent.is_some(),
        e.min_gpu_utilization_percent.is_some(),
        e.instance_type_digest.is_some(),
        e.deployed_resource_digest.is_some(),
    ensures
        decision::classify_spec(CheckId::GpuInferenceHeadroom, e, rate, 500) == (
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)),
{
    let result = decision::classify_spec(CheckId::GpuInferenceHeadroom, e, rate, 500);
    assert(decision::quantities_valid_spec(e));
    assert(result == (Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)));
}

proof fn witness_negative_invocation_precedes_missing_lookback(
    e: WorkloadEvidence,
    rate: OnDemandRate,
)
    requires
        e.workload_kind == WorkloadKind::GpuInference,
        rate.usd_scaled_per_hour == Some(10_000_000i128),
        e.observed_invocations == some_hours(-1i128),
        e.lookback_hours.is_none(),
        e.deployed_resource_digest.is_some(),
    ensures
        decision::classify_spec(CheckId::GpuInferenceHeadroom, e, rate, 500)
            == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    let result = decision::classify_spec(CheckId::GpuInferenceHeadroom, e, rate, 500);
    assert(!decision::quantities_valid_spec(e));
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

proof fn witness_endpoint_missing_hours_not_assessed(e: WorkloadEvidence, rate: OnDemandRate)
    requires
        e.workload_kind == WorkloadKind::AsyncEndpoint,
        rate.usd_scaled_per_hour == Some(10_000_000i128),
        e.endpoint_invocations_observed,
        e.observed_invocations == some_hours(0),
        e.retention_protection == false,
        e.endpoint_hours.is_none(),
        e.lookback_hours.is_some(),
        e.deployed_resource_digest.is_some(),
        decision::quantities_valid_spec(e),
    ensures
        decision::classify_spec(CheckId::IdleAsyncEndpoint, e, rate, 500) == (
        Classification::NotAssessed(NotAssessedReason::MissingEndpointHours)),
{
    let result = decision::classify_spec(CheckId::IdleAsyncEndpoint, e, rate, 500);
    assert(decision::quantities_valid_spec(e));
    assert(result == (Classification::NotAssessed(NotAssessedReason::MissingEndpointHours)));
}

proof fn witness_endpoint_missing_lookback_not_assessed(e: WorkloadEvidence, rate: OnDemandRate)
    requires
        decision::quantities_valid_spec(e),
        e.workload_kind == WorkloadKind::AsyncEndpoint,
        rate.usd_scaled_per_hour == Some(10_000_000i128),
        e.endpoint_invocations_observed,
        e.observed_invocations == some_hours(0),
        e.endpoint_hours == some_hours(20),
        e.lookback_hours.is_none(),
        e.retention_protection == false,
        e.deployed_resource_digest.is_some(),
    ensures
        decision::classify_spec(CheckId::IdleAsyncEndpoint, e, rate, 500)
            == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
{
    let result = decision::classify_spec(CheckId::IdleAsyncEndpoint, e, rate, 500);
    assert(decision::quantities_valid_spec(e));
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours));
}

proof fn witness_endpoint_missing_deployed_identity_not_assessed(
    e: WorkloadEvidence,
    rate: OnDemandRate,
)
    requires
        e.workload_kind == WorkloadKind::AsyncEndpoint,
        rate.usd_scaled_per_hour == Some(10_000_000i128),
        e.endpoint_invocations_observed,
        e.observed_invocations == some_hours(0),
        e.endpoint_hours == some_hours(20),
        e.lookback_hours == some_hours(744),
        e.deployed_resource_digest.is_none(),
    ensures
        decision::classify_spec(CheckId::IdleAsyncEndpoint, e, rate, 500)
            == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
{
    let result = decision::classify_spec(CheckId::IdleAsyncEndpoint, e, rate, 500);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity));
}

proof fn witness_endpoint_missing_invocations_not_assessed(e: WorkloadEvidence, rate: OnDemandRate)
    requires
        decision::quantities_valid_spec(e),
        e.workload_kind == WorkloadKind::AsyncEndpoint,
        rate.usd_scaled_per_hour == Some(10_000_000i128),
        e.endpoint_invocations_observed,
        e.observed_invocations.is_none(),
        e.endpoint_hours == some_hours(20),
        e.lookback_hours == some_hours(744),
        e.instance_type_digest.is_some(),
        e.deployed_resource_digest.is_some(),
    ensures
        decision::classify_spec(CheckId::IdleAsyncEndpoint, e, rate, 500) == (
        Classification::NotAssessed(NotAssessedReason::MissingInvocations)),
{
    let result = decision::classify_spec(CheckId::IdleAsyncEndpoint, e, rate, 500);
    assert(decision::quantities_valid_spec(e));
    assert(result == (Classification::NotAssessed(NotAssessedReason::MissingInvocations)));
}

proof fn witness_missing_deployed_identity_not_assessed(e: WorkloadEvidence, rate: OnDemandRate)
    requires
        rate.usd_scaled_per_hour == Some(10_000_000i128),
        e.deployed_resource_digest.is_none(),
    ensures
        forall|check: CheckId|
            decision::classify_spec(check, e, rate, 500) == (Classification::NotAssessed(
                NotAssessedReason::MissingDeployedIdentity,
            )),
{
    let result = decision::classify_spec(CheckId::GpuInferenceHeadroom, e, rate, 500);
    assert(result == (Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)));
    let endpoint_result = decision::classify_spec(CheckId::IdleAsyncEndpoint, e, rate, 500);
    assert(endpoint_result == (Classification::NotAssessed(
        NotAssessedReason::MissingDeployedIdentity,
    )));
}

proof fn witness_missing_rate_not_assessed(e: WorkloadEvidence)
    requires
        decision::quantities_valid_spec(e),
        e.workload_kind == WorkloadKind::GpuInference,
        e.observed_invocations.is_some(),
        e.lookback_hours.is_some(),
        e.gpu_utilization_observed,
        e.peak_gpu_utilization_percent.is_some(),
        e.min_gpu_utilization_percent.is_some(),
        e.instance_type_digest.is_some(),
        e.deployed_resource_digest.is_some(),
    ensures
        decision::classify_spec(
            CheckId::GpuInferenceHeadroom,
            e,
            decision::unbound_rate_spec(None),
            500,
        ) == (Classification::NotAssessed(NotAssessedReason::MissingOnDemandRate)),
{
    let result = decision::classify_spec(
        CheckId::GpuInferenceHeadroom,
        e,
        decision::unbound_rate_spec(None),
        500,
    );
    assert(decision::quantities_valid_spec(e));
    assert(result == (Classification::NotAssessed(NotAssessedReason::MissingOnDemandRate)));
}

proof fn witness_kind_isolation(e: WorkloadEvidence, rate: OnDemandRate)
    requires
        rate.usd_scaled_per_hour == Some(10_000_000i128),
        e.deployed_resource_digest.is_some(),
        decision::quantities_valid_spec(e),
    ensures
        (e.workload_kind == WorkloadKind::Other) ==> (decision::classify_spec(
            CheckId::GpuInferenceHeadroom,
            e,
            rate,
            500,
        ) == (Classification::NotEligible) && decision::classify_spec(
            CheckId::IdleAsyncEndpoint,
            e,
            rate,
            500,
        ) == (Classification::NotEligible)),
        (e.workload_kind == WorkloadKind::GpuInference) ==> decision::classify_spec(
            CheckId::IdleAsyncEndpoint,
            e,
            rate,
            500,
        ) == (Classification::NotEligible),
        (e.workload_kind == WorkloadKind::AsyncEndpoint) ==> decision::classify_spec(
            CheckId::GpuInferenceHeadroom,
            e,
            rate,
            500,
        ) == (Classification::NotEligible),
{
    if e.workload_kind == WorkloadKind::Other {
        let gpu = decision::classify_spec(CheckId::GpuInferenceHeadroom, e, rate, 500);
        assert(gpu == (Classification::NotEligible));
        let endpoint = decision::classify_spec(CheckId::IdleAsyncEndpoint, e, rate, 500);
        assert(endpoint == (Classification::NotEligible));
    }
    if e.workload_kind == WorkloadKind::GpuInference {
        let endpoint = decision::classify_spec(CheckId::IdleAsyncEndpoint, e, rate, 500);
        assert(endpoint == (Classification::NotEligible));
    }
    if e.workload_kind == WorkloadKind::AsyncEndpoint {
        let gpu = decision::classify_spec(CheckId::GpuInferenceHeadroom, e, rate, 500);
        assert(gpu == (Classification::NotEligible));
    }
}

proof fn witness_retention_protection_blocks_guidance(e: WorkloadEvidence, rate: OnDemandRate)
    requires
        e.workload_kind == WorkloadKind::AsyncEndpoint,
        rate.usd_scaled_per_hour == Some(10_000_000i128),
        e.endpoint_invocations_observed,
        e.observed_invocations == some_hours(0),
        e.retention_protection,
        e.deployed_resource_digest.is_some(),
        decision::quantities_valid_spec(e),
    ensures
        decision::classify_spec(CheckId::IdleAsyncEndpoint, e, rate, 500) == (
        Classification::NotEligible),
{
    let result = decision::classify_spec(CheckId::IdleAsyncEndpoint, e, rate, 500);
    assert(result == (Classification::NotEligible));
}

proof fn priced_implies_resolved_rate(e: WorkloadEvidence, rate: OnDemandRate, threshold: i128)
    requires
        matches!(
            decision::classify_spec(CheckId::GpuInferenceHeadroom, e, rate, threshold),
            Classification::Priced { .. }
        ),
    ensures
        rate.usd_scaled_per_hour.is_some(),
{
    assert(decision::resolved_rate_spec(rate).is_some());
}

proof fn priced_delta_threshold_relation(delta: i128, threshold: i128)
    ensures
        match decision::threshold_classification_spec(delta, threshold) {
            Classification::Priced { monthly_savings } => delta > 0 && delta >= threshold,
            _ => true,
        },
{
    assert(decision::either_side_spec(delta, threshold));
}

proof fn priced_savings_equals_delta(e: WorkloadEvidence, rate: OnDemandRate, threshold: i128)
    requires
        decision::classify_spec(CheckId::GpuInferenceHeadroom, e, rate, threshold) == (
        Classification::Priced { monthly_savings: 223_000 }),
        rate.usd_scaled_per_hour == Some(10_000_000i128),
        threshold == 500,
        e.workload_kind == WorkloadKind::GpuInference,
    ensures
        decision::resolved_rate_spec(rate) == Some(10_000_000i128),
        decision::gpu_delta_spec(223, 1_000) == 223_000,
{
    assert(decision::classify_gpu_spec(e, 10_000_000, threshold) == (Classification::Priced {
        monthly_savings: 223_000,
    }));
    assert(decision::gpu_delta_spec(223, 1_000) == 223_000);
}

proof fn witness_threshold_below(e: WorkloadEvidence, rate: OnDemandRate, threshold: i128)
    requires
        threshold > 0,
        threshold < 1_000_000_000,
    ensures
        match decision::threshold_classification_spec((threshold - 1) as i128, threshold) {
            Classification::BelowThreshold { .. } => true,
            _ => false,
        },
        match decision::threshold_classification_spec(threshold, threshold) {
            Classification::Priced { monthly_savings } => monthly_savings == threshold,
            _ => false,
        },
{
    let below = (threshold - 1) as i128;
    assert(decision::either_side_spec(below, threshold));
    assert(decision::either_side_spec(threshold, threshold));
}

}
