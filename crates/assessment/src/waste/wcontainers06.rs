#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#[cfg(inventory_verus)]
use vstd::prelude::*;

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
            CheckId::UnderutilizedEcsMemory => "wcontainers06.underutilized_ecs_memory",
            CheckId::ExcessDesiredMinimum => "wcontainers06.excess_desired_minimum",
        }
    }

    pub const fn finding_source(&self) -> &'static [u8] {
        match self {
            CheckId::UnderutilizedEcsMemory => b"ecs://services+cloudwatch://MemoryUtilization",
            CheckId::ExcessDesiredMinimum => b"ecs://services+cloudwatch://RunningCount",
        }
    }

    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::UnderutilizedEcsMemory => (
                "ecs:DescribeServices+CloudWatch:MemoryUtilization",
                "MiB-month",
            ),
            CheckId::ExcessDesiredMinimum => {
                ("ecs:DescribeServices+CloudWatch:RunningCount", "task-month")
            }
        }
    }

    pub const fn signal(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::UnderutilizedEcsMemory => (
                "EcsService",
                "MemoryUtilization percent without a proven MiB conversion",
            ),
            CheckId::ExcessDesiredMinimum => (
                "EcsService",
                "desired count minus observed running-task peak over the lookback",
            ),
        }
    }

    pub const fn remediation(&self) -> &'static str {
        match self {
            CheckId::UnderutilizedEcsMemory => {
                "right-size the ECS task definition memory reservation"
            }
            CheckId::ExcessDesiredMinimum => {
                "lower the ECS service desired count to the observed running peak"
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
    pub desired_count: i128,
    pub observed_peak_tasks: i128,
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainersRates {
    pub memory_per_mib_month: Option<i128>,
    pub task_per_task_month: Option<i128>,
}

#[cfg(not(inventory_verus))]
impl ContainersRates {
    pub const fn unresolved() -> Self {
        Self {
            memory_per_mib_month: None,
            task_per_task_month: None,
        }
    }
}

#[cfg(all(any(test, kani), not(inventory_verus)))]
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

#[cfg_attr(inventory_verus, verus_verify)]
impl ContainersAssessment {
    pub(super) fn total_state(&self) -> Option<(&[ContainersResult], &[ContainersResult])> {
        match &self.state {
            ContainersAssessmentState::Total {
                items, publication, ..
            } => Some((items, publication)),
            ContainersAssessmentState::Overflow { .. } => None,
        }
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == assessment_items_spec(self)))]
    pub fn items(&self) -> &[ContainersResult] {
        match &self.state {
            ContainersAssessmentState::Total { items, .. }
            | ContainersAssessmentState::Overflow { items } => items,
        }
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == assessment_publication_spec(self)))]
    pub fn publication(&self) -> &[ContainersResult] {
        match &self.state {
            ContainersAssessmentState::Total { publication, .. } => publication,
            ContainersAssessmentState::Overflow { .. } => &[],
        }
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == assessment_total_spec(self)))]
    pub fn priced_total_monthly_savings(&self) -> Option<i128> {
        match &self.state {
            ContainersAssessmentState::Total {
                priced_total_monthly_savings,
                ..
            } => Some(*priced_total_monthly_savings),
            ContainersAssessmentState::Overflow { .. } => None,
        }
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == assessment_overflow_spec(self)))]
    pub const fn overflowed(&self) -> bool {
        matches!(&self.state, ContainersAssessmentState::Overflow { .. })
    }
}

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn rates_fixture_model() -> ContainersRates {
        ContainersRates { memory_per_mib_month: Some(1), task_per_task_month: Some(10) }
    }

    pub closed spec fn rates_unresolved_model() -> ContainersRates {
        ContainersRates { memory_per_mib_month: None, task_per_task_month: None }
    }

    pub closed spec fn rates_resolved_model(memory: i128, task: i128) -> ContainersRates {
        ContainersRates { memory_per_mib_month: Some(memory), task_per_task_month: Some(task) }
    }

    pub open spec fn memory_rate(rates: ContainersRates) -> Option<int> {
        match rates.memory_per_mib_month {
            None => None,
            Some(rate) => Some(rate as int),
        }
    }

    pub open spec fn task_rate(rates: ContainersRates) -> Option<int> {
        match rates.task_per_task_month {
            None => None,
            Some(rate) => Some(rate as int),
        }
    }

    pub open spec fn memory_rate_value(rates: ContainersRates) -> Option<i128> {
        rates.memory_per_mib_month
    }

    pub open spec fn task_rate_value(rates: ContainersRates) -> Option<i128> {
        rates.task_per_task_month
    }

    pub fn memory_rate_exec(rates: ContainersRates) -> (result: Option<i128>)
        ensures
            match result {
                None => memory_rate(rates).is_none(),
                Some(rate) => memory_rate(rates) == Some(rate as int),
            }
    {
        rates.memory_per_mib_month
    }

    pub fn task_rate_exec(rates: ContainersRates) -> (result: Option<i128>)
        ensures
            match result {
                None => task_rate(rates).is_none(),
                Some(rate) => task_rate(rates) == Some(rate as int),
            }
    {
        rates.task_per_task_month
    }

    pub closed spec fn rates_fixture() -> ContainersRates {
        rates_resolved_model(1, 10)
    }

    pub closed spec fn rates_unresolved() -> ContainersRates {
        rates_unresolved_model()
    }

    impl ContainersRates {
        pub fn unresolved() -> (result: Self)
            ensures
                memory_rate(result).is_none(),
                task_rate(result).is_none()
        {
            Self { memory_per_mib_month: None, task_per_task_month: None }
        }

        pub fn resolved(memory_per_mib_month: i128, task_per_task_month: i128) -> (result: Self)
            ensures
                memory_rate(result) == Some(memory_per_mib_month as int),
                task_rate(result) == Some(task_per_task_month as int)
        {
            Self {
                memory_per_mib_month: Some(memory_per_mib_month),
                task_per_task_month: Some(task_per_task_month),
            }
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn assessment_items_spec(result: &ContainersAssessment) -> Seq<ContainersResult> {
        match result.state {
            ContainersAssessmentState::Total { items, .. }
            | ContainersAssessmentState::Overflow { items } => items@,
        }
    }

    pub closed spec fn assessment_publication_spec(result: &ContainersAssessment) -> Seq<ContainersResult> {
        match result.state {
            ContainersAssessmentState::Total { publication, .. } => publication@,
            ContainersAssessmentState::Overflow { .. } => Seq::empty(),
        }
    }

    pub closed spec fn assessment_total_spec(result: &ContainersAssessment) -> Option<i128> {
        match result.state {
            ContainersAssessmentState::Total { priced_total_monthly_savings, .. } =>
                Some(priced_total_monthly_savings),
            ContainersAssessmentState::Overflow { .. } => None,
        }
    }

    pub closed spec fn assessment_overflow_spec(result: &ContainersAssessment) -> bool {
        matches!(result.state, ContainersAssessmentState::Overflow { .. })
    }

    pub open spec fn assessment_matches_request(
        request: &ContainersRequest,
        items: Seq<ContainersResult>,
        total: Option<i128>,
        publication: Seq<ContainersResult>,
        overflowed: bool,
    ) -> bool {
        (overflowed ==> total.is_none() && publication.len() == 0)
            && (!overflowed ==> match total {
                Some(value) => value >= 0,
                None => false,
            })
            && forall|index: int| 0 <= index < publication.len() ==> {
                publication[index].classification is Priced
                    && exists|item_index: int| 0 <= item_index < items.len()
                        && publication[index] == items[item_index]
            }
            && forall|index: int| 0 <= index < items.len() ==> {
                classify_model(
                    items[index].check,
                    items[index].evidence,
                    request.policy,
                    request.rates,
                    items[index].classification,
                ) || items[index].classification == Classification::NotAssessed(
                    NotAssessedReason::ConflictingEvidence,
                )
            }
    }
}

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn policy_default() -> ContainersPolicy {
    ContainersPolicy { memory_threshold: 10, desired_threshold: 20, retention_days: 30 }
}

pub open spec fn gate_quantity(check: CheckId, ev: ContainersEvidence) -> int {
    match check {
        CheckId::UnderutilizedEcsMemory => ev.provisioned_memory_mib as int
            - ev.observed_memory_mib as int,
        CheckId::ExcessDesiredMinimum => ev.desired_count as int - ev.observed_peak_tasks as int,
    }
}

pub open spec fn gate_rate(check: CheckId, rates: ContainersRates) -> Option<int> {
    match check {
        CheckId::UnderutilizedEcsMemory => memory_rate(rates),
        CheckId::ExcessDesiredMinimum => task_rate(rates),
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == resource_kind_is_ecs_service(kind),
))]
fn resource_kind_is_ecs_service_exec(kind: ResourceKind) -> bool {
    matches!(kind, ResourceKind::EcsService)
}

    pub open spec fn observation_window_covers(check: CheckId, ev: ContainersEvidence, policy: ContainersPolicy) -> bool {
    flux_core::observation_interval_covers_spec(
            ev.observation_started_at_ms,
            ev.observation_ended_at_ms,
            policy.retention_days,
        )
        && ev.assessment_observed_at_ms >= ev.observation_ended_at_ms
        && ev.assessment_observed_at_ms as i128 - ev.observation_ended_at_ms as i128
            <= 86_400_000
}

