use std::collections::TryReserveError;

use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, EvidenceContext, EvidenceReference, FactError,
    Finding, FindingLog, ObservationInput, ReasonCode,
};
use crate::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    ScopeExplanation, ScopeOutcomeEvidence, SectionInput, SectionStatus, ViewBuilder, ViewError,
};
use inventory_core::inventory::{AccountId, Region, ResourceKey, ScopeKey, ScopeOutcome};

#[path = "wcontainers05_signal.rs"]
mod signal;
pub const ORPHAN_LOOKBACK_SECONDS: u64 = 86_400;
pub const CPU_LOOKBACK_SECONDS: u64 = 2_592_000;

pub const CPU_UTILIZATION_THRESHOLD_TENTHS_PERCENT: u16 = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeEvidence {
    Complete,
    Incomplete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalClassification {
    MissingEvidence,
    IncompleteScope,
    InvalidInterval,
    NoMatch,
    Eligible,
}

#[must_use]
pub fn classify_orphan_task_signal(input: signal::OrphanTaskSignalInput) -> SignalClassification {
    map_signal(signal::classify_orphan_task_signal_code(input))
}

fn map_signal(code: u8) -> SignalClassification {
    match code {
        0 => SignalClassification::MissingEvidence,
        1 => SignalClassification::IncompleteScope,
        2 => SignalClassification::InvalidInterval,
        3 => SignalClassification::NoMatch,
        4 => SignalClassification::Eligible,
        _ => SignalClassification::MissingEvidence,
    }
}

#[must_use]
pub fn classify_underutilized_service_signal(
    input: signal::ServiceCpuSignalInput,
) -> SignalClassification {
    map_signal(signal::classify_underutilized_service_signal_code(input))
}

pub const ORPHANED_FARGATE_TASK: &str = "containers.orphaned_fargate_tasks";
pub const UNDERUTILIZED_ECS_CPU: &str = "containers.underutilized_ecs_cpu";
pub const MAX_OBSERVATIONS: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolicyId {
    OrphanedFargateTask,
    UnderutilizedEcsCpu,
}

impl PolicyId {
    #[must_use]
    pub const fn stable_id(self) -> &'static str {
        match self {
            Self::OrphanedFargateTask => ORPHANED_FARGATE_TASK,
            Self::UnderutilizedEcsCpu => UNDERUTILIZED_ECS_CPU,
        }
    }

    #[must_use]
    pub const fn evidence_source(self) -> &'static str {
        match self {
            Self::OrphanedFargateTask => "ecs:ListTasks/DescribeTasks+billing",
            Self::UnderutilizedEcsCpu => "ecs:DescribeTaskDefinition+cloudwatch:GetMetricData",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FargateTask<'a> {
    pub resource: &'a ResourceKey,
    pub evidence_reference: EvidenceReference,
    pub observed_at: u64,
    pub scope: Option<ScopeEvidence>,
    pub running: Option<bool>,
    pub fargate: Option<bool>,
    pub stopped_at: Option<u64>,
    pub billed_ephemeral_resource_id: Option<&'a str>,
    pub resource_task_owned: Option<bool>,
    pub billed_ephemeral_bytes_per_hour: Option<u64>,
    pub continuing_ephemeral_charge: Option<bool>,
    pub owner_verified_continuing_charge: Option<bool>,
    pub ephemeral_data_in_use: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EcsServiceCpu<'a> {
    pub resource: &'a ResourceKey,
    pub evidence_reference: EvidenceReference,
    pub observed_at: u64,
    pub scope: Option<ScopeEvidence>,
    pub cpu_reservation_millicores: Option<u32>,
    pub p95_cpu_tenths_percent: Option<u16>,
    pub metric_window_seconds: Option<u64>,
    pub metric_coverage_complete: Option<bool>,
    pub latency_headroom_required: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observation<'a> {
    FargateTask(FargateTask<'a>),
    EcsServiceCpu(EcsServiceCpu<'a>),
}

impl<'a> Observation<'a> {
    fn identity(self) -> (PolicyId, &'a ResourceKey) {
        match self {
            Self::FargateTask(task) => (PolicyId::OrphanedFargateTask, task.resource),
            Self::EcsServiceCpu(service) => (PolicyId::UnderutilizedEcsCpu, service.resource),
        }
    }

    fn evidence_reference(self) -> EvidenceReference {
        match self {
            Self::FargateTask(task) => task.evidence_reference,
            Self::EcsServiceCpu(service) => service.evidence_reference,
        }
    }

    fn observed_at(self) -> u64 {
        match self {
            Self::FargateTask(task) => task.observed_at,
            Self::EcsServiceCpu(service) => service.observed_at,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingRequiredEvidence,
    IncompleteDependencyScope,
    InvalidObservationInterval,
    ConflictingDuplicateEvidence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    NoMatch,
    Finding { remediation: &'static str },
    NotAssessed(NotAssessedReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment<'a> {
    pub observation: Observation<'a>,
    pub policy_id: &'static str,
    pub subject: &'a str,
    pub evidence_source: &'static str,
    pub observed_at: u64,
    pub decision: Decision,
}

#[derive(Debug, PartialEq, Eq)]
pub enum AssessError {
    TooManyObservations,
    AllocationFailed(TryReserveError),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssessmentReport<'a> {
    pub items: Vec<Assessment<'a>>,
    pub findings: usize,
}

fn result<'a>(observation: &Observation<'a>, decision: &Decision) -> Assessment<'a> {
    let (id, resource) = observation.identity();
    Assessment {
        observation: *observation,
        policy_id: id.stable_id(),
        subject: resource.id.as_str(),
        evidence_source: id.evidence_source(),
        observed_at: observation.observed_at(),
        decision: *decision,
    }
}

fn assess_task<'a>(task: &FargateTask<'a>, now: u64) -> Assessment<'a> {
    let observation = Observation::FargateTask(*task);
    if task.resource.kind.as_str() != "aws::ecs::task" {
        return result(
            &observation,
            &Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence),
        );
    }
    if task.observed_at != now || task.stopped_at.is_some_and(|stopped| stopped > now) {
        return result(
            &observation,
            &Decision::NotAssessed(NotAssessedReason::InvalidObservationInterval),
        );
    }
    match classify_orphan_task_signal(signal::OrphanTaskSignalInput {
        scope_complete: task.scope.map(|scope| scope == ScopeEvidence::Complete),
        running: task.running,
        fargate: task.fargate,
        stopped_at: task.stopped_at,
        resource_nonempty: task
            .billed_ephemeral_resource_id
            .map(|resource| !resource.is_empty()),
        task_owned: task.resource_task_owned,
        billed_bytes_per_hour: task.billed_ephemeral_bytes_per_hour,
        continuing_charge: task.continuing_ephemeral_charge,
        owner_verified_charge: task.owner_verified_continuing_charge,
        data_in_use: task.ephemeral_data_in_use,
        now,
    }) {
        SignalClassification::MissingEvidence => result(
            &observation,
            &Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence),
        ),
        SignalClassification::IncompleteScope => result(
            &observation,
            &Decision::NotAssessed(NotAssessedReason::IncompleteDependencyScope),
        ),
        SignalClassification::InvalidInterval => result(
            &observation,
            &Decision::NotAssessed(NotAssessedReason::InvalidObservationInterval),
        ),
        SignalClassification::NoMatch => result(&observation, &Decision::NoMatch),
        SignalClassification::Eligible => result(
            &observation,
            &Decision::Finding {
                remediation: "owner verifies the continuing resource charge before cleanup",
            },
        ),
    }
}

fn assess_service<'a>(service: &EcsServiceCpu<'a>, now: u64) -> Assessment<'a> {
    let observation = Observation::EcsServiceCpu(*service);
    if service.resource.kind.as_str() != "aws::ecs::service" {
        return result(
            &observation,
            &Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence),
        );
    }
    if service.observed_at != now {
        return result(
            &observation,
            &Decision::NotAssessed(NotAssessedReason::InvalidObservationInterval),
        );
    }
    match classify_underutilized_service_signal(signal::ServiceCpuSignalInput {
        scope_complete: service.scope.map(|scope| scope == ScopeEvidence::Complete),
        reservation: service.cpu_reservation_millicores,
        p95_tenths_percent: service.p95_cpu_tenths_percent,
        window: service.metric_window_seconds,
        complete: service.metric_coverage_complete,
        latency_headroom_required: service.latency_headroom_required,
    }) {
        SignalClassification::MissingEvidence => result(
            &observation,
            &Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence),
        ),
        SignalClassification::IncompleteScope => result(
            &observation,
            &Decision::NotAssessed(NotAssessedReason::IncompleteDependencyScope),
        ),
        SignalClassification::InvalidInterval => result(
            &observation,
            &Decision::NotAssessed(NotAssessedReason::InvalidObservationInterval),
        ),
        SignalClassification::NoMatch => result(&observation, &Decision::NoMatch),
        SignalClassification::Eligible => result(
            &observation,
            &Decision::Finding {
                remediation: "owner reviews the evidenced CPU reservation against complete p95 telemetry",
            },
        ),
    }
}

