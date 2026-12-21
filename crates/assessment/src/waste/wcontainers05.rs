//! Table-driven, current-evidence Containers waste assessment.
//!
//! This is a deterministic transformation: it performs no AWS calls and reads
//! no clock. Callers provide a single current observation instant and exact
//! price evidence. Missing facts stay unknown; hygiene signals alone are never
//! represented as savings. Amounts are projected only after the evidence has
//! passed its policy and quantity checks.

use std::collections::TryReserveError;
#[cfg(inventory_verus)]
use vstd::prelude::*;

pub const ORPHANED_FARGATE_TASK: &str = "wcontainers05.orphaned_fargate_task";
pub const UNDERUTILIZED_ECS_CPU: &str = "wcontainers05.underutilized_ecs_cpu";
pub const CURRENT_PROJECTION_SECONDS: u64 = 30 * 24 * 60 * 60;
#[path = "wcontainers05_signal.rs"]
mod signal;
pub use signal::{
    CPU_LOOKBACK_SECONDS, CPU_UTILIZATION_THRESHOLD_PERCENT, ORPHAN_LOOKBACK_SECONDS,
    ScopeEvidence, SignalClassification, classify_orphan_task_signal,
    classify_underutilized_service_signal,
};
pub const MAX_OBSERVATIONS: usize = 4096;
pub const MAX_PRICE_RECORDS: usize = 4096;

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
            Self::OrphanedFargateTask => "ecs:ListTasks+DescribeTasks+complete-service-scope",
            Self::UnderutilizedEcsCpu => "ecs:DescribeServices+cloudwatch:CPUUtilization",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicySpec {
    pub id: PolicyId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub evidenced_signal: &'static str,
    pub quantity_unit: &'static str,
    pub threshold: &'static str,
    pub lookback_seconds: u64,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

pub const POLICY_TABLE: [PolicySpec; 2] = [
    PolicySpec {
        id: PolicyId::OrphanedFargateTask,
        eligible_kind: "running ECS Fargate task proven unattached to any service",
        aws_source: "ECS ListTasks/DescribeTasks and complete cluster/service dependency scope",
        evidenced_signal: "current RUNNING Fargate task is explicitly unattached and older than the minimum age",
        quantity_unit: "allocated vCPU-milliseconds over a prospective 30-day horizon",
        threshold: "unattached and continuously running for at least 24 hours",
        lookback_seconds: ORPHAN_LOOKBACK_SECONDS,
        exclusions: "unknown/incomplete service scope, stopped task, task protection, or service-attached task",
        remediation: "review ownership and stop the standalone task",
    },
    PolicySpec {
        id: PolicyId::UnderutilizedEcsCpu,
        eligible_kind: "active ECS Fargate service with an evidenced right-size target",
        aws_source: "ECS DescribeServices and complete 14-day CloudWatch CPUUtilization window",
        evidenced_signal: "mean CPU below threshold and a guardrail-approved positive target below current allocation",
        quantity_unit: "reducible allocated vCPU-milliseconds over a prospective 30-day horizon",
        threshold: "mean CPU utilization strictly below 20 percent over at least 14 days",
        lookback_seconds: CPU_LOOKBACK_SECONDS,
        exclusions: "missing metric/scope/target, zero target, active deployment, protection, or failed load guardrail",
        remediation: "review and deploy the evidenced lower service CPU allocation",
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FargateTask<'a> {
    pub subject: &'a str,
    pub region: &'static str,
    pub observed_at: u64,
    pub scope: Option<ScopeEvidence>,
    pub running: Option<bool>,
    pub fargate: Option<bool>,
    /// `Some(false)` is positively observed as not attached to an ECS service.
    pub service_attached: Option<bool>,
    pub started_at: Option<u64>,
    pub allocated_vcpu_milli: Option<u32>,
    /// Allocated memory in MiB as milli-MiB.
    pub allocated_memory_milli_mib: Option<u32>,
    /// `Some(false)` is a fresh, explicit absence of stop protection.
    pub protected: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EcsServiceCpu<'a> {
    pub subject: &'a str,
    /// Explicitly proves this service's capacity is billed as Fargate.
    pub fargate: Option<bool>,
    pub region: &'static str,
    pub observed_at: u64,
    pub scope: Option<ScopeEvidence>,
    pub active_deployment: Option<bool>,
    pub protected: Option<bool>,
    pub guardrails_clear: Option<bool>,
    pub mean_cpu_percent: Option<u8>,
    pub metric_window_seconds: Option<u64>,
    pub allocated_vcpu_milli: Option<u32>,
    /// Lower allocation independently derived from the captured service/task definition.
    pub target_vcpu_milli: Option<u32>,
    /// Minimum safe target from the SLO/load guardrail, independently proven.
    pub minimum_safe_vcpu_milli: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observation<'a> {
    FargateTask(FargateTask<'a>),
    EcsServiceCpu(EcsServiceCpu<'a>),
}

impl Observation<'_> {
    fn identity(self) -> (PolicyId, &str) {
        match self {
            Self::FargateTask(task) => (PolicyId::OrphanedFargateTask, task.subject),
            Self::EcsServiceCpu(service) => (PolicyId::UnderutilizedEcsCpu, service.subject),
        }
    }

    fn region(self) -> &'static str {
        match self {
            Self::FargateTask(task) => task.region,
            Self::EcsServiceCpu(service) => service.region,
        }
    }

    fn observed_at(self) -> u64 {
        match self {
            Self::FargateTask(task) => task.observed_at,
            Self::EcsServiceCpu(service) => service.observed_at,
        }
    }
}

/// Exact price-list dimension requested by this policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceComponent {
    FargateVcpu,
    FargateMemory,
}

/// Resolved On-Demand ECS price-list record. Product family, service, hourly
/// unit, region, currency, dimension and effective interval are all part of the join.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VcpuHourPrice {
    pub sku: &'static str,
    pub service_code: &'static str,
    pub product_family: &'static str,
    pub usage_type: &'static str,
    pub dimension_code: &'static str,
    pub unit: &'static str,
    pub term: &'static str,
    pub region: &'static str,
    pub currency: &'static str,
    /// Inclusive start of this rate's effective interval.
    pub effective_at: u64,
    pub component: PriceComponent,
    pub micro_usd_per_unit_hour: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingRequiredEvidence,
    IncompleteDependencyScope,
    InvalidObservationInterval,
    MissingPrice,
    AmbiguousPrice,
    InvalidPrice,
    ProjectionOverflow,
    InexactProjection,
    ConflictingDuplicateEvidence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Valid fresh evidence disproves this policy's predicate.
    NoMatch,
    /// Matching evidence is not sufficient for an amount, or price join failed.
    NotAssessed(NotAssessedReason),
    /// Eligibility and quantity were proven, then priced from the exact rate.
    Projected {
        monthly_savings_micro_usd: u64,
        vcpu_monthly_micro_usd: u64,
        memory_monthly_micro_usd: Option<u64>,
        currency: &'static str,
        projection_seconds: u64,
        remediation: &'static str,
    },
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
    TooManyPrices,
    AllocationFailed(TryReserveError),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssessmentReport<'a> {
    pub items: Vec<Assessment<'a>>,
    pub total_projected_savings_micro_usd: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReportError {
    Assessment(AssessError),
    SavingsOverflow,
}

/// Build a consuming batch report from the policy's real observation and price inputs.
/// Unpriced and nonmatching outcomes remain visible in `items`; only projected
/// amounts contribute to the checked total.
pub fn assess_report<'a>(
    observations: &[Observation<'a>],
    prices: &[VcpuHourPrice],
    now: u64,
) -> Result<AssessmentReport<'a>, ReportError> {
    let items = assess_current(observations, prices, now).map_err(ReportError::Assessment)?;
    let total_projected_savings_micro_usd = items.iter().try_fold(0_u64, |total, item| {
        let amount = match item.decision {
            Decision::Projected {
                monthly_savings_micro_usd,
                ..
            } => monthly_savings_micro_usd,
            Decision::NoMatch | Decision::NotAssessed(_) => 0,
        };
        total
            .checked_add(amount)
            .ok_or(ReportError::SavingsOverflow)
    })?;
    Ok(AssessmentReport {
        items,
        total_projected_savings_micro_usd,
    })
}