pub open spec fn quantity_non_negative(check: CheckId, ev: ContainersEvidence) -> bool {
    match check {
        CheckId::UnderutilizedEcsMemory => ev.provisioned_memory_mib >= 0 && ev.observed_memory_mib
            >= 0,
        CheckId::ExcessDesiredMinimum => ev.desired_count >= 0 && ev.observed_peak_tasks >= 0,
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

pub open spec fn threshold_classification_spec(cost: i128, threshold: i128) -> Classification {
    if cost > 0 && cost >= threshold {
        Classification::Priced { monthly_savings: cost }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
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
    } else if !resource_kind_is_ecs_service(ev.resource_kind) {
        result == Classification::NotEligible
    } else if !observation_present(check, ev) || !observation_window_covers(check, ev, policy) {
        result == Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else if !quantity_non_negative(check, ev) {
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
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
        result == observation_present(check, ev),
))]
pub fn observation_present_exec(check: CheckId, ev: ContainersEvidence) -> bool {
    match check {
        CheckId::UnderutilizedEcsMemory => ev.memory_observed,
        CheckId::ExcessDesiredMinimum => ev.tasks_observed,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == observation_window_covers(check, ev, policy),
))]
fn observation_window_covers_exec(
    check: CheckId,
    ev: ContainersEvidence,
    policy: ContainersPolicy,
) -> bool {
    let interval_covers = flux_core::observation_interval_covers(
        ev.observation_started_at_ms,
        ev.observation_ended_at_ms,
        policy.retention_days,
    );
    let observation_is_fresh = ev.assessment_observed_at_ms >= ev.observation_ended_at_ms
        && ev.assessment_observed_at_ms as i128 - ev.observation_ended_at_ms as i128 <= 86_400_000;
    let result = interval_covers && observation_is_fresh;
    #[cfg(inventory_verus)]
    proof! {
        assert(result == observation_window_covers(check, ev, policy)) by {
            reveal(flux_core::observation_interval_covers_spec);
            reveal(observation_window_covers);
            assert(interval_covers == flux_core::observation_interval_covers_spec(
                ev.observation_started_at_ms,
                ev.observation_ended_at_ms,
                policy.retention_days,
            ));
            assert(observation_is_fresh == (ev.assessment_observed_at_ms >= ev.observation_ended_at_ms
                && ev.assessment_observed_at_ms as i128 - ev.observation_ended_at_ms as i128 <= 86_400_000));
        }
    }
    result
}

#[path = "wcontainers06/flux_core.rs"]
mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (ev.age_days < 0 ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity))
        && (ev.age_days >= 0 && policy.retention_days < 0
            ==> result == Classification::NotAssessed(NotAssessedReason::InvalidPolicy))
        && (ev.age_days >= 0 && policy.retention_days >= 0
            && (ev.age_days < policy.retention_days || ev.protected || ev.resource_kind != ResourceKind::EcsService)
            ==> result == Classification::NotEligible)
        && (ev.age_days >= 0 && policy.retention_days >= 0
            && ev.age_days >= policy.retention_days && !ev.protected
            && ev.resource_kind == ResourceKind::EcsService
            && (!observation_present(check, ev) || !observation_window_covers(check, ev, policy))
            ==> result == Classification::NotAssessed(NotAssessedReason::MissingObservation))
        && classify_model(check, ev, policy, rates, result),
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
        #[cfg(inventory_verus)]
        proof! { assert(classify_model(check, ev, policy, rates,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity))); }
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if policy.retention_days < 0 {
        #[cfg(inventory_verus)]
        proof! { assert(classify_model(check, ev, policy, rates,
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy))); }
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    if ev.age_days < policy.retention_days || ev.protected {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_model);
            assert(ev.age_days < policy.retention_days || ev.protected);
            assert(classify_model(check, ev, policy, rates, Classification::NotEligible));
        }
        return Classification::NotEligible;
    }
    let service_scope = resource_kind_is_ecs_service_exec(ev.resource_kind);
    if !service_scope {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_model);
            reveal(resource_kind_is_ecs_service);
            assert(ev.age_days >= 0);
            assert(policy.retention_days >= 0);
            assert(ev.age_days >= policy.retention_days);
            assert(!ev.protected);
            assert(!service_scope);
            assert(classify_model(check, ev, policy, rates, Classification::NotEligible));
        }
        return Classification::NotEligible;
    }
    let observed_present = observation_present_exec(check, ev);
    let observation_window = observation_window_covers_exec(check, ev, policy);
    let missing_observation = !observed_present || !observation_window;
    if missing_observation {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_model);
            reveal(observation_present);
            reveal(observation_window_covers);
            assert(ev.age_days >= 0);
            assert(policy.retention_days >= 0);
            assert(ev.age_days >= policy.retention_days);
            assert(!ev.protected);
            assert(ev.resource_kind == ResourceKind::EcsService);
            assert(observed_present == observation_present(check, ev));
            assert(observation_window == observation_window_covers(check, ev, policy));
            assert(missing_observation);
            assert(!observed_present || !observation_window);
            assert(!observation_present(check, ev) || !observation_window_covers(check, ev, policy));
            assert(classify_model(
                check,
                ev,
                policy,
                rates,
                Classification::NotAssessed(NotAssessedReason::MissingObservation),
            ));
        }
        return Classification::NotAssessed(NotAssessedReason::MissingObservation);
    }
    assert!(observation_present_exec(check, ev));
    assert!(observation_window_covers_exec(check, ev, policy));
    match check {
        CheckId::UnderutilizedEcsMemory => {
            let result = classify_memory(ev, policy, rates);
            #[cfg(inventory_verus)]
            proof! {
                reveal(classify_model);
                assert(check == CheckId::UnderutilizedEcsMemory);
                assert(observation_present(check, ev));
                assert(observation_window_covers(check, ev, policy));
                assert(classify_model(check, ev, policy, rates, result));
            }
            result
        }
        CheckId::ExcessDesiredMinimum => {
            let result = classify_desired(ev, policy, rates);
            #[cfg(inventory_verus)]
            proof! {
                reveal(classify_model);
                assert(check == CheckId::ExcessDesiredMinimum);
                assert(observation_present(check, ev));
                assert(observation_window_covers(check, ev, policy));
                assert(classify_model(check, ev, policy, rates, result));
            }
            result
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    ensures (ev.age_days >= 0 && policy.retention_days >= 0
        && ev.age_days >= policy.retention_days && !ev.protected
        && ev.resource_kind == ResourceKind::EcsService
        && ev.memory_observed && observation_window_covers(
            CheckId::UnderutilizedEcsMemory, ev, policy,
        )) ==> classify_model(CheckId::UnderutilizedEcsMemory, ev, policy, rates, result),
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
    if !flux_core::quantity_is_valid(ev.provisioned_memory_mib)
        || !flux_core::quantity_is_valid(ev.observed_memory_mib)
    {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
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
    priced_gate(
        quantity,
        rates.memory_per_mib_month,
        policy.memory_threshold,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    ensures (ev.age_days >= 0 && policy.retention_days >= 0
        && ev.age_days >= policy.retention_days && !ev.protected
        && ev.resource_kind == ResourceKind::EcsService
        && ev.tasks_observed && observation_window_covers(
            CheckId::ExcessDesiredMinimum, ev, policy,
        )) ==> classify_model(CheckId::ExcessDesiredMinimum, ev, policy, rates, result),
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
    if !flux_core::quantity_is_valid(ev.desired_count)
        || !flux_core::quantity_is_valid(ev.observed_peak_tasks)
    {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if !flux_core::threshold_is_valid(policy.desired_threshold) {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    let quantity = match flux_core::excess_tasks(ev.desired_count, ev.observed_peak_tasks) {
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
    result == threshold_classification_spec(cost, threshold),
))]
#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> Classification))]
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

#[cfg(inventory_verus)]
verus! {
    pub open spec fn evidence_equal(left: ContainersEvidence, right: ContainersEvidence) -> bool {
        left.assessment_observed_at_ms == right.assessment_observed_at_ms
            && left.resource_kind == right.resource_kind
            && left.memory_observed == right.memory_observed
            && left.provisioned_memory_mib == right.provisioned_memory_mib
            && left.observed_memory_mib == right.observed_memory_mib
            && left.tasks_observed == right.tasks_observed
            && left.desired_count == right.desired_count
            && left.observed_peak_tasks == right.observed_peak_tasks
            && left.period == right.period
            && left.observation_started_at_ms == right.observation_started_at_ms
        && left.observation_ended_at_ms == right.observation_ended_at_ms
        && crate::evidence::fact::references_equal(left.evidence_reference, right.evidence_reference)
        && left.age_days == right.age_days
            && left.protected == right.protected
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == evidence_equal(*left, right),
))]
fn evidence_equal_exec(left: &ContainersEvidence, right: ContainersEvidence) -> bool {
    let reference_equal = left.evidence_reference == right.evidence_reference;
    let result = left.assessment_observed_at_ms == right.assessment_observed_at_ms
        && left.resource_kind == right.resource_kind
        && left.memory_observed == right.memory_observed
        && left.provisioned_memory_mib == right.provisioned_memory_mib
        && left.observed_memory_mib == right.observed_memory_mib
        && left.tasks_observed == right.tasks_observed
        && left.desired_count == right.desired_count
        && left.observed_peak_tasks == right.observed_peak_tasks
        && left.period == right.period
        && left.observation_started_at_ms == right.observation_started_at_ms
        && left.observation_ended_at_ms == right.observation_ended_at_ms
        && reference_equal
        && left.age_days == right.age_days
        && left.protected == right.protected;
    #[cfg(inventory_verus)]
    proof! {
        reveal(evidence_equal);
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Ok) ==> evidence_equal(*first, incoming),
    (result is Err) ==> !evidence_equal(*first, incoming),
))]
fn merge_duplicate(
    first: &ContainersEvidence,
    incoming: ContainersEvidence,
) -> Result<(), NotAssessedReason> {
    if evidence_equal_exec(first, incoming) {
        Ok(())
    } else {
        Err(NotAssessedReason::ConflictingEvidence)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    forall|index: int| 0 <= index < result@.len() ==> (
        (classify_model(
            result@[index].check,
            result@[index].evidence,
            policy,
            rates,
            result@[index].classification,
        ) || result@[index].classification ==
            Classification::NotAssessed(NotAssessedReason::ConflictingEvidence))
        && exists|input_index: int| 0 <= input_index < inputs@.len() && {
            result@[index].subject_id@ == inputs@[input_index].subject_id@ &&
            result@[index].account_id@ == inputs@[input_index].account_id@ &&
            result@[index].region@ == inputs@[input_index].region@ &&
            result@[index].evidence == inputs@[input_index].evidence &&
            result@[index].period == result@[index].evidence.period &&
            result@[index].check == inputs@[input_index].check
        }
        && forall|other: int| 0 <= other < result@.len() && other != index ==>
            (result@[other].subject_id@ != result@[index].subject_id@
                || result@[other].account_id@ != result@[index].account_id@
                || result@[other].region@ != result@[index].region@
                || result@[other].check != result@[index].check)
    ),
))]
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    assessment_matches_request(
        request,
        assessment_items_spec(&result),
        assessment_total_spec(&result),
        assessment_publication_spec(&result),
        assessment_overflow_spec(&result),
    ),
))]
fn assess_containers_impl(request: &ContainersRequest) -> ContainersAssessment {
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    assessment_matches_request(
        request,
        assessment_items_spec(&result),
        assessment_total_spec(&result),
        assessment_publication_spec(&result),
        assessment_overflow_spec(&result),
    ),
))]
pub fn assess_containers(request: &ContainersRequest) -> ContainersAssessment {
    assess_containers_impl(request)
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
