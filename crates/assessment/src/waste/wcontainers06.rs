#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::micros;
use crate::evidence::fact::EvidenceReference;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    UnderutilizedEcsMemory,
    ExcessDesiredMinimum,
}

impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::UnderutilizedEcsMemory => "containers.underutilized_ecs_memory",
            CheckId::ExcessDesiredMinimum => "containers.excess_desired_minimum",
        }
    }

    pub const fn finding_source(&self) -> &'static [u8] {
        match self {
            CheckId::UnderutilizedEcsMemory => {
                b"ecs:DescribeTaskDefinition+cloudwatch:GetMetricData"
            }
            CheckId::ExcessDesiredMinimum => b"ecs:DescribeServices/ListTasks+schedule",
        }
    }

    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::UnderutilizedEcsMemory => (
                "ecs:DescribeTaskDefinition+cloudwatch:GetMetricData",
                "MiB-month",
            ),
            CheckId::ExcessDesiredMinimum => {
                ("ecs:DescribeServices/ListTasks+schedule", "task-month")
            }
        }
    }

    pub const fn signal(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::UnderutilizedEcsMemory => (
                "EcsService",
                "requested memory and complete 30-day p95 memory samples",
            ),
            CheckId::ExcessDesiredMinimum => (
                "EcsService",
                "desired count at or above minimum while complete 30-day schedule has no active period",
            ),
        }
    }

    pub const fn remediation(&self) -> &'static str {
        match self {
            CheckId::UnderutilizedEcsMemory => {
                "right-size the ECS task definition memory reservation after a memory stress test"
            }
            CheckId::ExcessDesiredMinimum => {
                "review the service minimum and schedule against service policy before lowering the desired count to the observed running peak"
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    EcsService,
    EcsCluster,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainersEvidence {
    pub assessment_observed_at_ms: i64,
    pub resource_kind: ResourceKind,
    pub memory_observed: bool,
    pub provisioned_memory_mib: i128,
    pub observed_memory_mib: i128,
    pub tasks_observed: bool,
    pub minimum_maintained: bool,
    pub desired_count: i128,
    pub minimum_count: i128,
    pub workload_active_periods: i128,
    pub oom_headroom_mib: i128,
    pub deployment_floor_tasks: i128,
    pub failover_floor_tasks: i128,
    pub scaling_floor_tasks: i128,
    pub period: u64,
    pub observation_started_at_ms: i64,
    pub observation_ended_at_ms: i64,
    pub evidence_reference: EvidenceReference,
    pub age_days: i128,
    pub protected: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainersPolicy {
    pub memory_threshold: i128,
    pub desired_threshold: i128,
    pub retention_days: i128,
}

impl ContainersPolicy {
    pub const fn default_policy() -> Self {
        Self {
            memory_threshold: 10,
            desired_threshold: 20,
            retention_days: 30,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(memory_has_rate: bool, task_has_rate: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainersRates {
    #[cfg_attr(flux, flux::field(Option<i128>[memory_has_rate]))]
    pub memory_per_mib_month: Option<i128>,
    #[cfg_attr(flux, flux::field(Option<i128>[task_has_rate]))]
    pub task_per_task_month: Option<i128>,
}

impl ContainersRates {
    pub const fn unresolved() -> Self {
        Self {
            memory_per_mib_month: None,
            task_per_task_month: None,
        }
    }
}

#[cfg(any(test, kani, inventory_verus))]
impl ContainersRates {
    pub const fn resolved(memory_per_mib_month: i128, task_per_task_month: i128) -> Self {
        Self {
            memory_per_mib_month: Some(memory_per_mib_month),
            task_per_task_month: Some(task_per_task_month),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingRate,
    MissingObservation,
    InvalidPolicy,
    ArithmeticOverflow,
    ConflictingEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { monthly_cost: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainersInput {
    pub subject_id: String,
    pub account_id: String,
    pub region: String,
    pub check: CheckId,
    pub evidence: ContainersEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainersResult {
    pub subject_id: String,
    pub account_id: String,
    pub region: String,
    pub period: u64,
    pub check: CheckId,
    pub evidence: ContainersEvidence,
    pub classification: Classification,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainersRequest {
    pub inputs: Vec<ContainersInput>,
    pub rates: ContainersRates,
    pub policy: ContainersPolicy,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainersAssessment {
    state: ContainersAssessmentState,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
enum ContainersAssessmentState {
    Total {
        items: Vec<ContainersResult>,
        priced_total_monthly_savings: i128,
        publication: Vec<ContainersResult>,
    },
    Overflow {
        items: Vec<ContainersResult>,
    },
}

impl ContainersAssessment {
    pub(super) fn total_state(&self) -> Option<(&[ContainersResult], &[ContainersResult])> {
        match &self.state {
            ContainersAssessmentState::Total {
                items, publication, ..
            } => Some((items, publication)),
            ContainersAssessmentState::Overflow { .. } => None,
        }
    }

    pub fn items(&self) -> &[ContainersResult] {
        match &self.state {
            ContainersAssessmentState::Total { items, .. }
            | ContainersAssessmentState::Overflow { items } => items,
        }
    }

    pub fn publication(&self) -> &[ContainersResult] {
        match &self.state {
            ContainersAssessmentState::Total { publication, .. } => publication,
            ContainersAssessmentState::Overflow { .. } => &[],
        }
    }

    pub fn priced_total_monthly_savings(&self) -> Option<i128> {
        match &self.state {
            ContainersAssessmentState::Total {
                priced_total_monthly_savings,
                ..
            } => Some(*priced_total_monthly_savings),
            ContainersAssessmentState::Overflow { .. } => None,
        }
    }

    pub const fn overflowed(&self) -> bool {
        matches!(&self.state, ContainersAssessmentState::Overflow { .. })
    }
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn rates_fixture() -> ContainersRates {
    ContainersRates { memory_per_mib_month: Some(1), task_per_task_month: Some(10) }
}

pub open spec fn rates_unresolved() -> ContainersRates {
    ContainersRates { memory_per_mib_month: None, task_per_task_month: None }
}

pub open spec fn policy_default() -> ContainersPolicy {
    ContainersPolicy { memory_threshold: 10, desired_threshold: 20, retention_days: 30 }
}

pub open spec fn effective_minimum_tasks_spec(ev: ContainersEvidence) -> int {
    let minimum = ev.minimum_count as int;
    let minimum = if ev.deployment_floor_tasks as int > minimum {
        ev.deployment_floor_tasks as int
    } else {
        minimum
    };
    let minimum = if ev.failover_floor_tasks as int > minimum {
        ev.failover_floor_tasks as int
    } else {
        minimum
    };
    let minimum = if ev.scaling_floor_tasks as int > minimum {
        ev.scaling_floor_tasks as int
    } else {
        minimum
    };
    minimum
}

pub open spec fn gate_quantity(check: CheckId, ev: ContainersEvidence) -> int {
    match check {
        CheckId::UnderutilizedEcsMemory => {
            let reclaimable = ev.provisioned_memory_mib as int - ev.observed_memory_mib as int;
            let net = reclaimable - ev.oom_headroom_mib as int;
            if net < 0 {
                0
            } else {
                net
            }
        }
        CheckId::ExcessDesiredMinimum => {
            ev.desired_count as int - effective_minimum_tasks_spec(ev)
        }
    }
}

pub open spec fn observation_predicate(check: CheckId, ev: ContainersEvidence) -> bool {
    match check {
        CheckId::UnderutilizedEcsMemory => ev.memory_observed
            && ev.provisioned_memory_mib > 0
            && ev.observed_memory_mib <= ev.provisioned_memory_mib / 4,
        CheckId::ExcessDesiredMinimum => ev.tasks_observed
            && ev.minimum_maintained
            && ev.desired_count >= effective_minimum_tasks_spec(ev)
            && ev.workload_active_periods == 0,
    }
}

pub open spec fn gate_rate(check: CheckId, rates: ContainersRates) -> Option<int> {
    match check {
        CheckId::UnderutilizedEcsMemory => match rates.memory_per_mib_month {
            None => None,
            Some(rate) => Some(rate as int),
        },
        CheckId::ExcessDesiredMinimum => match rates.task_per_task_month {
            None => None,
            Some(rate) => Some(rate as int),
        },
    }
}

pub open spec fn gate_threshold(check: CheckId, policy: ContainersPolicy) -> int {
    match check {
        CheckId::UnderutilizedEcsMemory => policy.memory_threshold as int,
        CheckId::ExcessDesiredMinimum => policy.desired_threshold as int,
    }
}

pub open spec fn observation_present(check: CheckId, ev: ContainersEvidence) -> bool {
    match check {
        CheckId::UnderutilizedEcsMemory => ev.memory_observed,
        CheckId::ExcessDesiredMinimum => ev.tasks_observed,
    }
}

pub open spec fn resource_kind_is_ecs_service(kind: ResourceKind) -> bool {
    match kind {
        ResourceKind::EcsService => true,
        ResourceKind::EcsCluster => false,
    }
}

pub open spec fn observation_window_covers(ev: ContainersEvidence, _policy: ContainersPolicy) -> bool {
    flux_core::observation_interval_covers_spec(
        ev.observation_started_at_ms,
        ev.observation_ended_at_ms,
        30,
    )
        && ev.assessment_observed_at_ms >= ev.observation_ended_at_ms
        && ev.assessment_observed_at_ms as i128 - ev.observation_ended_at_ms as i128
            <= 86_400_000
}

pub open spec fn quantity_non_negative(check: CheckId, ev: ContainersEvidence) -> bool {
    match check {
        CheckId::UnderutilizedEcsMemory => ev.provisioned_memory_mib > 0
            && ev.observed_memory_mib >= 0
            && ev.oom_headroom_mib >= 0,
        CheckId::ExcessDesiredMinimum => ev.desired_count >= 0
            && ev.minimum_count >= 0
            && ev.workload_active_periods >= 0
            && ev.deployment_floor_tasks >= 0
            && ev.failover_floor_tasks >= 0
            && ev.scaling_floor_tasks >= 0,
    }
}

pub open spec fn rate_model(rate: Option<i128>) -> Option<int> {
    match rate {
        None => None,
        Some(value) => Some(value as int),
    }
}

pub open spec fn threshold_model(cost: int, threshold: int, result: Classification) -> bool {
    match result {
        Classification::Priced { monthly_savings } => monthly_savings as int == cost && cost > 0
            && cost >= threshold,
        Classification::BelowThreshold { monthly_cost } => monthly_cost as int == cost && (cost <= 0
            || cost < threshold),
        _ => false,
    }
}

pub open spec fn either_side(cost: int, threshold: int) -> bool {
    (cost > 0 && cost >= threshold) || (cost <= 0 || cost < threshold)
}

pub open spec fn priced_gate_model(
    quantity: int,
    rate: Option<int>,
    threshold: int,
    result: Classification,
) -> bool {
    if quantity < 0 {
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        match rate {
            None => result == Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(r) if r < 0 => result == Classification::NotAssessed(
                NotAssessedReason::InvalidRate,
            ),
            Some(r) if quantity * r > i128::MAX as int || quantity * r < i128::MIN as int => result
                == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            Some(r) => threshold_model(quantity * r, threshold, result),
        }
    }
}

pub open spec fn classify_model(
    check: CheckId,
    ev: ContainersEvidence,
    policy: ContainersPolicy,
    rates: ContainersRates,
    result: Classification,
) -> bool {
    if ev.age_days < 0 {
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if policy.retention_days < 0 {
        result == Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if ev.age_days < policy.retention_days || ev.protected {
        result == Classification::NotEligible
    } else if ev.resource_kind != ResourceKind::EcsService {
        result == Classification::NotEligible
    } else if !quantity_non_negative(check, ev) {
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if !observation_present(check, ev) || !observation_window_covers(ev, policy) {
        result == Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else if !observation_predicate(check, ev) {
        result == Classification::NotEligible
    } else if gate_threshold(check, policy) < 0 {
        result == Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if gate_quantity(check, ev) < 0 {
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        priced_gate_model(
            gate_quantity(check, ev),
            gate_rate(check, rates),
            gate_threshold(check, policy),
            result,
        )
    }
}

}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == resource_kind_is_ecs_service(kind),
))]
fn resource_kind_is_ecs_service_exec(kind: ResourceKind) -> bool {
    matches!(kind, ResourceKind::EcsService)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == observation_present(check, ev),
))]
fn observation_present_exec(check: CheckId, ev: ContainersEvidence) -> bool {
    match check {
        CheckId::UnderutilizedEcsMemory => ev.memory_observed,
        CheckId::ExcessDesiredMinimum => ev.tasks_observed,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == quantity_non_negative(check, ev),
))]
fn quantity_non_negative_exec(check: CheckId, ev: ContainersEvidence) -> bool {
    match check {
        CheckId::UnderutilizedEcsMemory => {
            ev.provisioned_memory_mib > 0 && ev.observed_memory_mib >= 0 && ev.oom_headroom_mib >= 0
        }
        CheckId::ExcessDesiredMinimum => {
            ev.desired_count >= 0
                && ev.minimum_count >= 0
                && ev.workload_active_periods >= 0
                && ev.deployment_floor_tasks >= 0
                && ev.failover_floor_tasks >= 0
                && ev.scaling_floor_tasks >= 0
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result as int == effective_minimum_tasks_spec(ev),
))]
const fn effective_minimum_tasks(ev: ContainersEvidence) -> i128 {
    let mut minimum = ev.minimum_count;
    if ev.deployment_floor_tasks > minimum {
        minimum = ev.deployment_floor_tasks;
    }
    if ev.failover_floor_tasks > minimum {
        minimum = ev.failover_floor_tasks;
    }
    if ev.scaling_floor_tasks > minimum {
        minimum = ev.scaling_floor_tasks;
    }
    minimum
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == observation_predicate(check, ev),
))]
fn observation_predicate_exec(check: CheckId, ev: ContainersEvidence) -> bool {
    match check {
        CheckId::UnderutilizedEcsMemory => {
            ev.memory_observed
                && ev.provisioned_memory_mib > 0
                && ev.observed_memory_mib <= ev.provisioned_memory_mib / 4
        }
        CheckId::ExcessDesiredMinimum => {
            ev.tasks_observed
                && ev.minimum_maintained
                && ev.desired_count >= effective_minimum_tasks(ev)
                && ev.workload_active_periods == 0
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == observation_window_covers(ev, _policy),
))]
fn observation_window_covers_exec(ev: ContainersEvidence, _policy: ContainersPolicy) -> bool {
    let interval_covers = flux_core::observation_interval_covers(
        ev.observation_started_at_ms,
        ev.observation_ended_at_ms,
        30,
    );
    let observation_is_fresh = match ev
        .assessment_observed_at_ms
        .checked_sub(ev.observation_ended_at_ms)
    {
        Some(elapsed) => {
            ev.assessment_observed_at_ms >= ev.observation_ended_at_ms && elapsed <= 86_400_000
        }
        None => false,
    };
    interval_covers && observation_is_fresh
}

#[path = "wcontainers06/flux_core.rs"]
mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    classify_model(check, ev, policy, rates, result),
))]
#[cfg_attr(
    flux,
    flux::sig(fn(check: CheckId, ev: ContainersEvidence, policy: ContainersPolicy, rates: ContainersRates) -> Classification)
)]
pub fn classify(
    check: CheckId,
    ev: ContainersEvidence,
    policy: ContainersPolicy,
    rates: ContainersRates,
) -> Classification {
    if ev.age_days < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if policy.retention_days < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    if ev.age_days < policy.retention_days || ev.protected {
        return Classification::NotEligible;
    }
    if !resource_kind_is_ecs_service_exec(ev.resource_kind) {
        return Classification::NotEligible;
    }
    if !quantity_non_negative_exec(check, ev) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if !observation_present_exec(check, ev) || !observation_window_covers_exec(ev, policy) {
        return Classification::NotAssessed(NotAssessedReason::MissingObservation);
    }
    if !observation_predicate_exec(check, ev) {
        return Classification::NotEligible;
    }
    match check {
        CheckId::UnderutilizedEcsMemory => classify_memory(ev, policy, rates),
        CheckId::ExcessDesiredMinimum => classify_desired(ev, policy, rates),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        ev.age_days >= 0,
        policy.retention_days >= 0,
        ev.age_days >= policy.retention_days,
        !ev.protected,
        ev.resource_kind == ResourceKind::EcsService,
        quantity_non_negative(CheckId::UnderutilizedEcsMemory, ev),
        observation_window_covers(ev, policy),
        observation_predicate(CheckId::UnderutilizedEcsMemory, ev),
    ensures classify_model(CheckId::UnderutilizedEcsMemory, ev, policy, rates, result),
))]
#[cfg_attr(
    flux,
    flux::sig(fn(ev: ContainersEvidence, policy: ContainersPolicy, rates: ContainersRates) -> Classification)
)]
fn classify_memory(
    ev: ContainersEvidence,
    policy: ContainersPolicy,
    rates: ContainersRates,
) -> Classification {
    if !flux_core::threshold_is_valid(policy.memory_threshold) {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    let quantity = match flux_core::reclaimable_memory_mib(
        ev.provisioned_memory_mib,
        ev.observed_memory_mib,
    ) {
        Some(quantity) => quantity,
        None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    };
    let quantity = if quantity > ev.oom_headroom_mib {
        match quantity.checked_sub(ev.oom_headroom_mib) {
            Some(net) => net,
            None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        }
    } else {
        0
    };
    priced_gate(
        quantity,
        rates.memory_per_mib_month,
        policy.memory_threshold,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        ev.age_days >= 0,
        policy.retention_days >= 0,
        ev.age_days >= policy.retention_days,
        !ev.protected,
        ev.resource_kind == ResourceKind::EcsService,
        quantity_non_negative(CheckId::ExcessDesiredMinimum, ev),
        observation_window_covers(ev, policy),
        observation_predicate(CheckId::ExcessDesiredMinimum, ev),
    ensures classify_model(CheckId::ExcessDesiredMinimum, ev, policy, rates, result),
))]
#[cfg_attr(
    flux,
    flux::sig(fn(ev: ContainersEvidence, policy: ContainersPolicy, rates: ContainersRates) -> Classification)
)]
fn classify_desired(
    ev: ContainersEvidence,
    policy: ContainersPolicy,
    rates: ContainersRates,
) -> Classification {
    if !flux_core::threshold_is_valid(policy.desired_threshold) {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    let effective_minimum = effective_minimum_tasks(ev);
    let quantity = match flux_core::excess_tasks(ev.desired_count, effective_minimum) {
        Some(quantity) => quantity,
        None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    };
    priced_gate(
        quantity,
        rates.task_per_task_month,
        policy.desired_threshold,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    priced_gate_model(quantity as int, rate_model(rate), threshold as int, result),
))]
#[cfg_attr(
    flux,
    flux::sig(fn(quantity: i128, rate: Option<i128>, threshold: i128) -> Classification)
)]
fn priced_gate(quantity: i128, rate: Option<i128>, threshold: i128) -> Classification {
    if !flux_core::quantity_is_valid(quantity) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let rate_state = match rate {
        None => (flux_core::rate_status(false, true), None),
        Some(rate) => (flux_core::rate_status(true, rate >= 0), Some(rate)),
    };
    let rate = match rate_state {
        (0, None) => return Classification::NotAssessed(NotAssessedReason::MissingRate),
        (1, Some(_)) => return Classification::NotAssessed(NotAssessedReason::InvalidRate),
        (2, Some(rate)) => rate,
        _ => return Classification::NotAssessed(NotAssessedReason::InvalidRate),
    };
    let monthly_cost = match flux_core::monthly_cost(quantity, rate) {
        Some(cost) => cost,
        None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    };
    threshold_classification(monthly_cost, threshold)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    threshold_model(cost as int, threshold as int, result),
))]
#[cfg_attr(
    flux,
    flux::sig(fn(cost: i128, threshold: i128) -> Classification)
)]
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    let savings = flux_core::savings_at_gate(cost, threshold);
    if savings > 0 {
        Classification::Priced {
            monthly_savings: savings,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}

fn merge_duplicate(
    first: &ContainersEvidence,
    incoming: ContainersEvidence,
) -> Result<(), NotAssessedReason> {
    if *first == incoming {
        Ok(())
    } else {
        Err(NotAssessedReason::ConflictingEvidence)
    }
}

pub fn classify_batch(
    inputs: &[ContainersInput],
    policy: ContainersPolicy,
    rates: ContainersRates,
) -> Vec<ContainersResult> {
    let mut results: Vec<ContainersResult> = Vec::new();
    for input in inputs {
        let position = results.iter().position(|existing| {
            existing.subject_id == input.subject_id
                && existing.account_id == input.account_id
                && existing.region == input.region
                && existing.check == input.check
        });
        let position = match position {
            Some(position) => position,
            None => {
                let classification = classify(input.check, input.evidence, policy, rates);
                results.push(ContainersResult {
                    subject_id: input.subject_id.clone(),
                    account_id: input.account_id.clone(),
                    region: input.region.clone(),
                    period: input.evidence.period,
                    check: input.check,
                    evidence: input.evidence,
                    classification,
                });
                continue;
            }
        };
        let existing_evidence = match results.get(position) {
            Some(slot)
                if slot.classification
                    != Classification::NotAssessed(NotAssessedReason::ConflictingEvidence) =>
            {
                slot.evidence
            }
            Some(_) => continue,
            None => continue,
        };
        match merge_duplicate(&existing_evidence, input.evidence) {
            Ok(()) => {}
            Err(reason) => {
                if let Some(slot) = results.get_mut(position) {
                    slot.classification = Classification::NotAssessed(reason);
                }
            }
        }
    }
    results
}

pub fn assess_containers(request: &ContainersRequest) -> ContainersAssessment {
    let items = classify_batch(&request.inputs, request.policy, request.rates);
    let mut priced_total_monthly_savings: i128 = 0;
    let mut publication: Vec<ContainersResult> = Vec::new();
    for item in &items {
        if let Classification::Priced { monthly_savings } = item.classification {
            let total = match priced_total_monthly_savings.checked_add(monthly_savings) {
                Some(total) => total,
                None => {
                    return ContainersAssessment {
                        state: ContainersAssessmentState::Overflow { items },
                    };
                }
            };
            priced_total_monthly_savings = total;
            publication.push(item.clone());
        }
    }
    ContainersAssessment {
        state: ContainersAssessmentState::Total {
            items,
            priced_total_monthly_savings,
            publication,
        },
    }
}

#[cfg(not(inventory_verus))]
pub mod bridge;
#[cfg(not(inventory_verus))]
pub use bridge::{
    BatchProjectionError, ContainersSavingsReport, UnknownScopeContainersFinding,
    UnpricedContainersFinding, containers_savings_report,
};

#[cfg(all(test, not(inventory_verus)))]
mod tests {
    include!("wcontainers06/tests.rs");
}