/// Assess bounded observations and return at most one item for each stable
/// policy/subject. Exact duplicates collapse; conflicting duplicates become
/// unknown. Price facts are similarly de-duplicated and ambiguity rejects pricing.
pub fn assess_current<'a>(
    observations: &[Observation<'a>],
    prices: &[VcpuHourPrice],
    now: u64,
) -> Result<Vec<Assessment<'a>>, AssessError> {
    if prices.len() > MAX_PRICE_RECORDS {
        return Err(AssessError::TooManyPrices);
    }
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
            assess_one(observation, prices, now)
        };
        output.push(assessment);
    }
    Ok(output)
}

fn assess_one<'a>(
    observation: Observation<'a>,
    prices: &[VcpuHourPrice],
    now: u64,
) -> Assessment<'a> {
    match observation {
        Observation::FargateTask(task) => assess_task(task, prices, now),
        Observation::EcsServiceCpu(service) => assess_service(service, prices, now),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.decision matches Decision::Projected { .. } ==> task.scope == Some(ScopeEvidence::Complete)
        && task.running == Some(true) && task.fargate == Some(true)
        && task.service_attached == Some(false) && task.protected == Some(false)
        && task.started_at.is_some() && task.allocated_vcpu_milli matches Some(value) && value > 0
        && task.allocated_memory_milli_mib matches Some(value) && value > 0,
))]
fn assess_task<'a>(task: FargateTask<'a>, prices: &[VcpuHourPrice], now: u64) -> Assessment<'a> {
    if task.subject.is_empty() || task.region.is_empty() {
        return result(
            Observation::FargateTask(task),
            Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence),
        );
    }
    if task.observed_at != now {
        return result(
            Observation::FargateTask(task),
            Decision::NotAssessed(NotAssessedReason::InvalidObservationInterval),
        );
    }
    match classify_orphan_task_signal(
        task.scope,
        task.running,
        task.fargate,
        task.service_attached,
        task.started_at,
        task.allocated_vcpu_milli,
        task.allocated_memory_milli_mib,
        task.protected,
        task.observed_at,
        now,
    ) {
        SignalClassification::MissingEvidence => result(
            Observation::FargateTask(task),
            Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence),
        ),
        SignalClassification::IncompleteScope => result(
            Observation::FargateTask(task),
            Decision::NotAssessed(NotAssessedReason::IncompleteDependencyScope),
        ),
        SignalClassification::InvalidInterval => result(
            Observation::FargateTask(task),
            Decision::NotAssessed(NotAssessedReason::InvalidObservationInterval),
        ),
        SignalClassification::NoMatch => result(Observation::FargateTask(task), Decision::NoMatch),
        SignalClassification::Eligible {
            vcpu_milli,
            memory_milli_mib,
        } => project(
            Observation::FargateTask(task),
            u64::from(vcpu_milli),
            memory_milli_mib.map(u64::from),
            prices,
            now,
            "review ownership and stop the standalone task",
        ),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.decision matches Decision::Projected { .. } ==> service.scope == Some(ScopeEvidence::Complete)
        && service.fargate == Some(true) && service.active_deployment == Some(false)
        && service.protected == Some(false) && service.guardrails_clear == Some(true)
        && service.metric_window_seconds matches Some(window) && window >= CPU_LOOKBACK_SECONDS
        && service.mean_cpu_percent matches Some(cpu) && cpu < CPU_UTILIZATION_THRESHOLD_PERCENT
        && service.allocated_vcpu_milli matches Some(allocated)
        && service.target_vcpu_milli matches Some(target) && target > 0 && target < allocated
        && service.minimum_safe_vcpu_milli matches Some(minimum) && target >= minimum,
))]
fn assess_service<'a>(
    service: EcsServiceCpu<'a>,
    prices: &[VcpuHourPrice],
    now: u64,
) -> Assessment<'a> {
    if service.subject.is_empty() || service.region.is_empty() {
        return result(
            Observation::EcsServiceCpu(service),
            Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence),
        );
    }
    if service.observed_at != now {
        return result(
            Observation::EcsServiceCpu(service),
            Decision::NotAssessed(NotAssessedReason::InvalidObservationInterval),
        );
    }
    match classify_underutilized_service_signal(
        service.scope,
        service.fargate,
        service.active_deployment,
        service.protected,
        service.guardrails_clear,
        service.mean_cpu_percent,
        service.metric_window_seconds,
        service.allocated_vcpu_milli,
        service.target_vcpu_milli,
        service.minimum_safe_vcpu_milli,
        service.observed_at,
        now,
    ) {
        SignalClassification::MissingEvidence => result(
            Observation::EcsServiceCpu(service),
            Decision::NotAssessed(NotAssessedReason::MissingRequiredEvidence),
        ),
        SignalClassification::IncompleteScope => result(
            Observation::EcsServiceCpu(service),
            Decision::NotAssessed(NotAssessedReason::IncompleteDependencyScope),
        ),
        SignalClassification::InvalidInterval => result(
            Observation::EcsServiceCpu(service),
            Decision::NotAssessed(NotAssessedReason::InvalidObservationInterval),
        ),
        SignalClassification::NoMatch => {
            result(Observation::EcsServiceCpu(service), Decision::NoMatch)
        }
        SignalClassification::Eligible {
            vcpu_milli,
            memory_milli_mib: None,
        } => project(
            Observation::EcsServiceCpu(service),
            u64::from(vcpu_milli),
            None,
            prices,
            now,
            "review and deploy the evidenced lower service CPU allocation",
        ),
        SignalClassification::Eligible {
            memory_milli_mib: Some(_),
            ..
        } => result(Observation::EcsServiceCpu(service), Decision::NoMatch),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.decision matches Decision::Projected { .. } ==> reducible_vcpu_milli > 0,
))]
fn project<'a>(
    observation: Observation<'a>,
    reducible_vcpu_milli: u64,
    reducible_memory_milli_mib: Option<u64>,
    prices: &[VcpuHourPrice],
    now: u64,
    remediation: &'static str,
) -> Assessment<'a> {
    if reducible_vcpu_milli == 0 {
        return result(observation, Decision::NoMatch);
    }
    let cpu_price = match exact_current_price(
        prices,
        PriceComponent::FargateVcpu,
        observation.region(),
        now,
    ) {
        Ok(price) => price,
        Err(reason) => return result(observation, Decision::NotAssessed(reason)),
    };
    let cpu_numerator = u128::from(reducible_vcpu_milli)
        .checked_mul(u128::from(CURRENT_PROJECTION_SECONDS))
        .and_then(|value| value.checked_mul(u128::from(cpu_price.micro_usd_per_unit_hour)));
    let cpu_denominator = 1000_u128 * 3600;
    let cpu_amount = match cpu_numerator {
        Some(value) if value % cpu_denominator == 0 => value / cpu_denominator,
        Some(_) => {
            return result(
                observation,
                Decision::NotAssessed(NotAssessedReason::InexactProjection),
            );
        }
        None => {
            return result(
                observation,
                Decision::NotAssessed(NotAssessedReason::ProjectionOverflow),
            );
        }
    };
    let memory_amount = match reducible_memory_milli_mib {
        Some(quantity) => {
            let memory_price = match exact_current_price(
                prices,
                PriceComponent::FargateMemory,
                observation.region(),
                now,
            ) {
                Ok(price) => price,
                Err(reason) => {
                    return result(observation, Decision::NotAssessed(reason));
                }
            };
            let numerator = u128::from(quantity)
                .checked_mul(u128::from(CURRENT_PROJECTION_SECONDS))
                .and_then(|value| {
                    value.checked_mul(u128::from(memory_price.micro_usd_per_unit_hour))
                });
            let denominator = 1000_u128 * 1024 * 3600;
            match numerator {
                Some(value) if value % denominator == 0 => value / denominator,
                Some(_) => {
                    return result(
                        observation,
                        Decision::NotAssessed(NotAssessedReason::InexactProjection),
                    );
                }
                None => {
                    return result(
                        observation,
                        Decision::NotAssessed(NotAssessedReason::ProjectionOverflow),
                    );
                }
            }
        }
        None => 0,
    };
    let Some(amount) = cpu_amount
        .checked_add(memory_amount)
        .and_then(|value| u64::try_from(value).ok())
    else {
        return result(
            observation,
            Decision::NotAssessed(NotAssessedReason::ProjectionOverflow),
        );
    };
    let Ok(vcpu_amount) = u64::try_from(cpu_amount) else {
        return result(
            observation,
            Decision::NotAssessed(NotAssessedReason::ProjectionOverflow),
        );
    };
    let memory_amount = match u64::try_from(memory_amount) {
        Ok(value) => value,
        Err(_) => {
            return result(
                observation,
                Decision::NotAssessed(NotAssessedReason::ProjectionOverflow),
            );
        }
    };
    result(
        observation,
        Decision::Projected {
            monthly_savings_micro_usd: amount,
            vcpu_monthly_micro_usd: vcpu_amount,
            memory_monthly_micro_usd: reducible_memory_milli_mib.map(|_| memory_amount),
            currency: "USD",
            projection_seconds: CURRENT_PROJECTION_SECONDS,
            remediation,
        },
    )
}

