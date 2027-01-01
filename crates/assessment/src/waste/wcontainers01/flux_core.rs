#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    #[cfg_attr(flux, flux::variant(CheckId[0]))]
    IdleEksNodeGroup,
    #[cfg_attr(flux, flux::variant(CheckId[1]))]
    LowRequestedCpu,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::IdleEksNodeGroup => "wcontainers01.idle_eks_node_group",
            Self::LowRequestedCpu => "wcontainers01.low_requested_cpu",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubjectKind {
    #[cfg_attr(flux, flux::variant(SubjectKind[0]))]
    EksNodeGroup,
    #[cfg_attr(flux, flux::variant(SubjectKind[1]))]
    KubernetesPod,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceProvenance {
    #[cfg_attr(flux, flux::variant(EvidenceProvenance[0]))]
    CompletePodPlacementHistory,
    #[cfg_attr(flux, flux::variant(EvidenceProvenance[1]))]
    CompletePodCpuTelemetry30d,
}

#[cfg_attr(inventory_verus, verus_verify)]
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
    pub cpu_headroom_excluded: bool,
    pub cleanup_blocked: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    #[cfg_attr(flux, flux::variant(NotAssessedReason[0]))]
    InvalidQuantity,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[1]))]
    InvalidRate,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[2]))]
    MissingLookback,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[3]))]
    MissingPodPlacement,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[4]))]
    MissingDesiredNodes,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[5]))]
    MissingRequestedCpu,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[6]))]
    MissingObservedCpu,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[7]))]
    ArithmeticOverflow,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[8]))]
    MissingSubjectKind,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[9]))]
    MissingProvenance,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[10]))]
    InvalidProvenance,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    #[cfg_attr(flux, flux::variant(Classification[0]))]
    HygieneFinding,
    #[cfg_attr(flux, flux::variant(Classification[1]))]
    NoWaste,
    #[cfg_attr(flux, flux::variant(Classification[2]))]
    Protected,
    #[cfg_attr(flux, flux::variant((NotAssessedReason) -> Classification[3]))]
    NotAssessed(NotAssessedReason),
    #[cfg_attr(flux, flux::variant(Classification[4]))]
    NotEligible,
}

pub const CPU_UTILIZATION_BP_FULL: i128 = 10_000;
pub const CPU_USAGE_PCT_MAX_BP: i128 = 2_000;
pub const LOOKBACK_HOURS: i128 = 720;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (desired_nodes > 0 && max_non_system_pods_in_window == 0)))]
#[cfg_attr(flux, flux::sig(fn(desired_nodes: i128, max_non_system_pods_in_window: i128) -> bool{v: v == (desired_nodes > 0 && max_non_system_pods_in_window == 0)}))]
#[must_use]
pub const fn idle_node_group_has_no_workload(
    desired_nodes: i128,
    max_non_system_pods_in_window: i128,
) -> bool {
    desired_nodes > 0 && max_non_system_pods_in_window == 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (requested_cpu_millicores > 0 && p95_cpu_millicores >= 0 && p95_cpu_millicores <= requested_cpu_millicores / 5)))]
