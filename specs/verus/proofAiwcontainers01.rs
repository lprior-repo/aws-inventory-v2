#![feature(proc_macro_hygiene)]
use std::io::Write as _;
use vstd::prelude::*;
#[path = "../../crates/assessment/src/waste/wcontainers01/flux_core.rs"]
mod wcontainers01;

use wcontainers01::*;

verus! {

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.subject_kind == Some(SubjectKind::EksNodeGroup),
    result.provenance == Some(EvidenceProvenance::CompletePodPlacementHistory),
    result.desired_nodes == Some(nodes),
    result.max_non_system_pods_in_window == Some(non_system_pods),
    result.system_and_managed_pods_ignored,
    result.requested_cpu_millicores.is_none(),
    result.p95_cpu_millicores.is_none(),
    result.lookback_hours == lookback_hours,
    result.coverage_complete,
    result.cpu_headroom_excluded == false,
    result.cleanup_blocked == blocked,
))]
fn node_group_ev(
    nodes: i128,
    non_system_pods: i128,
    blocked: bool,
    lookback_hours: Option<i128>,
) -> ContainersEvidence {
    ContainersEvidence {
        subject_kind: Some(SubjectKind::EksNodeGroup),
        provenance: Some(EvidenceProvenance::CompletePodPlacementHistory),
        desired_nodes: Some(nodes),
        max_non_system_pods_in_window: Some(non_system_pods),
        system_and_managed_pods_ignored: true,
        requested_cpu_millicores: None,
        p95_cpu_millicores: None,
        cpu_headroom_excluded: false,
        lookback_hours,
        coverage_complete: true,
        cleanup_blocked: blocked,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.subject_kind == Some(SubjectKind::KubernetesPod),
    result.provenance == Some(EvidenceProvenance::CompletePodCpuTelemetry30d),
    result.desired_nodes.is_none(),
    result.max_non_system_pods_in_window.is_none(),
    result.requested_cpu_millicores == Some(requested_cpu_millicores),
    result.p95_cpu_millicores == Some(p95_cpu_millicores),
    result.lookback_hours == Some(720i128),
    result.coverage_complete,
    result.cpu_headroom_excluded == false,
    result.cleanup_blocked == blocked,
))]
fn pod_ev(
    requested_cpu_millicores: i128,
    p95_cpu_millicores: i128,
    blocked: bool,
) -> ContainersEvidence {
    ContainersEvidence {
        subject_kind: Some(SubjectKind::KubernetesPod),
        provenance: Some(EvidenceProvenance::CompletePodCpuTelemetry30d),
        desired_nodes: None,
        max_non_system_pods_in_window: None,
        system_and_managed_pods_ignored: false,
        requested_cpu_millicores: Some(requested_cpu_millicores),
        p95_cpu_millicores: Some(p95_cpu_millicores),
        cpu_headroom_excluded: false,
        lookback_hours: Some(720),
        coverage_complete: true,
        cleanup_blocked: blocked,
    }
}

exec fn witness_threshold_classification_boundary() {
    let idle = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 0, false, Some(720)), 0);
    assert(idle == Classification::HygieneFinding);
    let low_cpu = classify(CheckId::LowRequestedCpu, pod_ev(5000, 1000, false), 0);
    assert(low_cpu == Classification::HygieneFinding);
}

exec fn witness_zero_non_system_pods() {
    let idle = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 0, false, Some(720)), 0);
    assert(idle == Classification::HygieneFinding);
    let active = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 1, false, Some(720)), 0);
    assert(active == Classification::NoWaste);
}

exec fn witness_low_cpu_boundary() {
    let at = classify(CheckId::LowRequestedCpu, pod_ev(5000, 1000, false), 0);
    assert(at == Classification::HygieneFinding);
    let near = classify(CheckId::LowRequestedCpu, pod_ev(5000, 1005, false), 0);
    assert(near == Classification::NoWaste);
}

exec fn witness_subject_isolation() {
    let idle = classify(CheckId::LowRequestedCpu, node_group_ev(3, 0, false, Some(720)), 0);
    assert(idle == Classification::NotEligible);
    let low_cpu = classify(CheckId::IdleEksNodeGroup, pod_ev(4000, 800, false), 0);
    assert(low_cpu == Classification::NotEligible);
}

exec fn witness_active_counterexamples() {
    let idle = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 1, false, Some(720)), 0);
    assert(idle == Classification::NoWaste);
    let low_cpu = classify(CheckId::LowRequestedCpu, pod_ev(1000, 201, false), 0);
    assert(low_cpu == Classification::NoWaste);
    let higher_than_request = classify(CheckId::LowRequestedCpu, pod_ev(500, 501, false), 0);
    assert(higher_than_request == Classification::NoWaste);
    let zero_requested = classify(CheckId::LowRequestedCpu, pod_ev(0, 0, false), 0);
    assert(zero_requested == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

exec fn witness_missing_lookback() {
    let result = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 2, false, None), 300);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingLookback));
    let mut pod_evidence = pod_ev(4000, 800, false);
    pod_evidence.lookback_hours = None;
    let low_cpu = classify(CheckId::LowRequestedCpu, pod_evidence, 3000);
    assert(low_cpu == Classification::NotAssessed(NotAssessedReason::MissingLookback));
}