pub fn assess_current<'a>(
    observations: &[Observation<'a>],
    now: u64,
) -> Result<Vec<Assessment<'a>>, AssessError> {
    if observations.len() > MAX_OBSERVATIONS {
        return Err(AssessError::TooManyObservations);
    }
    let mut output = Vec::new();
    output
        .try_reserve(observations.len())
        .map_err(AssessError::AllocationFailed)?;
    for (index, observation) in observations.iter().copied().enumerate() {
        let identity = observation.identity();
        if observations
            .iter()
            .take(index)
            .any(|prior| prior.identity() == identity)
        {
            continue;
        }
        let conflict = observations
            .iter()
            .copied()
            .enumerate()
            .any(|(other, prior)| {
                other != index && prior.identity() == identity && prior != observation
            });
        let assessment = if conflict {
            result(
                &observation,
                &Decision::NotAssessed(NotAssessedReason::ConflictingDuplicateEvidence),
            )
        } else {
            assess_observation(&observation, now)
        };
        output.push(assessment);
    }
    Ok(output)
}

fn assess_observation<'a>(observation: &Observation<'a>, now: u64) -> Assessment<'a> {
    match observation {
        Observation::FargateTask(task) => assess_task(task, now),
        Observation::EcsServiceCpu(service) => assess_service(service, now),
    }
}