#[cfg_attr(flux, flux::sig(fn(requested_cpu_millicores: i128, p95_cpu_millicores: i128) -> bool[requested_cpu_millicores > 0 && p95_cpu_millicores >= 0 && p95_cpu_millicores <= requested_cpu_millicores / 5]))]
#[must_use]
pub const fn requested_cpu_is_underutilized(
    requested_cpu_millicores: i128,
    p95_cpu_millicores: i128,
) -> bool {
    requested_cpu_millicores > 0
        && p95_cpu_millicores >= 0
        && p95_cpu_millicores <= requested_cpu_millicores / 5
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (low_cpu_check && headroom_excluded && underutilized)))]
#[cfg_attr(flux, flux::sig(fn(low_cpu_check: bool, headroom_excluded: bool, underutilized: bool) -> bool[low_cpu_check && headroom_excluded && underutilized]))]
#[must_use]
pub const fn cpu_headroom_exclusion_applies(
    low_cpu_check: bool,
    headroom_excluded: bool,
    underutilized: bool,
) -> bool {
    low_cpu_check && headroom_excluded && underutilized
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (hours == 720)))]
#[cfg_attr(flux, flux::sig(fn(hours: i128) -> bool[hours == 720]))]
#[must_use]
pub fn lookback_hours_valid(hours: i128) -> bool {
    hours == 720
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn classify_spec(
        check: CheckId,
        ev: ContainersEvidence,
        threshold: i128,
    ) -> Classification {
        match ev.subject_kind {
            None => Classification::NotAssessed(NotAssessedReason::MissingSubjectKind),
            Some(subject_kind) => {
                if !matches!((check, subject_kind),
                    (CheckId::IdleEksNodeGroup, SubjectKind::EksNodeGroup)
                    | (CheckId::LowRequestedCpu, SubjectKind::KubernetesPod)) {
                    Classification::NotEligible
                } else {
                    match ev.provenance {
                        None => Classification::NotAssessed(NotAssessedReason::MissingProvenance),
                        Some(provenance) => {
                            if !matches!((check, provenance),
                                (CheckId::IdleEksNodeGroup, EvidenceProvenance::CompletePodPlacementHistory)
                                | (CheckId::LowRequestedCpu, EvidenceProvenance::CompletePodCpuTelemetry30d)) {
                                Classification::NotAssessed(NotAssessedReason::InvalidProvenance)
                            } else if ev.lookback_hours != Some(720i128) {
                                Classification::NotAssessed(NotAssessedReason::MissingLookback)
                            } else {
                                match check {
                                    CheckId::IdleEksNodeGroup => match ev.desired_nodes {
                                        None => Classification::NotAssessed(NotAssessedReason::MissingDesiredNodes),
                                        Some(nodes) if nodes <= 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                                        Some(nodes) => match ev.max_non_system_pods_in_window {
                                            None => Classification::NotAssessed(NotAssessedReason::MissingPodPlacement),
                                            Some(pods) if !ev.coverage_complete || !ev.system_and_managed_pods_ignored => Classification::NotAssessed(NotAssessedReason::MissingPodPlacement),
                                            Some(pods) if pods < 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                                            Some(pods) if pods == 0 && ev.cleanup_blocked => Classification::Protected,
                                            Some(pods) if pods == 0 => Classification::HygieneFinding,
                                            Some(_) => Classification::NoWaste,
                                        },
                                    },
                                    CheckId::LowRequestedCpu => match ev.requested_cpu_millicores {
                                        None => Classification::NotAssessed(NotAssessedReason::MissingRequestedCpu),
                                        Some(requested) if requested <= 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                                        Some(requested) => match ev.p95_cpu_millicores {
                                            None => Classification::NotAssessed(NotAssessedReason::MissingObservedCpu),
                                            Some(p95) if ev.lookback_hours != Some(720i128) => Classification::NotAssessed(NotAssessedReason::MissingLookback),
                                            Some(_) if !ev.coverage_complete => Classification::NotAssessed(NotAssessedReason::MissingObservedCpu),
                                            Some(p95) if p95 < 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                                            Some(p95) if matches!(check, CheckId::LowRequestedCpu) && ev.cpu_headroom_excluded && p95 <= requested / 5 => Classification::NotEligible,
            Some(p95) if p95 <= requested / 5 && ev.cleanup_blocked => Classification::Protected,
                                            Some(p95) if p95 <= requested / 5 => Classification::HygieneFinding,
                                            Some(_) => Classification::NoWaste,
                                        },
                                    },
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, ev, _threshold)))]
#[must_use]
pub fn classify(check: CheckId, ev: ContainersEvidence, _threshold: i128) -> Classification {
    let Some(subject_kind) = ev.subject_kind else {
        return Classification::NotAssessed(NotAssessedReason::MissingSubjectKind);
    };
    if !matches!(
        (check, subject_kind),
        (CheckId::IdleEksNodeGroup, SubjectKind::EksNodeGroup)
            | (CheckId::LowRequestedCpu, SubjectKind::KubernetesPod)
    ) {
        return Classification::NotEligible;
    }
    let Some(provenance) = ev.provenance else {
        return Classification::NotAssessed(NotAssessedReason::MissingProvenance);
    };
    if !matches!(
        (check, provenance),
        (
            CheckId::IdleEksNodeGroup,
            EvidenceProvenance::CompletePodPlacementHistory
        ) | (
            CheckId::LowRequestedCpu,
            EvidenceProvenance::CompletePodCpuTelemetry30d
        )
    ) {
        return Classification::NotAssessed(NotAssessedReason::InvalidProvenance);
    }
    if !matches!(ev.lookback_hours, Some(720i128)) {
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
            if ev.lookback_hours != Some(720i128) {
                return Classification::NotAssessed(NotAssessedReason::MissingLookback);
            }
            if !ev.coverage_complete {
                return Classification::NotAssessed(NotAssessedReason::MissingObservedCpu);
            }
            if p95_millicores < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            let underutilized = requested_cpu_is_underutilized(requested, p95_millicores);
            if cpu_headroom_exclusion_applies(
                matches!(check, CheckId::LowRequestedCpu),
                ev.cpu_headroom_excluded,
                underutilized,
            ) {
                Classification::NotEligible
            } else if underutilized {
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
