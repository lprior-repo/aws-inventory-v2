use std::collections::HashMap;

use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, EvidenceContext, EvidenceReference, FactError,
    Finding as FactFinding, FindingLog, ObservationInput, ReasonCode,
};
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
    #[must_use]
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
    pub attached: Option<bool>,
    pub provisioned_gib: Option<i128>,
    pub provisioned_iops: Option<i128>,
    pub observed_iops_p95: Option<UtilizationObservation>,
    pub guest_filesystem_mounted: Option<bool>,
    pub guest_unmounted_days: Option<i128>,
    pub raw_device_consumer: Option<bool>,
    pub protection: ProtectionState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    StateUnknown,
    MissingRequiredField,
    MissingObservationInterval,
    MissingRawDeviceEvidence,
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
    threshold: "provisioned IOPS >= 4000 and observed p95 IOPS <= 1000; hygiene only, no savings claim",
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
    pub period: u64,
    pub observed_at_ms: u64,
    pub evidence: VolumeEvidence,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub volume_id: &'static str,
    pub check: CheckId,
    pub disposition: Disposition,
    pub economic_effect: crate::waste::wbackup01::EconomicEffect,
    pub resource: ResourceKey,
    pub fact: FactFinding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Producer {
    Ec2DescribeVolumes,
    CloudWatchVolumeOps,
    GuestFilesystemTelemetry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissingProducer {
    pub volume_id: &'static str,
    pub check: CheckId,
    pub producer: Producer,
}

#[derive(Debug)]
pub struct Assessment {
    pub findings: Vec<Finding>,
    pub missing_producers: Vec<MissingProducer>,
    pub finding_log: FindingLog,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Webs04InputError {
    #[error("webs04 input batch mixes partitions, accounts, or regions")]
    MixedScope,
    #[error("webs04 evidence volume ID does not match its EBS resource")]
    ResourceMismatch,
    #[error("webs04 batch exceeds available memory")]
    Allocation,
    #[error("webs04 internal grouping index is inconsistent")]
    GroupingInvariant,
    #[error(transparent)]
    Fact(#[from] FactError),
}

fn guidance_for(protection: ProtectionState) -> Guidance {
    match protection {
        ProtectionState::Unprotected => Guidance::Available,
        ProtectionState::Protected | ProtectionState::Retained => Guidance::BlockedBy(protection),
    }
}

fn classify_iops(evidence: &VolumeEvidence) -> Disposition {
    if evidence.volume_type != VolumeType::Io2 || evidence.state != VolumeState::InUse {
        return Disposition::NotEligible;
    }
    match evidence.attached {
        Some(true) => {}
        Some(false) => return Disposition::NotEligible,
        None => return Disposition::NotAssessed(NotAssessedReason::MissingRequiredField),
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
    let removable_quantity = match provisioned.checked_sub(observation.p95) {
        Some(quantity) => quantity,
        None => return Disposition::NotAssessed(NotAssessedReason::InvalidQuantity),
    };
    Disposition::Finding {
        removable_quantity,
        guidance: guidance_for(evidence.protection),
    }
}

fn classify_unmounted(evidence: &VolumeEvidence) -> Disposition {
    if evidence.state != VolumeState::InUse {
        return Disposition::NotEligible;
    }
    match evidence.attached {
        Some(true) => {}
        Some(false) => return Disposition::NotEligible,
        None => return Disposition::NotAssessed(NotAssessedReason::MissingRequiredField),
    }
    match evidence.guest_filesystem_mounted {
        Some(true) => return Disposition::NoFinding(NoFindingReason::NoRemovableCapacity),
        Some(false) => {}
        None => return Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval),
    }
    match evidence.raw_device_consumer {
        Some(true) => return Disposition::NoFinding(NoFindingReason::NoRemovableCapacity),
        Some(false) => {}
        None => return Disposition::NotAssessed(NotAssessedReason::MissingRawDeviceEvidence),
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

pub fn evaluate_webs04(volumes: &[EbsVolumeInput]) -> Result<Assessment, Webs04InputError> {
    let Some(first) = volumes.first() else {
        return Ok(Assessment {
            findings: Vec::new(),
            missing_producers: Vec::new(),
            finding_log: FindingLog::new(),
        });
    };
    let expected_scope = (
        first.partition,
        first.resource.account.as_str(),
        first.resource.region.as_str(),
    );
    let mut groups: Vec<VolumeGroup<'_>> =
        crate::try_vec_exact(volumes.len(), Webs04InputError::Allocation)?;
    let mut positions: HashMap<Identity<'_>, usize> = HashMap::new();
    positions
        .try_reserve(volumes.len())
        .map_err(|_| Webs04InputError::Allocation)?;
    for input in volumes {
        group_input(&mut groups, &mut positions, input, expected_scope)?;
    }
    let finding_capacity = groups
        .len()
        .checked_mul(2)
        .ok_or(Webs04InputError::Allocation)?;
    let missing_producer_capacity = groups
        .len()
        .checked_mul(4)
        .ok_or(Webs04InputError::Allocation)?;
    let mut findings = crate::try_vec_exact(finding_capacity, Webs04InputError::Allocation)?;
    let mut missing_producers =
        crate::try_vec_exact(missing_producer_capacity, Webs04InputError::Allocation)?;
    let mut finding_log = FindingLog::new();
    for group in groups.iter().copied() {
        emit_group_findings(
            &mut findings,
            &mut missing_producers,
            &mut finding_log,
            group,
        )?;
    }
    Ok(Assessment {
        findings,
        missing_producers,
        finding_log,
    })
}

type Identity<'a> = (&'a str, &'a str, &'a str, u64);

type VolumeGroup<'a> = (&'a EbsVolumeInput, bool, bool, bool);

type Scope<'a> = (Partition, &'a str, &'a str);

fn group_input<'a>(
    groups: &mut Vec<VolumeGroup<'a>>,
    positions: &mut HashMap<Identity<'a>, usize>,
    input: &'a EbsVolumeInput,
    expected_scope: Scope<'a>,
) -> Result<(), Webs04InputError> {
    validate_input_scope(input, expected_scope)?;
    let identity: Identity<'a> = (
        input.resource.account.as_str(),
        input.resource.region.as_str(),
        input.resource.id.as_str(),
        input.period,
    );
    let applicable_iops = is_applicable(CheckId::UnderusedIo2Iops, &input.evidence);
    let applicable_unmounted =
        is_applicable(CheckId::UnmountedProvisionedCapacity, &input.evidence);
    match positions.get(&identity).copied() {
        Some(position) => merge_group(
            groups,
            position,
            input,
            applicable_iops,
            applicable_unmounted,
        ),
        None => {
            positions.insert(identity, groups.len());
            groups.push((input, false, applicable_iops, applicable_unmounted));
            Ok(())
        }
    }
}

fn validate_input_scope(
    input: &EbsVolumeInput,
    expected_scope: Scope<'_>,
) -> Result<(), Webs04InputError> {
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
    Ok(())
}

fn merge_group<'a>(
    groups: &mut [VolumeGroup<'a>],
    position: usize,
    input: &'a EbsVolumeInput,
    applicable_iops: bool,
    applicable_unmounted: bool,
) -> Result<(), Webs04InputError> {
    let Some(group) = groups.get_mut(position) else {
        return Err(Webs04InputError::GroupingInvariant);
    };
    group.1 |= group.0.evidence != input.evidence || group.0.observed_at_ms != input.observed_at_ms;
    group.2 |= applicable_iops;
    group.3 |= applicable_unmounted;
    Ok(())
}

fn emit_group_findings(
    findings: &mut Vec<Finding>,
    missing_producers: &mut Vec<MissingProducer>,
    finding_log: &mut FindingLog,
    group: VolumeGroup<'_>,
) -> Result<(), Webs04InputError> {
    let (input, conflict, applicable_iops, applicable_unmounted) = group;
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
        if disposition == Disposition::NotEligible {
            continue;
        }
        collect_missing_producers(input, check, &disposition, missing_producers);
        let fact = finding_for(input, check, &disposition, finding_log)?;
        findings.push(Finding {
            volume_id: input.evidence.volume_id,
            check,
            disposition,
            economic_effect: crate::waste::wbackup01::EconomicEffect::NoEconomicClaim(
                crate::waste::wbackup01::NoEconomicClaimReason::HygieneOnly,
            ),
            resource: input.resource.clone(),
            fact,
        });
    }
    Ok(())
}

