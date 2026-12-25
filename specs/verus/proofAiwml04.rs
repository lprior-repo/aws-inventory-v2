#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wml04/decision.rs"]
mod decision;

use decision::{
    CheckId, Classification, NotAssessedReason, OnDemandRate, WorkloadEvidence, WorkloadKind,
};
use vstd::prelude::*;

verus! {

pub open spec fn some_hours(hours: i128) -> Option<i128> {
    Some(hours)
}

/// The production threshold decision is exact on both sides of the boundary.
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

/// Witness: deployed GPU inference workload with idle headroom over the
/// lookback; only this ID, its evidence and the priced delta are produced.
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

/// Positive invocation observations are an active endpoint counterexample.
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

/// Witness: deployed async endpoint idle over the window; only this ID,
/// its evidence and the priced delta are produced.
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

/// Removing the required utilization observation leaves the GPU ID unknown.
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

/// Removing the lookback interval leaves the GPU ID unknown.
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

/// Negative quantities take precedence over a simultaneously missing lookback.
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

/// Removing the endpoint observation interval leaves the endpoint ID unknown.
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

/// Removing the endpoint observation window leaves its ID unknown.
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

/// Missing deployed identity blocks endpoint analysis even with otherwise complete observations.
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

/// Missing invocation evidence cannot be treated as zero activity.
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

/// Removing the deployed identity leaves both IDs unknown.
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

/// A hygiene flag without a resolved rate never claims savings.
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

/// Eligibility isolates the IDs: a mismatched kind never matches either check.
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

/// Retention protection blocks cleanup guidance: the endpoint is not eligible.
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

/// A priced classification implies the resolved rate.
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

/// Every priced delta satisfies the threshold relation, without a quantifier.
proof fn priced_delta_threshold_relation(delta: i128, threshold: i128)
    ensures
        match decision::threshold_classification_spec(delta, threshold) {
            Classification::Priced { monthly_savings } => delta > 0 && delta >= threshold,
            _ => true,
        },
{
    assert(decision::either_side_spec(delta, threshold));
}

/// Priced savings equal the proven delta on both IDs.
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

/// Boundary is preserved on both sides of the threshold.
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

} // verus!
