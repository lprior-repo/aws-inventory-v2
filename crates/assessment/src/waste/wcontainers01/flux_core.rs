#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    IdleEksNodeGroup,
    LowRequestedCpu,
}

impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::IdleEksNodeGroup => "wcontainers01.idle_eks_node_group",
            Self::LowRequestedCpu => "wcontainers01.low_requested_cpu",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubjectKind {
    EksNodeGroup,
    EcsService,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceProvenance {
    CompletePodPlacementHistory,
    CompleteCpuTelemetry30d,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainersEvidence {
    pub subject_kind: Option<SubjectKind>,
    pub provenance: Option<EvidenceProvenance>,
    pub desired_nodes: Option<i128>,
    pub max_non_system_pods_in_window: Option<i128>,
    pub system_and_managed_pods_ignored: bool,
    pub requested_cpu_millicores: Option<i128>,
    pub p95_cpu_millicores: Option<i128>,
    pub lookback_hours: Option<i128>,
    pub coverage_complete: bool,
    pub cleanup_blocked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingLookback,
    MissingPodPlacement,
    MissingDesiredNodes,
    MissingRequestedCpu,
    MissingObservedCpu,
    ArithmeticOverflow,
    MissingSubjectKind,
    MissingProvenance,
    InvalidProvenance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    HygieneFinding,
    NoWaste,
    Protected,
    NotAssessed(NotAssessedReason),
    NotEligible,
}

pub const CPU_UTILIZATION_BP_FULL: i128 = 10_000;
pub const CPU_USAGE_PCT_MAX_BP: i128 = 2_000;
pub const LOOKBACK_HOURS: i128 = 720;

pub const fn idle_node_group_has_no_workload(
    desired_nodes: i128,
    max_non_system_pods_in_window: i128,
) -> bool {
    desired_nodes > 0 && max_non_system_pods_in_window == 0
}

pub const fn requested_cpu_is_underutilized(
    requested_cpu_millicores: i128,
    p95_cpu_millicores: i128,
) -> Option<bool> {
    if requested_cpu_millicores <= 0 || p95_cpu_millicores < 0 {
        return Some(false);
    }
    let Some(observed_bp) = p95_cpu_millicores.checked_mul(CPU_UTILIZATION_BP_FULL) else {
        return None;
    };
    let Some(max_bp) = requested_cpu_millicores.checked_mul(CPU_USAGE_PCT_MAX_BP) else {
        return None;
    };
    Some(observed_bp <= max_bp)
}

pub fn lookback_hours_valid(hours: i128) -> bool {
    hours == LOOKBACK_HOURS
}

pub fn classify(check: CheckId, ev: ContainersEvidence, _threshold: i128) -> Classification {
    let Some(subject_kind) = ev.subject_kind else {
        return Classification::NotAssessed(NotAssessedReason::MissingSubjectKind);
    };
    if !matches!(
        (check, subject_kind),
        (CheckId::IdleEksNodeGroup, SubjectKind::EksNodeGroup)
            | (CheckId::LowRequestedCpu, SubjectKind::EcsService)
    ) {
        return Classification::NotEligible;
    }
    let Some(provenance) = ev.provenance else {
        return Classification::NotAssessed(NotAssessedReason::MissingProvenance);
    };
    if !matches!(
        (check, provenance),
        (CheckId::IdleEksNodeGroup, EvidenceProvenance::CompletePodPlacementHistory)
            | (CheckId::LowRequestedCpu, EvidenceProvenance::CompleteCpuTelemetry30d)
    ) {
        return Classification::NotAssessed(NotAssessedReason::InvalidProvenance);
    }
    if !matches!(ev.lookback_hours, Some(LOOKBACK_HOURS)) {
        return Classification::NotAssessed(NotAssessedReason::MissingLookback);
    }
    match check {
        CheckId::IdleEksNodeGroup => {
            let Some(nodes) = ev.desired_nodes else {
                return Classification::NotAssessed(NotAssessedReason::MissingDesiredNodes);
            };
            if nodes <= 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            let Some(non_system_pods) = ev.max_non_system_pods_in_window else {
                return Classification::NotAssessed(NotAssessedReason::MissingPodPlacement);
            };
            if !ev.coverage_complete || !ev.system_and_managed_pods_ignored {
                return Classification::NotAssessed(NotAssessedReason::MissingPodPlacement);
            }
            if non_system_pods < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            if idle_node_group_has_no_workload(nodes, non_system_pods) {
                if ev.cleanup_blocked {
                    Classification::Protected
                } else {
                    Classification::HygieneFinding
                }
            } else {
                Classification::NoWaste
            }
        }
        CheckId::LowRequestedCpu => {
            let Some(requested) = ev.requested_cpu_millicores else {
                return Classification::NotAssessed(NotAssessedReason::MissingRequestedCpu);
            };
            if requested <= 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            let Some(p95_millicores) = ev.p95_cpu_millicores else {
                return Classification::NotAssessed(NotAssessedReason::MissingObservedCpu);
            };
            if ev.lookback_hours != Some(LOOKBACK_HOURS) {
                return Classification::NotAssessed(NotAssessedReason::MissingLookback);
            }
            if !ev.coverage_complete {
                return Classification::NotAssessed(NotAssessedReason::MissingObservedCpu);
            }
            if p95_millicores < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            let Some(underutilized) = requested_cpu_is_underutilized(requested, p95_millicores) else {
                return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
            };
            if underutilized {
                if ev.cleanup_blocked {
                    Classification::Protected
                } else {
                    Classification::HygieneFinding
                }
            } else {
                Classification::NoWaste
            }
        }
    }
}