fn collect_missing_producers(
    input: &EbsVolumeInput,
    check: CheckId,
    disposition: &Disposition,
    missing: &mut Vec<MissingProducer>,
) {
    if !matches!(disposition, Disposition::NotAssessed(_)) {
        return;
    }
    let mut push = |producer| {
        missing.push(MissingProducer {
            volume_id: input.evidence.volume_id,
            check,
            producer,
        });
    };
    match check {
        CheckId::UnderusedIo2Iops => {
            if input.evidence.state == VolumeState::Unknown
                || input.evidence.attached.is_none()
                || input.evidence.provisioned_iops.is_none()
            {
                push(Producer::Ec2DescribeVolumes);
            }
            if input
                .evidence
                .observed_iops_p95
                .is_none_or(|observation| !observation.window_complete_30d)
            {
                push(Producer::CloudWatchVolumeOps);
            }
        }
        CheckId::UnmountedProvisionedCapacity => {
            if input.evidence.state == VolumeState::Unknown
                || input.evidence.attached.is_none()
                || input.evidence.provisioned_gib.is_none()
            {
                push(Producer::Ec2DescribeVolumes);
            }
            if input.evidence.raw_device_consumer.is_none()
                || input.evidence.guest_filesystem_mounted.is_none()
                || input.evidence.guest_unmounted_days.is_none()
            {
                push(Producer::GuestFilesystemTelemetry);
            }
        }
    }
}

