//! Production-linked Flux witnesses for the two container waste policies.
//!
//! These call the exact policy functions. The arithmetic prices are fixtures,
//! not AWS quotes; the production offer capability remains false for both IDs.

#[path = "../../crates/assessment/src/waste/wcontainers01/flux_core.rs"]
mod containers;

#[cfg_attr(flux, flux::sig(fn() -> bool[containers::has_supported_monthly_offer(containers::CheckId::IdleEksNodeGroup)]))]
pub fn idle_node_group_monthly_offer_is_unsupported() -> bool {
    containers::has_supported_monthly_offer(containers::CheckId::IdleEksNodeGroup)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[containers::has_supported_monthly_offer(containers::CheckId::LowRequestedCpu)]))]
pub fn ecs_service_monthly_offer_is_unsupported() -> bool {
    containers::has_supported_monthly_offer(containers::CheckId::LowRequestedCpu)
}

#[cfg_attr(flux, flux::sig(fn() -> Result<i128[2100], containers::NotAssessedReason>[true]))]
pub fn idle_group_fixture_quantity_multiplies_nodes() -> Result<i128, containers::NotAssessedReason>
{
    containers::idle_node_group_savings(3, 700)
}

#[cfg_attr(flux, flux::sig(fn() -> Result<i128[384000000], containers::NotAssessedReason>[true]))]
pub fn ecs_fixture_quantity_uses_remaining_basis_points()
-> Result<i128, containers::NotAssessedReason> {
    containers::low_requested_cpu_savings(512, 2_500, 1_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> containers::Classification[if true { 0 } else { 1 }, 100]))]
pub fn exact_threshold_is_included() -> containers::Classification {
    containers::threshold_classification(100, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> containers::Classification[if false { 0 } else { 1 }, 99]))]
pub fn below_threshold_is_not_priced() -> containers::Classification {
    containers::threshold_classification(99, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> containers::Classification[if false { 0 } else if false { 1 } else { 2 }, 0]))]
pub fn active_ecs_cpu_is_not_a_waste_signal() -> containers::Classification {
    containers::classify(
        containers::CheckId::LowRequestedCpu,
        containers::ContainersEvidence {
            subject_kind: Some(containers::SubjectKind::EcsService),
            provenance: Some(containers::EvidenceProvenance::TaskDefinitionAndCloudWatch),
            price_provenance: Some(containers::PriceProvenance::CpuUnitMonth),
            provisioned_nodes: None,
            node_monthly_cost: None,
            observed_utilization_pct: None,
            requested_cpu_units: Some(512),
            observed_avg_cpu_utilization_bp: Some(10_000),
            cpu_rate_per_cpu_unit_month: Some(1_000_000),
            lookback_hours: Some(24),
            cleanup_blocked: false,
        },
        100,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> containers::Classification[if false { 0 } else if false { 1 } else { 4 }, 0]))]
pub fn missing_lookback_is_not_assessed() -> containers::Classification {
    containers::classify(
        containers::CheckId::IdleEksNodeGroup,
        containers::ContainersEvidence {
            subject_kind: Some(containers::SubjectKind::EksNodeGroup),
            provenance: Some(containers::EvidenceProvenance::CloudWatch),
            price_provenance: Some(containers::PriceProvenance::NodeMonthlyCost),
            provisioned_nodes: Some(3),
            node_monthly_cost: Some(700),
            observed_utilization_pct: Some(2),
            requested_cpu_units: None,
            observed_avg_cpu_utilization_bp: None,
            cpu_rate_per_cpu_unit_month: None,
            lookback_hours: None,
            cleanup_blocked: false,
        },
        100,
    )
}
