#[cfg(flux)]
extern crate flux_core as flux_std_specs;
#[path = "../../crates/assessment/src/waste/wcontainers01/flux_core.rs"]
mod containers;

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn zero_non_system_pods_matches() -> bool {
    containers::idle_node_group_has_no_workload(3, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn one_non_system_pod_is_a_near_miss() -> bool {
    containers::idle_node_group_has_no_workload(3, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn incomplete_pod_placement_is_not_assessed() -> bool {
    containers::classify(
        containers::CheckId::IdleEksNodeGroup,
        containers::ContainersEvidence {
            subject_kind: Some(containers::SubjectKind::EksNodeGroup),
            provenance: Some(containers::EvidenceProvenance::CompletePodPlacementHistory),
            desired_nodes: Some(3),
            max_non_system_pods_in_window: Some(0),
            requested_cpu_millicores: None,
            p95_cpu_millicores: None,
            lookback_hours: Some(720),
            coverage_complete: false,
            cleanup_blocked: false,
        },
        0,
    ) == containers::Classification::NotAssessed(
        containers::NotAssessedReason::MissingPodPlacement,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn cpu_boundary_is_inclusive() -> bool {
    containers::requested_cpu_is_underutilized(500, 100) == Some(true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn cpu_boundary_near_miss_is_rejected() -> bool {
    containers::requested_cpu_is_underutilized(500, 101) == Some(false)
}

#[cfg_attr(flux, flux::sig(fn() -> containers::Classification[2, 0]))]
pub fn active_ecs_cpu_is_not_a_waste_signal() -> containers::Classification {
    containers::classify(
        containers::CheckId::LowRequestedCpu,
        containers::ContainersEvidence {
            subject_kind: Some(containers::SubjectKind::EcsService),
            provenance: Some(containers::EvidenceProvenance::CompleteCpuTelemetry30d),
            desired_nodes: None,
            max_non_system_pods_in_window: None,
            requested_cpu_millicores: Some(512),
            p95_cpu_millicores: Some(512),
            lookback_hours: Some(720),
            coverage_complete: true,
            cleanup_blocked: false,
        },
        100,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> containers::Classification[4, 0]))]
pub fn missing_lookback_is_not_assessed() -> containers::Classification {
    containers::classify(
        containers::CheckId::IdleEksNodeGroup,
        containers::ContainersEvidence {
            subject_kind: Some(containers::SubjectKind::EksNodeGroup),
            provenance: Some(containers::EvidenceProvenance::CompletePodPlacementHistory),
            desired_nodes: Some(3),
            max_non_system_pods_in_window: Some(2),
            requested_cpu_millicores: None,
            p95_cpu_millicores: None,
            coverage_complete: true,
            lookback_hours: None,
            cleanup_blocked: false,
        },
        100,
    )
}