fn finding_for(
    input: &EbsVolumeInput,
    check: CheckId,
    disposition: &Disposition,
    log: &mut FindingLog,
) -> Result<FactFinding, FactError> {
    let mut scope = [0; crate::evidence::fact::MAX_SCOPE_ID_BYTES];
    let account = input.resource.account.as_str().as_bytes();
    let prefix_len = b"aws/".len();
    let scope_len = prefix_len
        .checked_add(account.len())
        .ok_or(FactError::OutputTooSmall {
            needed: usize::MAX,
            available: scope.len(),
        })?;
    let available = scope.len();
    let scope_bytes = scope
        .get_mut(..scope_len)
        .ok_or(FactError::OutputTooSmall {
            needed: scope_len,
            available,
        })?;
    let (prefix, account_bytes) = scope_bytes.split_at_mut(prefix_len);
    prefix.copy_from_slice(b"aws/");
    account_bytes.copy_from_slice(account);
    let eligibility = if input.evidence.state == VolumeState::Unknown {
        Eligibility::Unknown
    } else {
        Eligibility::Eligible
    };
    let context = EvidenceContext::known(eligibility, scope_bytes)?;
    let reference = fact_reference(input, check);
    let source: &[u8] = match check {
        CheckId::UnderusedIo2Iops => b"ec2:DescribeVolumes+CloudWatch:VolumeReadOps,VolumeWriteOps",
        CheckId::UnmountedProvisionedCapacity => b"ec2:DescribeVolumes+guest:filesystem-mounts",
    };
    let (coverage_class, reason_code, amount_basis) = match disposition {
        Disposition::NotAssessed(NotAssessedReason::ObservationIncomplete) => (
            CoverageClass::Partial,
            ReasonCode::PartialCoverage,
            AmountBasis::Uncertain { usd_micros: 0 },
        ),
        Disposition::NotAssessed(NotAssessedReason::MissingUtilizationEvidence)
        | Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval)
        | Disposition::NotAssessed(NotAssessedReason::MissingRawDeviceEvidence)
        | Disposition::NotAssessed(NotAssessedReason::MissingRequiredField)
        | Disposition::NotAssessed(NotAssessedReason::StateUnknown)
        | Disposition::NotAssessed(NotAssessedReason::InvalidQuantity)
        | Disposition::NotAssessed(NotAssessedReason::ConflictingObservations) => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        ),
        Disposition::Finding { .. } => (
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Uncertain { usd_micros: 0 },
        ),
        Disposition::NoFinding(_) => (
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Uncertain { usd_micros: 0 },
        ),
        Disposition::NotEligible => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        ),
    };
    log.record_observation(ObservationInput {
        rule_id: check.as_str().as_bytes(),
        rule_version: b"1",
        subject_key: input.resource.id.as_str().as_bytes(),
        evidence_source: source,
        evidence_reference: reference,
        period: input.period,
        context,
        coverage_class,
        reason_code,
        observed_at_ms: input.observed_at_ms,
        confidence_permille: 1000,
        amount_basis,
    })?;
    log.entries()
        .iter()
        .find(|entry| {
            entry.rule_id() == check.as_str().as_bytes()
                && entry.subject_key() == input.resource.id.as_str().as_bytes()
                && entry.period() == input.period
        })
        .copied()
        .ok_or(FactError::OutputTooSmall {
            needed: 1,
            available: 0,
        })
}