fn canonical_hour_unit(unit: &str) -> Option<&'static str> {
    ["Hrs", "Hr", "Hours", "Hour"]
        .iter()
        .any(|canonical| unit.eq_ignore_ascii_case(canonical))
        .then_some("Hrs")
}

fn usage_type_matches_region(usage_type: &str, region: &str, component: PriceComponent) -> bool {
    let expected = match region {
        "us-east-1" => "USE1",
        "us-east-2" => "USE2",
        "us-west-1" => "USW1",
        "us-west-2" => "USW2",
        "af-south-1" => "AFS1",
        "ap-east-1" => "APE1",
        "ap-east-2" => "APE2",
        "ap-northeast-1" => "APN1",
        "ap-northeast-2" => "APN2",
        "ap-northeast-3" => "APN3",
        "ap-southeast-1" => "APS1",
        "ap-southeast-2" => "APS2",
        "ap-south-1" => "APS3",
        "ap-southeast-3" => "APS4",
        "ap-south-2" => "APS5",
        "ap-southeast-4" => "APS6",
        "ap-southeast-5" => "APS7",
        "ap-southeast-6" => "APS8",
        "ap-southeast-7" => "APS9",
        "ca-central-1" => "CAN1",
        "ca-west-1" => "CAN2",
        "cn-north-1" => "CNN1",
        "cn-northwest-1" => "CNN2",
        "eu-central-1" => "EUC1",
        "eu-central-2" => "EUC2",
        "eu-north-1" => "EUN1",
        "eu-south-1" => "EUS1",
        "eu-south-2" => "EUS2",
        "eu-west-1" => "EUW1",
        "eu-west-2" => "EUW2",
        "eu-west-3" => "EUW3",
        "il-central-1" => "ILC1",
        "me-central-1" => "MEC1",
        "me-south-1" => "MES1",
        "mx-central-1" => "MXC1",
        "sa-east-1" => "SAE1",
        "us-gov-west-1" => "UGW1",
        "us-gov-east-1" => "UGE1",
        _ => return false,
    };
    let (family, suffix) = match component {
        PriceComponent::FargateVcpu => ("Fargate-vCPU-Hours", ":perCPU"),
        PriceComponent::FargateMemory => ("Fargate-GB-Hours", ":perGB"),
    };
    usage_type
        .strip_prefix(expected)
        .and_then(|tail| tail.strip_prefix('-'))
        .and_then(|tail| tail.strip_prefix(family))
        .is_some_and(|tail| tail == suffix)
}

