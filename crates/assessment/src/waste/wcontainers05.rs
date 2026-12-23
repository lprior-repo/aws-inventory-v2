use std::collections::TryReserveError;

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

pub fn classify_orphan_task_signal(
    scope: Option<ScopeEvidence>,
    running: Option<bool>,
    fargate: Option<bool>,
    stopped_at: Option<u64>,
    resource: Option<&str>,
    task_owned: Option<bool>,
    billed_bytes_per_hour: Option<u64>,
    continuing_charge: Option<bool>,
    owner_verified_charge: Option<bool>,
    data_in_use: Option<bool>,
    now: u64,
) -> SignalClassification {
    map_orphan_signal(signal::classify_orphan_task_signal_code(
        scope.map(|value| value == ScopeEvidence::Complete),
        running,
        fargate,
        stopped_at,
        resource,
        task_owned,
        billed_bytes_per_hour,
        continuing_charge,
        owner_verified_charge,
        data_in_use,
        now,
    ))
}

fn map_orphan_signal(code: u8) -> SignalClassification {
    match code {
        0 => SignalClassification::MissingEvidence,
        1 => SignalClassification::IncompleteScope,
        2 => SignalClassification::InvalidInterval,
        3 => SignalClassification::NoMatch,
        4 => SignalClassification::Eligible,
        _ => SignalClassification::MissingEvidence,
    }
}

fn map_service_signal(code: u8) -> SignalClassification {
    match code {
        0 => SignalClassification::MissingEvidence,
        1 => SignalClassification::IncompleteScope,
        2 => SignalClassification::InvalidInterval,
        3 => SignalClassification::NoMatch,
        4 => SignalClassification::Eligible,
        _ => SignalClassification::MissingEvidence,
    }
}

pub fn classify_underutilized_service_signal(
    scope: Option<ScopeEvidence>,
    reservation: Option<u32>,
    p95_tenths_percent: Option<u16>,
    window: Option<u64>,
    complete: Option<bool>,
    latency_headroom_required: Option<bool>,
) -> SignalClassification {
    map_service_signal(signal::classify_underutilized_service_signal_code(
        scope.map(|value| value == ScopeEvidence::Complete),
        reservation,
        p95_tenths_percent,
        window,
        complete,
        latency_headroom_required,
    ))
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
    pub const fn stable_id(self) -> &'static str {
        match self {
            Self::OrphanedFargateTask => ORPHANED_FARGATE_TASK,
            Self::UnderutilizedEcsCpu => UNDERUTILIZED_ECS_CPU,
        }
    }

    pub const fn evidence_source(self) -> &'static str {
        match self {
            Self::OrphanedFargateTask => "ecs:ListTasks/DescribeTasks+billing",
            Self::UnderutilizedEcsCpu => "ecs:DescribeTaskDefinition+cloudwatch:GetMetricData",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FargateTask<'a> {
    pub subject: &'a str,
    pub region: &'a str,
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
    pub subject: &'a str,
    pub region: &'a str,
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
    fn identity(self) -> (PolicyId, &'a str, &'a str) {
        match self {
            Self::FargateTask(task) => (PolicyId::OrphanedFargateTask, task.region, task.subject),
            Self::EcsServiceCpu(service) => (
                PolicyId::UnderutilizedEcsCpu,
                service.region,
                service.subject,
            ),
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

fn result<'a>(observation: Observation<'a>, decision: Decision) -> Assessment<'a> {
    let (id, _, subject) = observation.identity();
    Assessment {
        observation,
        policy_id: id.stable_id(),
        subject,
        evidence_source: id.evidence_source(),
        observed_at: observation.observed_at(),
        decision,
    }
}

fn assess_task(task: FargateTask<'_>, now: u64) -> Assessment<'_> {
    let observation = Observation::FargateTask(task);
    if task.subject.is_empty() || task.region.is_empty() {
        return result(
            observation,
            Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence),
        );
    }
    if task.observed_at != now || task.stopped_at.is_some_and(|stopped| stopped > now) {
        return result(
            observation,
            Decision::NotAssessed(NotAssessedReason::InvalidObservationInterval),
        );
    }
    match classify_orphan_task_signal(
        task.scope,
        task.running,
        task.fargate,
        task.stopped_at,
        task.billed_ephemeral_resource_id,
        task.resource_task_owned,
        task.billed_ephemeral_bytes_per_hour,
        task.continuing_ephemeral_charge,
        task.owner_verified_continuing_charge,
        task.ephemeral_data_in_use,
        now,
    ) {
        SignalClassification::MissingEvidence => result(
            observation,
            Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence),
        ),
        SignalClassification::IncompleteScope => result(
            observation,
            Decision::NotAssessed(NotAssessedReason::IncompleteDependencyScope),
        ),
        SignalClassification::InvalidInterval => result(
            observation,
            Decision::NotAssessed(NotAssessedReason::InvalidObservationInterval),
        ),
        SignalClassification::NoMatch => result(observation, Decision::NoMatch),
        SignalClassification::Eligible => result(
            observation,
            Decision::Finding {
                remediation: "owner verifies the continuing resource charge before cleanup",
            },
        ),
    }
}

fn assess_service(service: EcsServiceCpu<'_>, now: u64) -> Assessment<'_> {
    let observation = Observation::EcsServiceCpu(service);
    if service.subject.is_empty() || service.region.is_empty() {
        return result(
            observation,
            Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence),
        );
    }
    if service.observed_at != now {
        return result(
            observation,
            Decision::NotAssessed(NotAssessedReason::InvalidObservationInterval),
        );
    }
    match classify_underutilized_service_signal(
        service.scope,
        service.cpu_reservation_millicores,
        service.p95_cpu_tenths_percent,
        service.metric_window_seconds,
        service.metric_coverage_complete,
        service.latency_headroom_required,
    ) {
        SignalClassification::MissingEvidence => result(
            observation,
            Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence),
        ),
        SignalClassification::IncompleteScope => result(
            observation,
            Decision::NotAssessed(NotAssessedReason::IncompleteDependencyScope),
        ),
        SignalClassification::InvalidInterval => result(
            observation,
            Decision::NotAssessed(NotAssessedReason::InvalidObservationInterval),
        ),
        SignalClassification::NoMatch => result(observation, Decision::NoMatch),
        SignalClassification::Eligible => result(
            observation,
            Decision::Finding {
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
                observation,
                Decision::NotAssessed(NotAssessedReason::ConflictingDuplicateEvidence),
            )
        } else {
            match observation {
                Observation::FargateTask(task) => assess_task(task, now),
                Observation::EcsServiceCpu(service) => assess_service(service, now),
            }
        };
        output.push(assessment);
    }
    Ok(output)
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