pub fn assess_report<'a>(
    observations: &[Observation<'a>],
    now: u64,
) -> Result<AssessmentReport<'a>, AssessError> {
    let items = assess_current(observations, now)?;
    let findings = items
        .iter()
        .filter(|item| matches!(item.decision, Decision::Finding { .. }))
        .count();
    Ok(AssessmentReport { items, findings })
}

#[derive(Debug, PartialEq, Eq)]
pub enum PublishError {
    Assessment(AssessError),
    InvalidObservationTime,
    InvalidCollectionScope,
    CollectionContextMismatch,
    TooManyFindings,
    MixedAccountRegion,
    DuplicateResource,
    Fact(FactError),
    View(ViewError),
}

impl From<AssessError> for PublishError {
    fn from(error: AssessError) -> Self {
        Self::Assessment(error)
    }
}

impl From<FactError> for PublishError {
    fn from(error: FactError) -> Self {
        Self::Fact(error)
    }
}

impl From<ViewError> for PublishError {
    fn from(error: ViewError) -> Self {
        Self::View(error)
    }
}

const ECS_TASK_COLLECTION_SOURCE: &[u8] = b"ecs:ListTasks/DescribeTasks";
const ECS_CPU_COLLECTION_SOURCE: &[u8] = b"ecs:DescribeTaskDefinition+cloudwatch:GetMetricData";
const TASK_SOURCE_MISSING_REASON: &[u8] =
    b"NotAssessed: the sweep does not collect ecs:ListTasks; no task findings are possible in production";