fn fact_reference(input: &EbsVolumeInput, check: CheckId) -> EvidenceReference {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"webs04.evidence.v1");
    hasher.update(check.as_str().as_bytes());
    hasher.update(input.resource.account.as_str().as_bytes());
    hasher.update(input.resource.region.as_str().as_bytes());
    hasher.update(input.resource.id.as_str().as_bytes());
    hasher.update(&input.period.to_be_bytes());
    hasher.update(&input.observed_at_ms.to_be_bytes());
    EvidenceReference::from_bytes(*hasher.finalize().as_bytes())
}

#[cfg(not(inventory_verus))]
pub fn build_webs04_view(
    assessment: &Assessment,
) -> Result<crate::evidence::view::AssessmentView<'_>, crate::evidence::view::ViewError> {
    use crate::evidence::view::ViewBuilder;
    let mut builder = ViewBuilder::new();
    for check in [
        CheckId::UnderusedIo2Iops,
        CheckId::UnmountedProvisionedCapacity,
    ] {
        add_check_section(&mut builder, assessment, check)?;
    }
    Ok(builder.finish())
}

fn add_check_section<'a>(
    builder: &mut crate::evidence::view::ViewBuilder<'a>,
    assessment: &'a Assessment,
    check: CheckId,
) -> Result<(), crate::evidence::view::ViewError> {
    use crate::evidence::view::{
        FindingResourceBinding, ResourceDenominator, SectionInput, SectionStatus,
    };
    let matching = assessment
        .findings
        .iter()
        .filter(|item| item.check == check)
        .collect::<Vec<_>>();
    let mut resources = Vec::<&ResourceKey>::new();
    let mut findings = Vec::<&FactFinding>::new();
    let mut bindings = Vec::<FindingResourceBinding<'_>>::new();
    let mut source_links = Vec::<(&ResourceKey, &[u8])>::new();
    resources
        .try_reserve_exact(matching.len())
        .map_err(|_| crate::evidence::view::ViewError::Allocation)?;
    findings
        .try_reserve_exact(matching.len())
        .map_err(|_| crate::evidence::view::ViewError::Allocation)?;
    bindings
        .try_reserve_exact(matching.len())
        .map_err(|_| crate::evidence::view::ViewError::Allocation)?;
    source_links
        .try_reserve_exact(matching.len())
        .map_err(|_| crate::evidence::view::ViewError::Allocation)?;
    for item in &matching {
        findings.push(&item.fact);
        bindings.push(FindingResourceBinding::new(&item.fact, &item.resource));
        if !resources.iter().any(|resource| **resource == item.resource) {
            resources.push(&item.resource);
        }
        source_links.push((&item.resource, item.fact.evidence_source()));
    }
    let coverage = coverage_for(&matching, &resources)?;
    let eligible = u32::try_from(resources.len())
        .map_err(|_| crate::evidence::view::ViewError::InvalidDenominator)?;
    builder.add_section_with_finding_resources(
        SectionInput {
            id: check.as_str(),
            status: SectionStatus::Partial,
            findings: &findings,
            eligible_resources: ResourceDenominator::Known {
                eligible,
                observed: eligible,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: crate::evidence::view::ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &source_links,
            scope_explanations: &[],
            observed_at_ms: matching
                .iter()
                .map(|item| item.fact.envelope().observed_at_ms())
                .max()
                .unwrap_or(0),
        },
        &bindings,
    )
}

fn coverage_for<'a>(
    matching: &[&'a Finding],
    resources: &[&'a ResourceKey],
) -> Result<
    Vec<crate::evidence::view::ResourceCoverageEvidence<'a>>,
    crate::evidence::view::ViewError,
> {
    let mut coverage = Vec::new();
    coverage
        .try_reserve_exact(resources.len())
        .map_err(|_| crate::evidence::view::ViewError::Allocation)?;
    for resource in resources {
        let item = matching
            .iter()
            .find(|item| item.resource == **resource)
            .ok_or(crate::evidence::view::ViewError::ResourceCoverageWithoutLink)?;
        coverage.push(crate::evidence::view::ResourceCoverageEvidence::new(
            resource,
            item.fact.envelope().context().eligibility(),
            true,
            item.fact.evidence_source(),
        ));
    }
    Ok(coverage)
}

#[cfg(not(inventory_verus))]
#[derive(Debug, thiserror::Error)]
pub enum Webs04ReportError {
    #[error("webs04 results exceed the savings recommendation limit")]
    TooManyResults,
    #[error("webs04 result has no exact current report finding")]
    MissingReportFinding,
    #[error("webs04 batch repeats a check and volume")]
    DuplicateResult,
    #[error("unable to allocate webs04 report projection")]
    Allocation,
    #[error(transparent)]
    Savings(#[from] crate::report::csv::savings::SavingsProjectionError),
    #[error(transparent)]
    Input(#[from] crate::report::csv::savings::SavingsInputError),
}

#[cfg(not(inventory_verus))]
pub fn encode_webs04_savings_csv(
    results: &[Finding],
    view: &crate::evidence::view::AssessmentView<'_>,
    safe_report: &crate::report::redaction::ShareSafeReport<'_>,
) -> Result<String, Webs04ReportError> {
    use crate::evidence::view::FindingView;
    use crate::report::csv::savings::{
        MAX_SAVINGS_RECOMMENDATIONS, SavingsRecommendationInput, encode_savings_csv,
    };
    if results.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(Webs04ReportError::TooManyResults);
    }
    let mut recommendations = Vec::<SavingsRecommendationInput<'_>>::new();
    recommendations
        .try_reserve_exact(results.len())
        .map_err(|_| Webs04ReportError::Allocation)?;
    for (position, result) in results.iter().enumerate() {
        if !matches!(result.disposition, Disposition::Finding { .. }) {
            continue;
        }
        if results.iter().take(position).any(|previous| {
            previous.check == result.check
                && previous.volume_id == result.volume_id
                && matches!(previous.disposition, Disposition::Finding { .. })
        }) {
            return Err(Webs04ReportError::DuplicateResult);
        }
        let expected_source = match result.check {
            CheckId::UnderusedIo2Iops => {
                b"ec2:DescribeVolumes+CloudWatch:VolumeReadOps,VolumeWriteOps".as_slice()
            }
            CheckId::UnmountedProvisionedCapacity => {
                b"ec2:DescribeVolumes+guest:filesystem-mounts".as_slice()
            }
        };
        let mut candidates = view.findings().filter(|finding: &FindingView<'_>| {
            finding.finding() == &result.fact
                && finding.finding().rule_id() == result.check.as_str().as_bytes()
                && finding.finding().subject_key() == result.volume_id.as_bytes()
                && finding.finding().period() == result.fact.period()
                && finding.finding().evidence_source() == expected_source
                && finding.resource() == &result.resource
                && finding.resource().id.as_str() == result.volume_id
                && finding.resource().kind.as_str() == "AWS::EC2::Volume"
        });
        let finding = candidates
            .next()
            .ok_or(Webs04ReportError::MissingReportFinding)?;
        if candidates.next().is_some() {
            return Err(Webs04ReportError::MissingReportFinding);
        }
        recommendations.push(SavingsRecommendationInput::new(
            finding,
            None,
            "USD",
            crate::report::csv::savings::BillingPeriod::Monthly,
        )?);
    }
    encode_savings_csv(view, safe_report, &recommendations).map_err(Into::into)
}

#[cfg(not(inventory_verus))]
pub fn evaluate_webs04_report_csv(
    assessment: &Assessment,
    view: &crate::evidence::view::AssessmentView<'_>,
    safe_report: &crate::report::redaction::ShareSafeReport<'_>,
) -> Result<String, Webs04ReportError> {
    encode_webs04_savings_csv(&assessment.findings, view, safe_report)
}

#[cfg(test)]
mod tests;
