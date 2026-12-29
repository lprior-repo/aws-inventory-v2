use super::{ContainersEvidence, EvidenceProvenance, SubjectKind};

fn node_group(non_system_pods: Option<i128>, coverage_complete: bool) -> ContainersEvidence {
    ContainersEvidence {
        subject_kind: Some(SubjectKind::EksNodeGroup),
        provenance: Some(EvidenceProvenance::CompletePodPlacementHistory),
        desired_nodes: Some(3),
        max_non_system_pods_in_window: non_system_pods,
        system_and_managed_pods_ignored: true,
        requested_cpu_millicores: None,
        p95_cpu_millicores: None,
        cpu_headroom_excluded: false,
        lookback_hours: Some(720),
        coverage_complete,
        cleanup_blocked: false,
    }
}

fn pod(p95_cpu_millicores: Option<i128>, coverage_complete: bool) -> ContainersEvidence {
    ContainersEvidence {
        subject_kind: Some(SubjectKind::KubernetesPod),
        provenance: Some(EvidenceProvenance::CompletePodCpuTelemetry30d),
        desired_nodes: None,
        max_non_system_pods_in_window: None,
        system_and_managed_pods_ignored: false,
        requested_cpu_millicores: Some(4_000),
        p95_cpu_millicores,
        cpu_headroom_excluded: false,
        lookback_hours: Some(720),
        coverage_complete,
        cleanup_blocked: false,
    }
}

#[test]
fn zero_non_system_pods_in_complete_30d_window_is_hygiene_only_and_one_is_near_miss() {
    assert_eq!(
        assess(CheckId::IdleEksNodeGroup, node_group(Some(0), true)),
        Classification::HygieneFinding
    );
    assert_eq!(
        assess(CheckId::IdleEksNodeGroup, node_group(Some(1), true)),
        Classification::NoWaste
    );
}

#[test]
fn exactly_twenty_percent_of_requested_cpu_is_hygiene_only_and_twenty_point_one_is_near_miss() {
    assert_eq!(
        assess(CheckId::LowRequestedCpu, pod(Some(800), true)),
        Classification::HygieneFinding
    );
    assert_eq!(
        assess(CheckId::LowRequestedCpu, pod(Some(804), true)),
        Classification::NoWaste
    );
    assert_eq!(
        assess(CheckId::LowRequestedCpu, pod(Some(i128::MAX), true)),
        Classification::NoWaste
    );
}

#[test]
fn guaranteed_qos_or_slo_headroom_excludes_cpu_rightsizing() {
    let mut ev = pod(Some(800), true);
    ev.cpu_headroom_excluded = true;
    assert_eq!(
        assess(CheckId::LowRequestedCpu, ev),
        Classification::NotEligible
    );
}

#[test]
fn incomplete_placement_or_cpu_coverage_is_not_assessed() {
    assert_eq!(
        assess(CheckId::IdleEksNodeGroup, node_group(Some(0), false)),
        Classification::NotAssessed(NotAssessedReason::MissingPodPlacement)
    );
    assert_eq!(
        assess(CheckId::LowRequestedCpu, pod(Some(0), false)),
        Classification::NotAssessed(NotAssessedReason::MissingObservedCpu)
    );
}

#[test]
fn missing_observations_and_nonexact_lookback_fail_closed() {
    assert_eq!(
        assess(CheckId::IdleEksNodeGroup, node_group(None, true)),
        Classification::NotAssessed(NotAssessedReason::MissingPodPlacement)
    );
    assert_eq!(
        assess(CheckId::LowRequestedCpu, pod(None, true)),
        Classification::NotAssessed(NotAssessedReason::MissingObservedCpu)
    );
    let mut ev = node_group(Some(0), true);
    ev.lookback_hours = Some(719);
    assert_eq!(
        assess(CheckId::IdleEksNodeGroup, ev),
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    );
}

#[test]
fn protected_findings_remain_excluded() {
    let mut ev = node_group(Some(0), true);
    ev.cleanup_blocked = true;
    assert_eq!(
        assess(CheckId::IdleEksNodeGroup, ev),
        Classification::Protected
    );
}

#[test]
fn check_ids_are_stable() {
    assert_eq!(
        CheckId::IdleEksNodeGroup.as_str(),
        "wcontainers01.idle_eks_node_group"
    );
    assert_eq!(
        CheckId::LowRequestedCpu.as_str(),
        "wcontainers01.low_requested_cpu"
    );
}