const TASK_DESCRIPTION_MISSING_REASON: &[u8] =
    b"NotAssessed: the sweep does not collect ecs:DescribeTasks; no task findings are possible in production";
const CPU_DEFINITION_MISSING_REASON: &[u8] =
    b"NotAssessed: the sweep does not collect ecs:DescribeTaskDefinition; no CPU findings are possible in production";
const CPU_METRICS_MISSING_REASON: &[u8] =
    b"NotAssessed: the sweep does not collect cloudwatch:GetMetricData; no CPU findings are possible in production";

pub struct PublishContext<'context, 'scope> {
    pub account: &'context AccountId,
    pub region: &'context Region,
    pub unobserved_scopes: &'scope [ScopeKey],
}

pub fn publish_current<'a>(
    observations: &[Observation<'a>],
    context: &PublishContext<'_, 'a>,
    now: u64,
    finding_log: &'a mut FindingLog,
) -> Result<AssessmentView<'a>, PublishError> {
    if !finding_log.entries().is_empty() {
        return Err(PublishError::TooManyFindings);
    }
    validate_publication_resources(observations, context.account, context.region)?;
    let observed_at_ms = publication_timestamp(now)?;
    let report = assess_report(observations, now)?;
    record_publication_findings(&report, finding_log, observed_at_ms)?;
    let mut builder = ViewBuilder::new();
    add_publication_sections(
        &mut builder,
        observations,
        &report,
        finding_log,
        context,
        observed_at_ms,
    )?;
    Ok(builder.finish())
}

fn validate_publication_resources(
    observations: &[Observation<'_>],
    account: &AccountId,
    region: &Region,
) -> Result<(), PublishError> {
    let Some(first) = observations
        .first()
        .map(|observation| observation.identity().1)
    else {
        return Ok(());
    };
    if first.account != *account || first.region != *region {
        return Err(PublishError::CollectionContextMismatch);
    }
    if observations.iter().any(|observation| {
        let resource = observation.identity().1;
        resource.account != first.account || resource.region != first.region
    }) {
        return Err(PublishError::MixedAccountRegion);
    }
    let mut resources: Vec<_> = observations
        .iter()
        .map(|observation| observation.identity().1)
        .collect();
    resources.sort_unstable();
    if resources
        .iter()
        .zip(resources.iter().skip(1))
        .any(|(left, right)| left == right)
    {
        return Err(PublishError::DuplicateResource);
    }
    Ok(())
}

fn publication_timestamp(now: u64) -> Result<u64, PublishError> {
    now.checked_mul(1_000)
        .filter(|timestamp| i64::try_from(*timestamp).is_ok())
        .ok_or(PublishError::InvalidObservationTime)
}

fn record_publication_findings<'a>(
    report: &AssessmentReport<'a>,
    finding_log: &'a mut FindingLog,
    observed_at_ms: u64,
) -> Result<(), PublishError> {
    if report.findings > crate::evidence::fact::MAX_LOG_ENTRIES {
        return Err(PublishError::TooManyFindings);
    }
    for item in &report.items {
        if matches!(item.decision, Decision::Finding { .. }) {
            finding_log.record_observation(ObservationInput {
                rule_id: item.policy_id.as_bytes(),
                rule_version: b"1",
                subject_key: item.observation.identity().1.id.as_str().as_bytes(),
                evidence_source: item.evidence_source.as_bytes(),
                evidence_reference: item.observation.evidence_reference(),
                period: item.observed_at,
                context: EvidenceContext::known(
                    Eligibility::Eligible,
                    format!(
                        "{}:{}",
                        item.observation.identity().1.account.as_str(),
                        item.observation.identity().1.region.as_str(),
                    )
                    .as_bytes(),
                )?,
                coverage_class: CoverageClass::Partial,
                reason_code: ReasonCode::PartialCoverage,
                observed_at_ms,
                confidence_permille: 1000,
                amount_basis: AmountBasis::Uncertain { usd_micros: 0 },
            })?;
        }
    }
    Ok(())
}