fn price_matches_scope(
    price: &VcpuHourPrice,
    component: PriceComponent,
    region: &str,
    now: u64,
) -> bool {
    let dimension = match component {
        PriceComponent::FargateVcpu => "per vCPU-hour",
        PriceComponent::FargateMemory => "per GB-hour",
    };
    price.region == region
        && usage_type_matches_region(price.usage_type, price.region, component)
        && price.effective_at <= now
        && price.component == component
        && price.currency == "USD"
        && price.service_code == "AmazonECS"
        && price.product_family == "Compute Instance"
        && price.term == "OnDemand"
        && canonical_hour_unit(price.unit).is_some()
        && price.dimension_code == dimension
        && price.micro_usd_per_unit_hour > 0
}

fn exact_current_price(
    prices: &[VcpuHourPrice],
    component: PriceComponent,
    region: &str,
    now: u64,
) -> Result<VcpuHourPrice, NotAssessedReason> {
    let mut selected: Option<VcpuHourPrice> = None;
    for price in prices
        .iter()
        .filter(|price| price_matches_scope(price, component, region, now))
    {
        let superseded = prices.iter().any(|other| {
            other.sku == price.sku
                && other.effective_at > price.effective_at
                && price_matches_scope(other, component, region, now)
        });

        if superseded {
            continue;
        }
        match selected {
            None => selected = Some(*price),
            Some(existing)
                if existing.sku == price.sku
                    && existing.effective_at == price.effective_at
                    && existing.service_code == price.service_code
                    && existing.product_family == price.product_family
                    && existing.usage_type == price.usage_type
                    && existing.component == price.component
                    && existing.dimension_code == price.dimension_code
                    && canonical_hour_unit(existing.unit) == canonical_hour_unit(price.unit)
                    && existing.term == price.term
                    && existing.micro_usd_per_unit_hour == price.micro_usd_per_unit_hour => {}
            Some(_) => return Err(NotAssessedReason::AmbiguousPrice),
        }
    }
    selected.ok_or(NotAssessedReason::MissingPrice)
}