exec fn witness_missing_dependency_scope() {
    let mut idle_ev = node_group_ev(3, 2, false, Some(720));
    idle_ev.subject_kind = None;
    let idle = classify(CheckId::IdleEksNodeGroup, idle_ev, 300);
    assert(idle == Classification::NotAssessed(NotAssessedReason::MissingSubjectKind));

    let mut pod_evidence = pod_ev(4000, 800, false);
    pod_evidence.subject_kind = None;
    let low_cpu = classify(CheckId::LowRequestedCpu, pod_evidence, 3000);
    assert(low_cpu == Classification::NotAssessed(NotAssessedReason::MissingSubjectKind));
}

exec fn witness_missing_required_measurement() {
    let mut idle_ev = node_group_ev(3, 0, false, Some(720));
    idle_ev.max_non_system_pods_in_window = None;
    let idle = classify(CheckId::IdleEksNodeGroup, idle_ev, 0);
    assert(idle == Classification::NotAssessed(NotAssessedReason::MissingPodPlacement));

    let mut partial_idle = node_group_ev(3, 0, false, Some(720));
    partial_idle.coverage_complete = false;
    let partial_idle_result = classify(CheckId::IdleEksNodeGroup, partial_idle, 0);
    assert(partial_idle_result == Classification::NotAssessed(NotAssessedReason::MissingPodPlacement));

    let mut pod_evidence = pod_ev(4000, 800, false);
    pod_evidence.requested_cpu_millicores = None;
    let low_cpu = classify(CheckId::LowRequestedCpu, pod_evidence, 0);
    assert(low_cpu == Classification::NotAssessed(NotAssessedReason::MissingRequestedCpu));

    let mut pod_evidence = pod_ev(4000, 800, false);
    pod_evidence.p95_cpu_millicores = None;
    let low_cpu = classify(CheckId::LowRequestedCpu, pod_evidence, 0);
    assert(low_cpu == Classification::NotAssessed(NotAssessedReason::MissingObservedCpu));

    let mut partial_cpu = pod_ev(4000, 800, false);
    partial_cpu.coverage_complete = false;
    let partial_cpu_result = classify(CheckId::LowRequestedCpu, partial_cpu, 0);
    assert(partial_cpu_result == Classification::NotAssessed(NotAssessedReason::MissingObservedCpu));
}

exec fn witness_protection_blocks_price() {
    let result = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 0, true, Some(720)), 300);
    assert(result == Classification::Protected);
    let low_cpu = classify(CheckId::LowRequestedCpu, pod_ev(4000, 800, true), 3000);
    assert(low_cpu == Classification::Protected);
}

exec fn witness_threshold_boundaries() {
    let idle_at = classify(CheckId::IdleEksNodeGroup, node_group_ev(3, 0, false, Some(720)), 0);
    assert(idle_at == Classification::HygieneFinding);
    let cpu_at = classify(CheckId::LowRequestedCpu, pod_ev(5000, 1000, false), 0);
    assert(cpu_at == Classification::HygieneFinding);
}

exec fn witness_invalid_adjacent_values() {
    let low_lookback = classify(
        CheckId::IdleEksNodeGroup,
        node_group_ev(3, 2, false, Some(0)),
        300,
    );
    assert(low_lookback == Classification::NotAssessed(NotAssessedReason::MissingLookback));
    let high_lookback = classify(
        CheckId::IdleEksNodeGroup,
        node_group_ev(3, 2, false, Some(745)),
        300,
    );
    assert(high_lookback == Classification::NotAssessed(NotAssessedReason::MissingLookback));
    let negative_utilization = classify(
        CheckId::IdleEksNodeGroup,
        node_group_ev(3, -1, false, Some(720)),
        0,
    );
    assert(negative_utilization == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    let above_request = classify(
        CheckId::LowRequestedCpu,
        pod_ev(4000, 4_001, false),
        0,
    );
    assert(above_request == Classification::NoWaste);
    let negative_cpu_utilization = classify(CheckId::LowRequestedCpu, pod_ev(2, -1, false), 1);
    assert(negative_cpu_utilization == Classification::NotAssessed(
        NotAssessedReason::InvalidQuantity,
    ));
}


}
fn main() {
    witness_threshold_classification_boundary();
    witness_zero_non_system_pods();
    witness_low_cpu_boundary();
    witness_subject_isolation();
    witness_active_counterexamples();
    witness_missing_lookback();
    witness_missing_dependency_scope();
    witness_missing_required_measurement();
    witness_protection_blocks_price();
    witness_threshold_boundaries();
    witness_invalid_adjacent_values();
    if let Err(error) = writeln!(
        std::io::stdout().lock(),
        "all containers01 Verus witnesses verified"
    ) {
        panic!("failed printing to stdout: {error}");
    }
}