fn add_publication_sections<'a>(
    builder: &mut ViewBuilder<'a>,
    observations: &[Observation<'a>],
    report: &AssessmentReport<'a>,
    finding_log: &'a FindingLog,
    context: &PublishContext<'_, 'a>,
    observed_at_ms: u64,
) -> Result<(), PublishError> {
    if observations.is_empty() {
        add_missing_collector_sections(
            builder,
            context.unobserved_scopes,
            context.account,
            context.region,
            observed_at_ms,
        )?;
    }
    for (section_id, policy) in [
        ("orphaned-fargate-tasks", PolicyId::OrphanedFargateTask),
        ("underutilized-ecs-cpu", PolicyId::UnderutilizedEcsCpu),
    ] {
        add_policy_section(
            builder,
            report,
            finding_log,
            &PolicySection {
                section_id,
                policy,
                observed_at_ms,
            },
        )?;
    }
    Ok(())
}

fn add_missing_collector_sections<'a>(
    builder: &mut ViewBuilder<'a>,
    unobserved_scopes: &'a [ScopeKey],
    account: &AccountId,
    region: &Region,
    observed_at_ms: u64,
) -> Result<(), PublishError> {
    let (list_tasks, describe_tasks, describe_task_definition, get_metric_data) =
        match unobserved_scopes {
            [list, describe, definition, metrics] => (list, describe, definition, metrics),
            _ => return Err(PublishError::InvalidCollectionScope),
        };
    let missing_collectors = [
        (
            "orphaned-fargate-tasks",
            [list_tasks, describe_tasks],
            ["ecs", "ecs"],
            ["ListTasks", "DescribeTasks"],
            [TASK_SOURCE_MISSING_REASON, TASK_DESCRIPTION_MISSING_REASON],
            [ECS_TASK_COLLECTION_SOURCE; 2],
        ),
        (
            "underutilized-ecs-cpu",
            [describe_task_definition, get_metric_data],
            ["ecs", "cloudwatch"],
            ["DescribeTaskDefinition", "GetMetricData"],
            [CPU_DEFINITION_MISSING_REASON, CPU_METRICS_MISSING_REASON],
            [ECS_CPU_COLLECTION_SOURCE; 2],
        ),
    ];
    for (section_id, scopes, services, operations, reasons, sources) in &missing_collectors {
        let section = MissingCollectorSection {
            section_id,
            scopes,
            services,
            operations,
            reasons,
            sources,
            account,
            region,
            observed_at_ms,
        };
        add_missing_collector_section(builder, &section)?;
    }
    Ok(())
}

struct MissingCollectorSection<'a, 'b> {
    section_id: &'static str,
    scopes: &'b [&'a ScopeKey],
    services: &'b [&'a str],
    operations: &'b [&'a str],
    reasons: &'b [&'a [u8]],
    sources: &'b [&'a [u8]],
    account: &'b AccountId,
    region: &'b Region,
    observed_at_ms: u64,
}

fn add_missing_collector_section<'a>(
    builder: &mut ViewBuilder<'a>,
    section: &MissingCollectorSection<'a, '_>,
) -> Result<(), PublishError> {
    validate_missing_collector_scope(section)?;
    let (scope_outcomes, scope_explanations) = build_scope_evidence(section)?;
    builder.add_section(SectionInput {
        id: section.section_id,
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Unknown,
        default_resources: ResourceDenominator::Unknown,
        resource_coverage: &[],
        expected_scopes: ScopeDenominator::Known { expected: 2 },
        scope_outcomes: &scope_outcomes,
        source_links: &[],
        scope_explanations: &scope_explanations,
        observed_at_ms: section.observed_at_ms,
    })?;
    Ok(())
}

fn validate_missing_collector_scope(
    section: &MissingCollectorSection<'_, '_>,
) -> Result<(), PublishError> {
    if section
        .scopes
        .iter()
        .zip(section.services)
        .zip(section.operations)
        .any(|((scope, service), operation)| {
            scope.account() != section.account
                || scope.region() != section.region
                || scope.service().as_str() != *service
                || scope.operation().as_str() != *operation
        })
    {
        return Err(PublishError::InvalidCollectionScope);
    }
    Ok(())
}