fn result<'a>(observation: Observation<'a>, decision: Decision) -> Assessment<'a> {
    let (id, subject) = observation.identity();
    Assessment {
        observation,
        policy_id: id.stable_id(),
        subject,
        evidence_source: id.evidence_source(),
        observed_at: observation.observed_at(),
        decision,
    }
}

#[cfg(test)]
mod projection_tests {
    use super::*;

    const NOW: u64 = 2_000_000_000;
    use proptest::prelude::*;
    use proptest::test_runner::{Config as ProptestConfig, RngSeed};

    const PRICE: VcpuHourPrice = VcpuHourPrice {
        sku: "ecs-fargate-cpu-offer-1",
        service_code: "AmazonECS",
        product_family: "Compute Instance",
        usage_type: "USE1-Fargate-vCPU-Hours:perCPU",
        dimension_code: "per vCPU-hour",
        unit: "Hrs",
        term: "OnDemand",
        region: "us-east-1",
        currency: "USD",
        effective_at: NOW,
        component: PriceComponent::FargateVcpu,
        micro_usd_per_unit_hour: 1_000_000,
    };

    proptest! {
        #![proptest_config(ProptestConfig {
            cases: 32,
            rng_seed: RngSeed::Fixed(50_519_205),
            ..ProptestConfig::default()
        })]

        #[test]
        fn public_assessment_preserves_each_mixed_policy_id(kinds in prop::collection::vec(any::<bool>(), 1..=12)) {
            let subjects: Vec<String> = (0..kinds.len())
                .map(|index| format!("generated-subject-{index}"))
                .collect();
            let observations: Vec<Observation<'_>> = kinds
                .iter()
                .zip(&subjects)
                .map(|(is_task, subject)| {
                    if *is_task {
                        Observation::FargateTask(FargateTask {
                            subject,
                            region: "us-east-1",
                            observed_at: NOW,
                            scope: Some(ScopeEvidence::Complete),
                            running: Some(true),
                            fargate: Some(true),
                            service_attached: Some(false),
                            started_at: Some(NOW - ORPHAN_LOOKBACK_SECONDS),
                            allocated_vcpu_milli: Some(1000),
                            allocated_memory_milli_mib: Some(1_024_000),
                            protected: Some(false),
                        })
                    } else {
                        Observation::EcsServiceCpu(EcsServiceCpu {
                            subject,
                            fargate: Some(true),
                            region: "us-east-1",
                            observed_at: NOW,
                            scope: Some(ScopeEvidence::Complete),
                            active_deployment: Some(false),
                            protected: Some(false),
                            guardrails_clear: Some(true),
                            mean_cpu_percent: Some(19),
                            metric_window_seconds: Some(CPU_LOOKBACK_SECONDS),
                            allocated_vcpu_milli: Some(2000),
                            target_vcpu_milli: Some(1000),
                            minimum_safe_vcpu_milli: Some(1000),
                        })
                    }
                })
                .collect();
            let prices = [PRICE, VcpuHourPrice {
                sku: "ecs-fargate-memory-offer-1",
                service_code: "AmazonECS",
                product_family: "Compute Instance",
                usage_type: "USE1-Fargate-GB-Hours:perGB",
                dimension_code: "per GB-hour",
                unit: "Hrs",
                term: "OnDemand",
                region: "us-east-1",
                currency: "USD",
                effective_at: NOW,
                component: PriceComponent::FargateMemory,
                micro_usd_per_unit_hour: 1_000_000,
            }];

            let assessments = match assess_current(&observations, &prices, NOW) {
                Ok(assessments) => assessments,
                Err(error) => {
                    return Err(proptest::test_runner::TestCaseError::fail(format!(
                        "bounded generated observations were rejected: {error:?}"
                    )));
                }
            };
            let report = match assess_report(&observations, &prices, NOW) {
                Ok(report) => report,
                Err(error) => {
                    return Err(proptest::test_runner::TestCaseError::fail(format!(
                        "bounded generated observations did not produce a report: {error:?}"
                    )));
                }
            };
            prop_assert_eq!(assessments.len(), kinds.len());
            prop_assert_eq!(report.items.len(), kinds.len());
            for (index, is_task) in kinds.iter().enumerate() {
                let expected_id = if *is_task {
                    "wcontainers05.orphaned_fargate_task"
                } else {
                    "wcontainers05.underutilized_ecs_cpu"
                };
                let expected_subject = format!("generated-subject-{index}");
                let current = match assessments.get(index) {
                    Some(current) => current,
                    None => {
                        return Err(proptest::test_runner::TestCaseError::fail(
                            "assessment omitted a unique input identity",
                        ));
                    }
                };
                let reported = match report.items.get(index) {
                    Some(reported) => reported,
                    None => {
                        return Err(proptest::test_runner::TestCaseError::fail(
                            "report omitted a unique input identity",
                        ));
                    }
                };
                prop_assert_eq!(current.policy_id, expected_id);
                prop_assert_eq!(reported.policy_id, expected_id);
                prop_assert_eq!(current.subject, expected_subject.as_str());
                prop_assert_eq!(reported.subject, expected_subject.as_str());
                prop_assert!(matches!(current.decision, Decision::Projected { .. }));
                prop_assert!(matches!(reported.decision, Decision::Projected { .. }));
            }
        }
    }

    #[test]
    fn zero_reducible_cpu_is_not_projected_even_with_valid_price() {
        let assessment = project(
            Observation::EcsServiceCpu(EcsServiceCpu {
                subject: "service/zero",
                fargate: Some(true),
                region: "us-east-1",
                observed_at: NOW,
                scope: Some(ScopeEvidence::Complete),
                active_deployment: Some(false),
                protected: Some(false),
                guardrails_clear: Some(true),
                mean_cpu_percent: Some(19),
                metric_window_seconds: Some(CPU_LOOKBACK_SECONDS),
                allocated_vcpu_milli: Some(1000),
                target_vcpu_milli: Some(1000),
                minimum_safe_vcpu_milli: Some(1000),
            }),
            0,
            None,
            &[PRICE],
            NOW,
            "review and deploy the evidenced lower service CPU allocation",
        );
        assert_eq!(assessment.decision, Decision::NoMatch);
    }
}
