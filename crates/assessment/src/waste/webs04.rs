use std::collections::HashMap;

use inventory_core::inventory::ResourceKey;
use inventory_fleet_core::Partition;

#[path = "webs04/flux_core.rs"]
mod flux_core;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CheckId {
    UnderusedIo2Iops,
    UnmountedProvisionedCapacity,
}

impl CheckId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnderusedIo2Iops => "ebs.underused_io2_iops",
            Self::UnmountedProvisionedCapacity => "ebs.unmounted_provisioned_capacity",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeType {
    Io2,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeState {
    InUse,
    Available,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionState {
    Unprotected,
    Protected,
    Retained,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    ReduceProvisionedIops,
    DeleteVolume,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UtilizationObservation {
    pub p95: i128,
    pub window_complete_30d: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeEvidence {
    pub volume_id: &'static str,
    pub volume_type: VolumeType,
    pub state: VolumeState,
    pub provisioned_gib: Option<i128>,
    pub provisioned_iops: Option<i128>,
    pub observed_iops_p95: Option<UtilizationObservation>,
    pub guest_filesystem_mounted: Option<bool>,
    pub guest_unmounted_days: Option<i128>,
    pub protection: ProtectionState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    StateUnknown,
    MissingRequiredField,
    MissingObservationInterval,
    MissingUtilizationEvidence,
    ObservationIncomplete,
    InvalidQuantity,
    ConflictingObservations,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    NoRemovableCapacity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guidance {
    Available,
    BlockedBy(ProtectionState),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    Finding {
        removable_quantity: i128,
        guidance: Guidance,
    },
    NoFinding(NoFindingReason),
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckSpec {
    pub id: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub signal: &'static str,
    pub threshold: &'static str,
    pub lookback: &'static str,
    pub exclusions: &'static str,
    pub remediation: Remediation,
}

pub const IO2_IOPS_SPEC: CheckSpec = CheckSpec {
    id: CheckId::UnderusedIo2Iops,
    eligible_kind: "attached io2 EBS volume",
    aws_source: "ec2:DescribeVolumes plus CloudWatch VolumeReadOps and VolumeWriteOps",
    units: "provisioned IOPS and observed IOPS",
    signal: "complete 30-day p95 read-plus-write IOPS observation",
    threshold: "provisioned IOPS >= 4000 and p95 IOPS <= 1000; hygiene only, no savings claim",
    lookback: "complete 30-day utilization window, p95",
    exclusions: "available or unknown state, non-io2 volume, incomplete utilization window",
    remediation: Remediation::ReduceProvisionedIops,
};

pub const UNMOUNTED_CAPACITY_SPEC: CheckSpec = CheckSpec {
    id: CheckId::UnmountedProvisionedCapacity,
    eligible_kind: "attached EBS volume with guest filesystem telemetry",
    aws_source: "ec2:DescribeVolumes and complete guest filesystem mount telemetry",
    units: "GiB and days of guest-confirmed unmounted state",
    signal: "attached volume with guest telemetry proving no mounted filesystem",
    threshold: "guest telemetry proves unmounted for at least 30 days; hygiene only, no savings claim",
    lookback: "complete 30-day guest mount observation window",
    exclusions: "mounted filesystem, missing guest telemetry, raw-device consumers",
    remediation: Remediation::DeleteVolume,
};

pub const CHECK_TABLE: [CheckSpec; 2] = [IO2_IOPS_SPEC, UNMOUNTED_CAPACITY_SPEC];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EbsVolumeInput {
    pub partition: Partition,
    pub resource: ResourceKey,
    pub evidence: VolumeEvidence,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub volume_id: &'static str,
    pub check: CheckId,
    pub disposition: Disposition,
    pub economic_effect: crate::waste::wbackup01::EconomicEffect,
    pub resource: ResourceKey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Webs04InputError {
    #[error("webs04 input batch mixes partitions, accounts, or regions")]
    MixedScope,
    #[error("webs04 evidence volume ID does not match its EBS resource")]
    ResourceMismatch,
    #[error("webs04 batch exceeds available memory")]
    Allocation,
}

fn guidance_for(protection: ProtectionState) -> Guidance {
    match protection {
        ProtectionState::Unprotected => Guidance::Available,
        other => Guidance::BlockedBy(other),
    }
}

fn classify_iops(evidence: &VolumeEvidence) -> Disposition {
    if evidence.volume_type != VolumeType::Io2 || evidence.state != VolumeState::InUse {
        return Disposition::NotEligible;
    }
    let observation = match evidence.observed_iops_p95 {
        Some(observation) => observation,
        None => return Disposition::NotAssessed(NotAssessedReason::MissingUtilizationEvidence),
    };
    if !observation.window_complete_30d {
        return Disposition::NotAssessed(NotAssessedReason::ObservationIncomplete);
    }
    let provisioned = match evidence.provisioned_iops {
        Some(provisioned) => provisioned,
        None => return Disposition::NotAssessed(NotAssessedReason::MissingRequiredField),
    };
    if provisioned < 0 || observation.p95 < 0 {
        return Disposition::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if !flux_core::io2_qualifies(provisioned, observation.p95) {
        return Disposition::NoFinding(NoFindingReason::NoRemovableCapacity);
    }
    Disposition::Finding {
        removable_quantity: provisioned - observation.p95,
        guidance: guidance_for(evidence.protection),
    }
}

fn classify_unmounted(evidence: &VolumeEvidence) -> Disposition {
    if evidence.state != VolumeState::InUse {
        return Disposition::NotEligible;
    }
    match evidence.guest_filesystem_mounted {
        Some(true) => return Disposition::NoFinding(NoFindingReason::NoRemovableCapacity),
        Some(false) => {}
        None => return Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval),
    }
    let days = match evidence.guest_unmounted_days {
        Some(days) => days,
        None => return Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval),
    };
    let gib = match evidence.provisioned_gib {
        Some(gib) => gib,
        None => return Disposition::NotAssessed(NotAssessedReason::MissingRequiredField),
    };
    if days < 0 || gib < 0 {
        return Disposition::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if !flux_core::unmounted_qualifies(gib, days) {
        return Disposition::NoFinding(NoFindingReason::NoRemovableCapacity);
    }
    Disposition::Finding {
        removable_quantity: gib,
        guidance: guidance_for(evidence.protection),
    }
}

fn classify(check: CheckId, evidence: &VolumeEvidence) -> Disposition {
    if evidence.state == VolumeState::Unknown {
        return Disposition::NotAssessed(NotAssessedReason::StateUnknown);
    }
    match check {
        CheckId::UnderusedIo2Iops => classify_iops(evidence),
        CheckId::UnmountedProvisionedCapacity => classify_unmounted(evidence),
    }
}

fn is_applicable(check: CheckId, evidence: &VolumeEvidence) -> bool {
    match check {
        CheckId::UnderusedIo2Iops => evidence.volume_type == VolumeType::Io2,
        CheckId::UnmountedProvisionedCapacity => true,
    }
}

pub fn evaluate_webs04(volumes: &[EbsVolumeInput]) -> Result<Vec<Finding>, Webs04InputError> {
    let Some(first) = volumes.first() else {
        return Ok(Vec::new());
    };
    let expected_scope = (
        first.partition,
        first.resource.account.as_str(),
        first.resource.region.as_str(),
    );
    let mut groups: Vec<(&EbsVolumeInput, bool, bool, bool)> = Vec::new();
    groups
        .try_reserve_exact(volumes.len())
        .map_err(|_| Webs04InputError::Allocation)?;
    type Identity<'a> = (&'a str, &'a str, &'a str);
    let mut positions: HashMap<Identity<'_>, usize> = HashMap::new();
    positions
        .try_reserve(volumes.len())
        .map_err(|_| Webs04InputError::Allocation)?;
    for input in volumes {
        if (
            input.partition,
            input.resource.account.as_str(),
            input.resource.region.as_str(),
        ) != expected_scope
        {
            return Err(Webs04InputError::MixedScope);
        }
        if input.resource.kind.as_str() != "AWS::EC2::Volume"
            || input.resource.id.as_str() != input.evidence.volume_id
        {
            return Err(Webs04InputError::ResourceMismatch);
        }
        let identity: Identity<'_> = (
            input.resource.account.as_str(),
            input.resource.region.as_str(),
            input.resource.id.as_str(),
        );
        let applicable_iops = is_applicable(CheckId::UnderusedIo2Iops, &input.evidence);
        let applicable_unmounted =
            is_applicable(CheckId::UnmountedProvisionedCapacity, &input.evidence);
        if let Some(position) = positions.get(&identity).copied() {
            let group = &mut groups[position];
            group.1 |= group.0.evidence != input.evidence;
            group.2 |= applicable_iops;
            group.3 |= applicable_unmounted;
        } else {
            positions.insert(identity, groups.len());
            groups.push((input, false, applicable_iops, applicable_unmounted));
        }
    }
    let mut findings = Vec::new();
    findings
        .try_reserve(groups.len().saturating_mul(2))
        .map_err(|_| Webs04InputError::Allocation)?;
    for (input, conflict, applicable_iops, applicable_unmounted) in groups {
        for (check, applicable) in [
            (CheckId::UnderusedIo2Iops, applicable_iops),
            (CheckId::UnmountedProvisionedCapacity, applicable_unmounted),
        ] {
            if !applicable {
                continue;
            }
            let disposition = if conflict {
                Disposition::NotAssessed(NotAssessedReason::ConflictingObservations)
            } else {
                classify(check, &input.evidence)
            };
            if disposition != Disposition::NotEligible {
                findings.push(Finding {
                    volume_id: input.evidence.volume_id,
                    check,
                    disposition,
                    economic_effect: crate::waste::wbackup01::EconomicEffect::NoEconomicClaim(
                        crate::waste::wbackup01::NoEconomicClaimReason::HygieneOnly,
                    ),
                    resource: input.resource.clone(),
                });
            }
        }
    }
    Ok(findings)
}

#[cfg(test)]
mod tests;