fn build_scope_evidence<'a>(
    section: &MissingCollectorSection<'a, '_>,
) -> Result<(Vec<ScopeOutcomeEvidence<'a>>, Vec<ScopeExplanation<'a>>), PublishError> {
    let mut scope_outcomes = Vec::new();
    let mut scope_explanations = Vec::new();
    scope_outcomes
        .try_reserve_exact(section.scopes.len())
        .map_err(|_| PublishError::View(ViewError::Allocation))?;
    scope_explanations
        .try_reserve_exact(section.scopes.len())
        .map_err(|_| PublishError::View(ViewError::Allocation))?;
    for ((scope, source), reason) in section
        .scopes
        .iter()
        .copied()
        .zip(section.sources.iter().copied())
        .zip(section.reasons.iter().copied())
    {
        scope_outcomes.push(ScopeOutcomeEvidence::new(
            scope,
            ScopeOutcome::Unobserved,
            source,
        ));
        scope_explanations.push(ScopeExplanation::new(
            ScopeOutcome::Unobserved,
            scope,
            source,
            reason,
        ));
    }
    Ok((scope_outcomes, scope_explanations))
}

struct PolicySection {
    section_id: &'static str,
    policy: PolicyId,
    observed_at_ms: u64,
}

fn policy_section_items<'a, 'report>(
    report: &'report AssessmentReport<'a>,
    policy: PolicyId,
) -> Vec<&'report Assessment<'a>> {
    report
        .items
        .iter()
        .filter(|item| item.observation.identity().0 == policy)
        .collect()
}

fn policy_resource_coverage<'a>(items: &[&Assessment<'a>]) -> Vec<ResourceCoverageEvidence<'a>> {
    items
        .iter()
        .map(|item| {
            ResourceCoverageEvidence::new(
                item.observation.identity().1,
                Eligibility::Eligible,
                matches!(
                    item.observation,
                    Observation::FargateTask(FargateTask {
                        scope: Some(ScopeEvidence::Complete),
                        ..
                    }) | Observation::EcsServiceCpu(EcsServiceCpu {
                        scope: Some(ScopeEvidence::Complete),
                        ..
                    })
                ),
                item.evidence_source.as_bytes(),
            )
        })
        .collect()
}

fn policy_source_links<'a>(items: &[&Assessment<'a>]) -> Vec<(&'a ResourceKey, &'a [u8])> {
    items
        .iter()
        .map(|item| {
            (
                item.observation.identity().1,
                item.evidence_source.as_bytes(),
            )
        })
        .collect()
}

fn policy_finding_refs(finding_log: &FindingLog, policy: PolicyId) -> Vec<&Finding> {
    finding_log
        .entries()
        .iter()
        .filter(|finding| finding.rule_id() == policy.stable_id().as_bytes())
        .collect()
}

fn add_policy_section<'a>(
    builder: &mut ViewBuilder<'a>,
    report: &AssessmentReport<'a>,
    finding_log: &'a FindingLog,
    section: &PolicySection,
) -> Result<(), PublishError> {
    let section_items = policy_section_items(report, section.policy);
    if section_items.is_empty() {
        return Ok(());
    }
    let resource_coverage = policy_resource_coverage(&section_items);
    let source_links = policy_source_links(&section_items);
    let finding_refs = policy_finding_refs(finding_log, section.policy);
    let eligible = u32::try_from(section_items.len()).map_err(|_| PublishError::TooManyFindings)?;
    let observed = u32::try_from(section_items.len()).map_err(|_| PublishError::TooManyFindings)?;
    builder.add_section(SectionInput {
        id: section.section_id,
        status: SectionStatus::Partial,
        findings: &finding_refs,
        eligible_resources: ResourceDenominator::Known { eligible, observed },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &resource_coverage,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &source_links,
        scope_explanations: &[],
        observed_at_ms: section.observed_at_ms,
    })?;
    Ok(())
}
