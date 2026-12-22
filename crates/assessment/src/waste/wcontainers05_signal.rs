#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
pub const ORPHAN_LOOKBACK_SECONDS: u64 = 24 * 60 * 60;
#[cfg_attr(inventory_verus, verus_verify)]
pub const CPU_LOOKBACK_SECONDS: u64 = 14 * 24 * 60 * 60;
#[cfg_attr(inventory_verus, verus_verify)]
pub const CPU_UTILIZATION_THRESHOLD_PERCENT: u8 = 20;
use super::flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeEvidence {
    #[cfg_attr(flux, flux::variant(ScopeEvidence[0]))]
    Complete,
    #[cfg_attr(flux, flux::variant(ScopeEvidence[1]))]
    Incomplete,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int, vcpu: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalClassification {
    #[cfg_attr(flux, flux::variant(SignalClassification[0, 0]))]
    MissingEvidence,
    #[cfg_attr(flux, flux::variant(SignalClassification[1, 0]))]
    IncompleteScope,
    #[cfg_attr(flux, flux::variant(SignalClassification[2, 0]))]
    InvalidInterval,
    #[cfg_attr(flux, flux::variant(SignalClassification[3, 0]))]
    NoMatch,
    #[cfg_attr(flux, flux::variant((u32[@vcpu], Option<u32>) -> SignalClassification[4, vcpu]))]
    Eligible {
        vcpu_milli: u32,
        memory_milli_mib: Option<u32>,
    },
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(scope_present: bool, scope: int, running_present: bool, running: bool, fargate_present: bool, fargate: bool, attached_present: bool, attached: bool, start_present: bool, started_at: int, vcpu_present: bool, vcpu: int, memory_present: bool, memory: int, protected_present: bool, protected: bool, observed_at: int, now: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrphanTaskSignalInput {
    #[cfg_attr(flux, flux::field(Option<ScopeEvidence[@scope]>[@scope_present]))]
    pub scope: Option<ScopeEvidence>,
    #[cfg_attr(flux, flux::field(Option<bool[running]>[@running_present]))]
    pub running: Option<bool>,
    #[cfg_attr(flux, flux::field(Option<bool[fargate]>[@fargate_present]))]
    pub fargate: Option<bool>,
    #[cfg_attr(flux, flux::field(Option<bool[attached]>[@attached_present]))]
    pub service_attached: Option<bool>,
    #[cfg_attr(flux, flux::field(Option<u64[started_at]>[@start_present]))]
    pub started_at: Option<u64>,
    #[cfg_attr(flux, flux::field(Option<u32[vcpu]>[@vcpu_present]))]
    pub allocated_vcpu_milli: Option<u32>,
    #[cfg_attr(flux, flux::field(Option<u32[memory]>[@memory_present]))]
    pub allocated_memory_milli_mib: Option<u32>,
    #[cfg_attr(flux, flux::field(Option<bool[protected]>[@protected_present]))]
    pub protected: Option<bool>,
    #[cfg_attr(flux, flux::field(u64[observed_at]))]
    pub observed_at: u64,
    #[cfg_attr(flux, flux::field(u64[now]))]
    pub now: u64,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(
    running: bool,
    fargate: bool,
    attached: bool,
    started_at: int,
    vcpu: int,
    memory: int,
    protected: bool,
    now: int,
))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrphanTaskValues {
    #[cfg_attr(flux, flux::field(bool[running]))]
    pub running: bool,
    #[cfg_attr(flux, flux::field(bool[fargate]))]
    pub fargate: bool,
    #[cfg_attr(flux, flux::field(bool[attached]))]
    pub attached: bool,
    #[cfg_attr(flux, flux::field(u64[started_at]))]
    pub started_at: u64,
    #[cfg_attr(flux, flux::field(u32[vcpu]))]
    pub vcpu: u32,
    #[cfg_attr(flux, flux::field(u32[memory]))]
    pub memory: u32,
    #[cfg_attr(flux, flux::field(bool[protected]))]
    pub protected: bool,
    #[cfg_attr(flux, flux::field(u64[now]))]
    pub now: u64,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(
    cpu: int,
    window: int,
    allocated: int,
    target: int,
    minimum: int,
    active: bool,
    protected: bool,
    fargate: bool,
    guardrails: bool,
))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServiceSignalValues {
    #[cfg_attr(flux, flux::field(u8[cpu]))]
    pub cpu: u8,
    #[cfg_attr(flux, flux::field(u64[window]))]
    pub window: u64,
    #[cfg_attr(flux, flux::field(u32[allocated]))]
    pub allocated: u32,
    #[cfg_attr(flux, flux::field(u32[target]))]
    pub target: u32,
    #[cfg_attr(flux, flux::field(u32[minimum]))]
    pub minimum: u32,
    #[cfg_attr(flux, flux::field(bool[active]))]
    pub active: bool,
    #[cfg_attr(flux, flux::field(bool[protected]))]
    pub protected: bool,
    #[cfg_attr(flux, flux::field(bool[fargate]))]
    pub fargate: bool,
    #[cfg_attr(flux, flux::field(bool[guardrails]))]
    pub guardrails: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(scope_present: bool, scope: int, fargate_present: bool, fargate: bool, active_present: bool, active: bool, protected_present: bool, protected: bool, guardrails_present: bool, guardrails: bool, cpu_present: bool, cpu: int, window_present: bool, window: int, allocated_present: bool, allocated: int, target_present: bool, target: int, minimum_present: bool, minimum: int, observed_at: int, now: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnderutilizedServiceSignalInput {
    #[cfg_attr(flux, flux::field(Option<ScopeEvidence[@scope]>[@scope_present]))]
    pub scope: Option<ScopeEvidence>,
    #[cfg_attr(flux, flux::field(Option<bool[fargate]>[@fargate_present]))]
    pub fargate: Option<bool>,
    #[cfg_attr(flux, flux::field(Option<bool[active]>[@active_present]))]
    pub active_deployment: Option<bool>,
    #[cfg_attr(flux, flux::field(Option<bool[protected]>[@protected_present]))]
    pub protected: Option<bool>,
    #[cfg_attr(flux, flux::field(Option<bool[guardrails]>[@guardrails_present]))]
    pub guardrails_clear: Option<bool>,
    #[cfg_attr(flux, flux::field(Option<u8[cpu]>[@cpu_present]))]
    pub mean_cpu_percent: Option<u8>,
    #[cfg_attr(flux, flux::field(Option<u64[window]>[@window_present]))]
    pub metric_window_seconds: Option<u64>,
    #[cfg_attr(flux, flux::field(Option<u32[allocated]>[@allocated_present]))]
    pub allocated_vcpu_milli: Option<u32>,
    #[cfg_attr(flux, flux::field(Option<u32[target]>[@target_present]))]
    pub target_vcpu_milli: Option<u32>,
    #[cfg_attr(flux, flux::field(Option<u32[minimum]>[@minimum_present]))]
    pub minimum_safe_vcpu_milli: Option<u32>,
    #[cfg_attr(flux, flux::field(u64[observed_at]))]
    pub observed_at: u64,
    #[cfg_attr(flux, flux::field(u64[now]))]
    pub now: u64,
}

#[cfg(inventory_verus)]
verus! {

pub closed spec fn orphan_classification_spec(
    input: OrphanTaskSignalInput,
) -> SignalClassification {
    if input.observed_at != input.now {
        SignalClassification::InvalidInterval
    } else if input.scope == Some(ScopeEvidence::Incomplete) {
        SignalClassification::IncompleteScope
    } else if input.scope != Some(ScopeEvidence::Complete)
        || input.running.is_none()
        || input.fargate.is_none()
        || input.service_attached.is_none()
        || input.started_at.is_none()
        || input.allocated_vcpu_milli.is_none()
        || input.allocated_memory_milli_mib.is_none()
        || input.protected.is_none()
    {
        SignalClassification::MissingEvidence
    } else if input.running == Some(true)
        && input.fargate == Some(true)
        && input.service_attached == Some(false)
        && input.protected == Some(false)
        && input.now < input.started_at->Some_0
    {
        SignalClassification::InvalidInterval
    } else if input.running == Some(true)
        && input.fargate == Some(true)
        && input.service_attached == Some(false)
        && input.protected == Some(false)
        && input.now >= input.started_at->Some_0
        && input.now - input.started_at->Some_0 < ORPHAN_LOOKBACK_SECONDS
    {
        SignalClassification::NoMatch
    } else if input.running == Some(true)
        && input.fargate == Some(true)
        && input.service_attached == Some(false)
        && input.protected == Some(false)
        && input.now >= input.started_at->Some_0
        && input.now - input.started_at->Some_0 >= ORPHAN_LOOKBACK_SECONDS
        && (input.allocated_vcpu_milli->Some_0 == 0
            || input.allocated_memory_milli_mib->Some_0 == 0)
    {
        SignalClassification::NoMatch
    } else if input.running == Some(true)
        && input.fargate == Some(true)
        && input.service_attached == Some(false)
        && input.protected == Some(false)
        && input.now >= input.started_at->Some_0
        && input.now - input.started_at->Some_0 >= ORPHAN_LOOKBACK_SECONDS
        && input.allocated_vcpu_milli->Some_0 > 0
        && input.allocated_memory_milli_mib->Some_0 > 0
    {
        SignalClassification::Eligible {
            vcpu_milli: input.allocated_vcpu_milli->Some_0,
            memory_milli_mib: Some(input.allocated_memory_milli_mib->Some_0),
        }
    } else {
        SignalClassification::NoMatch
    }
}

pub closed spec fn service_classification_spec(
    input: UnderutilizedServiceSignalInput,
) -> SignalClassification {
    if input.observed_at != input.now {
        SignalClassification::InvalidInterval
    } else if input.scope == Some(ScopeEvidence::Incomplete) {
        SignalClassification::IncompleteScope
    } else if input.scope != Some(ScopeEvidence::Complete)
        || input.fargate.is_none()
        || input.active_deployment.is_none()
        || input.protected.is_none()
        || input.guardrails_clear.is_none()
        || input.mean_cpu_percent.is_none()
        || input.metric_window_seconds.is_none()
        || input.allocated_vcpu_milli.is_none()
        || input.target_vcpu_milli.is_none()
        || input.minimum_safe_vcpu_milli.is_none()
    {
        SignalClassification::MissingEvidence
    } else if input.mean_cpu_percent->Some_0 > 100
        || input.metric_window_seconds->Some_0 == 0
    {
        SignalClassification::InvalidInterval
    } else if input.fargate == Some(true)
        && input.active_deployment == Some(false)
        && input.protected == Some(false)
        && input.guardrails_clear == Some(true)
        && input.mean_cpu_percent->Some_0 <= 100
        && input.metric_window_seconds->Some_0 > 0
        && (input.mean_cpu_percent->Some_0 >= CPU_UTILIZATION_THRESHOLD_PERCENT
            || input.metric_window_seconds->Some_0 < CPU_LOOKBACK_SECONDS
            || input.allocated_vcpu_milli->Some_0 == 0
            || input.target_vcpu_milli->Some_0 == 0
            || input.target_vcpu_milli->Some_0 >= input.allocated_vcpu_milli->Some_0
            || input.target_vcpu_milli->Some_0 < input.minimum_safe_vcpu_milli->Some_0)
    {
        SignalClassification::NoMatch
    } else if input.fargate == Some(true)
        && input.active_deployment == Some(false)
        && input.protected == Some(false)
        && input.guardrails_clear == Some(true)
        && input.mean_cpu_percent->Some_0 < CPU_UTILIZATION_THRESHOLD_PERCENT
        && input.metric_window_seconds->Some_0 >= CPU_LOOKBACK_SECONDS
        && input.allocated_vcpu_milli->Some_0 > 0
        && input.target_vcpu_milli->Some_0 > 0
        && input.target_vcpu_milli->Some_0 < input.allocated_vcpu_milli->Some_0
        && input.target_vcpu_milli->Some_0 >= input.minimum_safe_vcpu_milli->Some_0
    {
        SignalClassification::Eligible {
            vcpu_milli: (input.allocated_vcpu_milli->Some_0
                - input.target_vcpu_milli->Some_0) as u32,
            memory_milli_mib: None,
        }
    } else {
        SignalClassification::NoMatch
    }
}

}

#[cfg_attr(flux, flux::sig(fn(scope: Option<ScopeEvidence>[@present]) -> bool[!present]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == scope.is_none()))]
fn scope_evidence_is_missing(scope: Option<ScopeEvidence>) -> bool {
    scope.is_none()
}

#[cfg_attr(flux, flux::sig(fn(cpu: u8, window: u64) -> bool[cpu <= 100 && window > 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (cpu <= 100 && window > 0)))]
fn service_interval_is_valid(cpu: u8, window: u64) -> bool {
    cpu <= 100 && window > 0
}

#[cfg_attr(flux, flux::sig(fn(age: u64, vcpu: u32, memory: u32) -> bool[age >= ORPHAN_LOOKBACK_SECONDS && vcpu > 0 && memory > 0]))]
pub(super) fn orphan_task_quantity_is_eligible(age: u64, vcpu: u32, memory: u32) -> bool {
    flux_core::orphan_quantity_is_eligible(age, ORPHAN_LOOKBACK_SECONDS, vcpu, memory)
}

#[cfg_attr(flux, flux::sig(fn(cpu: u8, window: u64, allocated: u32, target: u32, minimum: u32) -> bool[cpu < CPU_UTILIZATION_THRESHOLD_PERCENT && window >= CPU_LOOKBACK_SECONDS && allocated > 0 && target > 0 && target < allocated && target >= minimum]))]
pub(super) fn service_capacity_is_eligible(
    cpu: u8,
    window: u64,
    allocated: u32,
    target: u32,
    minimum: u32,
) -> bool {
    flux_core::service_capacity_is_eligible(
        cpu,
        CPU_UTILIZATION_THRESHOLD_PERCENT,
        window,
        CPU_LOOKBACK_SECONDS,
        allocated,
        target,
        minimum,
    )
}

#[cfg_attr(flux, flux::sig(fn(input: OrphanTaskValues[@running, @fargate, @attached, @started_at, @vcpu, @memory, @protected, @now]) -> bool[now >= started_at && running && fargate && !attached && !protected && now - started_at >= ORPHAN_LOOKBACK_SECONDS && vcpu > 0 && memory > 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (input.now >= input.started_at && input.running && input.fargate && !input.attached && !input.protected && input.now - input.started_at >= ORPHAN_LOOKBACK_SECONDS && input.vcpu > 0 && input.memory > 0)))]
pub(super) fn orphan_values_are_eligible(input: OrphanTaskValues) -> bool {
    input.running
        && input.fargate
        && !input.attached
        && !input.protected
        && input.now >= input.started_at
        && input.now - input.started_at >= ORPHAN_LOOKBACK_SECONDS
        && input.vcpu > 0
        && input.memory > 0
}

#[cfg_attr(flux, flux::sig(fn(input: OrphanTaskValues[@running, @fargate, @attached, @started_at, @vcpu, @memory, @protected, @now]) -> SignalClassification[if !running || !fargate || attached || protected { 3 } else if now < started_at { 2 } else if now - started_at < ORPHAN_LOOKBACK_SECONDS || vcpu == 0 || memory == 0 { 3 } else { 4 }, if running && fargate && !attached && !protected && now >= started_at && now - started_at >= ORPHAN_LOOKBACK_SECONDS && vcpu > 0 && memory > 0 { vcpu } else { 0 }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == if !input.running || !input.fargate || input.attached || input.protected { SignalClassification::NoMatch } else if input.now < input.started_at { SignalClassification::InvalidInterval } else if input.now - input.started_at < ORPHAN_LOOKBACK_SECONDS || input.vcpu == 0 || input.memory == 0 { SignalClassification::NoMatch } else { SignalClassification::Eligible { vcpu_milli: input.vcpu, memory_milli_mib: Some(input.memory) } }))]
pub(super) fn classify_orphan_values(input: OrphanTaskValues) -> SignalClassification {
    if !input.running || !input.fargate || input.attached || input.protected {
        SignalClassification::NoMatch
    } else if input.now < input.started_at {
        SignalClassification::InvalidInterval
    } else if input.now - input.started_at < ORPHAN_LOOKBACK_SECONDS
        || input.vcpu == 0
        || input.memory == 0
    {
        SignalClassification::NoMatch
    } else {
        SignalClassification::Eligible {
            vcpu_milli: input.vcpu,
            memory_milli_mib: Some(input.memory),
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(input: ServiceSignalValues[@cpu, @window, @allocated, @target, @minimum, @active, @protected, @fargate, @guardrails]) -> bool[fargate && !active && !protected && guardrails && cpu < CPU_UTILIZATION_THRESHOLD_PERCENT && window >= CPU_LOOKBACK_SECONDS && allocated > 0 && target > 0 && target < allocated && target >= minimum]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (input.fargate && !input.active && !input.protected && input.guardrails && input.cpu < CPU_UTILIZATION_THRESHOLD_PERCENT && input.window >= CPU_LOOKBACK_SECONDS && input.allocated > 0 && input.target > 0 && input.target < input.allocated && input.target >= input.minimum)))]
pub(super) fn service_values_are_eligible(input: ServiceSignalValues) -> bool {
    input.fargate
        && !input.active
        && !input.protected
        && input.guardrails
        && input.cpu < CPU_UTILIZATION_THRESHOLD_PERCENT
        && input.window >= CPU_LOOKBACK_SECONDS
        && input.allocated > 0
        && input.target > 0
        && input.target < input.allocated
        && input.target >= input.minimum
}

#[cfg_attr(flux, flux::sig(fn(input: ServiceSignalValues[@cpu, @window, @allocated, @target, @minimum, @active, @protected, @fargate, @guardrails]) -> SignalClassification[if fargate && !active && !protected && guardrails && cpu < CPU_UTILIZATION_THRESHOLD_PERCENT && window >= CPU_LOOKBACK_SECONDS && allocated > 0 && target > 0 && target < allocated && target >= minimum { 4 } else { 3 }, if fargate && !active && !protected && guardrails && cpu < CPU_UTILIZATION_THRESHOLD_PERCENT && window >= CPU_LOOKBACK_SECONDS && allocated > 0 && target > 0 && target < allocated && target >= minimum { allocated - target } else { 0 }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == if !input.fargate || input.active || input.protected || !input.guardrails || input.cpu >= CPU_UTILIZATION_THRESHOLD_PERCENT || input.window < CPU_LOOKBACK_SECONDS || input.allocated == 0 || input.target == 0 || input.target >= input.allocated || input.target < input.minimum { SignalClassification::NoMatch } else { SignalClassification::Eligible { vcpu_milli: (input.allocated - input.target) as u32, memory_milli_mib: None } }))]
pub(super) fn classify_service_values(input: ServiceSignalValues) -> SignalClassification {
    if !service_values_are_eligible(input) {
        SignalClassification::NoMatch
    } else {
        SignalClassification::Eligible {
            vcpu_milli: input.allocated - input.target,
            memory_milli_mib: None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == orphan_classification_spec(input)
        && (input.observed_at != input.now ==> result == SignalClassification::InvalidInterval)
        && (input.observed_at == input.now && input.scope == Some(ScopeEvidence::Incomplete)
            ==> result == SignalClassification::IncompleteScope)
        && (input.observed_at == input.now && input.scope.is_none()
            ==> result == SignalClassification::MissingEvidence)
        && (input.observed_at == input.now && input.scope == Some(ScopeEvidence::Complete)
            && (input.running.is_none() || input.fargate.is_none()
                || input.service_attached.is_none() || input.started_at.is_none()
                || input.allocated_vcpu_milli.is_none()
                || input.allocated_memory_milli_mib.is_none() || input.protected.is_none())
            ==> result == SignalClassification::MissingEvidence)
        && (input.observed_at == input.now && input.scope == Some(ScopeEvidence::Complete)
            && input.running.is_some() && input.fargate.is_some()
            && input.service_attached.is_some() && input.started_at.is_some()
            && input.allocated_vcpu_milli.is_some()
            && input.allocated_memory_milli_mib.is_some() && input.protected.is_some()
            && input.running == Some(true) && input.fargate == Some(true)
            && input.service_attached == Some(false) && input.protected == Some(false)
            && input.now < input.started_at->Some_0
            ==> result == SignalClassification::InvalidInterval)
        && (input.observed_at == input.now && input.scope == Some(ScopeEvidence::Complete)
            && input.running.is_some() && input.fargate.is_some()
            && input.service_attached.is_some() && input.started_at.is_some()
            && input.allocated_vcpu_milli.is_some()
            && input.allocated_memory_milli_mib.is_some() && input.protected.is_some()
            && input.running == Some(true) && input.fargate == Some(true)
            && input.service_attached == Some(false) && input.protected == Some(false)
            && input.now >= input.started_at->Some_0
            && input.now - input.started_at->Some_0 < ORPHAN_LOOKBACK_SECONDS
            ==> result == SignalClassification::NoMatch)
        && (input.observed_at == input.now && input.scope == Some(ScopeEvidence::Complete)
            && input.running.is_some() && input.fargate.is_some()
            && input.service_attached.is_some() && input.started_at.is_some()
            && input.allocated_vcpu_milli.is_some()
            && input.allocated_memory_milli_mib.is_some() && input.protected.is_some()
            && input.running == Some(true) && input.fargate == Some(true)
            && input.service_attached == Some(false) && input.protected == Some(false)
            && input.now >= input.started_at->Some_0
            && input.now - input.started_at->Some_0 >= ORPHAN_LOOKBACK_SECONDS
            && (input.allocated_vcpu_milli->Some_0 == 0
                || input.allocated_memory_milli_mib->Some_0 == 0)
            ==> result == SignalClassification::NoMatch)
        && (input.observed_at == input.now && input.scope == Some(ScopeEvidence::Complete)
            && input.running.is_some() && input.fargate.is_some()
            && input.service_attached.is_some() && input.started_at.is_some()
            && input.allocated_vcpu_milli.is_some()
            && input.allocated_memory_milli_mib.is_some() && input.protected.is_some()
            && input.running == Some(true) && input.fargate == Some(true)
            && input.service_attached == Some(false) && input.protected == Some(false)
            && input.now >= input.started_at->Some_0
            && input.now - input.started_at->Some_0 >= ORPHAN_LOOKBACK_SECONDS
            && input.allocated_vcpu_milli->Some_0 > 0
            && input.allocated_memory_milli_mib->Some_0 > 0
            ==> result == (SignalClassification::Eligible {
                vcpu_milli: input.allocated_vcpu_milli->Some_0,
                memory_milli_mib: Some(input.allocated_memory_milli_mib->Some_0),
            }))
        && (input.observed_at == input.now && input.scope == Some(ScopeEvidence::Complete)
            && input.running.is_some() && input.fargate.is_some()
            && input.service_attached.is_some() && input.started_at.is_some()
            && input.allocated_vcpu_milli.is_some()
            && input.allocated_memory_milli_mib.is_some() && input.protected.is_some()
            && input.running == Some(true) && input.fargate == Some(true)
            && input.service_attached == Some(true) && input.protected == Some(false)
            ==> result == SignalClassification::NoMatch)
))]
pub fn classify_orphan_task_signal(input: OrphanTaskSignalInput) -> SignalClassification {
    let scope = input.scope;
    let running = input.running;
    let fargate = input.fargate;
    let service_attached = input.service_attached;
    let started_at = input.started_at;
    let allocated_vcpu_milli = input.allocated_vcpu_milli;
    let allocated_memory_milli_mib = input.allocated_memory_milli_mib;
    let protected = input.protected;
    let observed_at = input.observed_at;
    let now = input.now;
    #[cfg(inventory_verus)]
    proof! { reveal(orphan_classification_spec); }
    if observed_at != now {
        #[cfg(inventory_verus)]
        proof! {
            reveal(orphan_classification_spec);
            assert(orphan_classification_spec(input) == SignalClassification::InvalidInterval);
        }
        return SignalClassification::InvalidInterval;
    }
    if let Some(ScopeEvidence::Incomplete) = scope {
        #[cfg(inventory_verus)]
        proof! {
            reveal(orphan_classification_spec);
            assert(orphan_classification_spec(input) == SignalClassification::IncompleteScope);
        }
        return SignalClassification::IncompleteScope;
    }
    if scope_evidence_is_missing(scope) {
        #[cfg(inventory_verus)]
        proof! {
            reveal(orphan_classification_spec);
            assert(orphan_classification_spec(input) == SignalClassification::MissingEvidence);
        }
        return SignalClassification::MissingEvidence;
    }
    if running.is_none()
        || fargate.is_none()
        || service_attached.is_none()
        || started_at.is_none()
        || allocated_vcpu_milli.is_none()
        || allocated_memory_milli_mib.is_none()
        || protected.is_none()
    {
        #[cfg(inventory_verus)]
        proof! {
            reveal(orphan_classification_spec);
            assert(orphan_classification_spec(input) == SignalClassification::MissingEvidence);
        }
        return SignalClassification::MissingEvidence;
    }
    let (
        Some(running),
        Some(fargate),
        Some(service_attached),
        Some(started_at),
        Some(vcpu_milli),
        Some(memory_milli_mib),
        Some(protected),
    ) = (
        running,
        fargate,
        service_attached,
        started_at,
        allocated_vcpu_milli,
        allocated_memory_milli_mib,
        protected,
    )
    else {
        return SignalClassification::MissingEvidence;
    };
    let result = classify_orphan_values(OrphanTaskValues {
        running,
        fargate,
        attached: service_attached,
        started_at,
        vcpu: vcpu_milli,
        memory: memory_milli_mib,
        protected,
        now,
    });
    #[cfg(inventory_verus)]
    proof! {
        reveal(orphan_classification_spec);
        assert(orphan_classification_spec(input) == if !running || !fargate || service_attached || protected {
            SignalClassification::NoMatch
        } else if now < started_at {
            SignalClassification::InvalidInterval
        } else if now - started_at < ORPHAN_LOOKBACK_SECONDS || vcpu_milli == 0 || memory_milli_mib == 0 {
            SignalClassification::NoMatch
        } else {
            SignalClassification::Eligible { vcpu_milli, memory_milli_mib: Some(memory_milli_mib) }
        });
        assert(result == if !running || !fargate || service_attached || protected {
            SignalClassification::NoMatch
        } else if now < started_at {
            SignalClassification::InvalidInterval
        } else if now - started_at < ORPHAN_LOOKBACK_SECONDS || vcpu_milli == 0 || memory_milli_mib == 0 {
            SignalClassification::NoMatch
        } else {
            SignalClassification::Eligible { vcpu_milli, memory_milli_mib: Some(memory_milli_mib) }
        });
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == service_classification_spec(input)
        && (input.observed_at != input.now ==> result == SignalClassification::InvalidInterval)
        && (input.observed_at == input.now && input.scope == Some(ScopeEvidence::Incomplete)
            ==> result == SignalClassification::IncompleteScope)
        && (input.observed_at == input.now && input.scope.is_none()
            ==> result == SignalClassification::MissingEvidence)
        && (input.observed_at == input.now && input.scope == Some(ScopeEvidence::Complete)
            && (input.fargate.is_none() || input.active_deployment.is_none()
                || input.protected.is_none() || input.guardrails_clear.is_none()
                || input.mean_cpu_percent.is_none() || input.metric_window_seconds.is_none()
                || input.allocated_vcpu_milli.is_none() || input.target_vcpu_milli.is_none()
                || input.minimum_safe_vcpu_milli.is_none())
            ==> result == SignalClassification::MissingEvidence)
        && (input.observed_at == input.now && input.scope == Some(ScopeEvidence::Complete)
            && input.fargate.is_some() && input.active_deployment.is_some()
            && input.protected.is_some() && input.guardrails_clear.is_some()
            && input.mean_cpu_percent.is_some() && input.metric_window_seconds.is_some()
            && input.allocated_vcpu_milli.is_some() && input.target_vcpu_milli.is_some()
            && input.minimum_safe_vcpu_milli.is_some()
            && (input.mean_cpu_percent->Some_0 > 100
                || input.metric_window_seconds->Some_0 == 0)
            ==> result == SignalClassification::InvalidInterval)
        && (input.observed_at == input.now && input.scope == Some(ScopeEvidence::Complete)
            && input.fargate.is_some() && input.active_deployment.is_some()
            && input.protected.is_some() && input.guardrails_clear.is_some()
            && input.mean_cpu_percent.is_some() && input.metric_window_seconds.is_some()
            && input.allocated_vcpu_milli.is_some() && input.target_vcpu_milli.is_some()
            && input.minimum_safe_vcpu_milli.is_some()
            && input.fargate == Some(true) && input.active_deployment == Some(false)
            && input.protected == Some(false) && input.guardrails_clear == Some(true)
            && input.mean_cpu_percent->Some_0 <= 100 && input.metric_window_seconds->Some_0 > 0
            && (input.mean_cpu_percent->Some_0 >= CPU_UTILIZATION_THRESHOLD_PERCENT
                || input.metric_window_seconds->Some_0 < CPU_LOOKBACK_SECONDS
                || input.allocated_vcpu_milli->Some_0 == 0
                || input.target_vcpu_milli->Some_0 == 0
                || input.target_vcpu_milli->Some_0 >= input.allocated_vcpu_milli->Some_0
                || input.target_vcpu_milli->Some_0 < input.minimum_safe_vcpu_milli->Some_0)
            ==> result == SignalClassification::NoMatch)
        && (input.observed_at == input.now && input.scope == Some(ScopeEvidence::Complete)
            && input.fargate.is_some() && input.active_deployment.is_some()
            && input.protected.is_some() && input.guardrails_clear.is_some()
            && input.mean_cpu_percent.is_some() && input.metric_window_seconds.is_some()
            && input.allocated_vcpu_milli.is_some() && input.target_vcpu_milli.is_some()
            && input.minimum_safe_vcpu_milli.is_some()
            && input.fargate == Some(true) && input.active_deployment == Some(false)
            && input.protected == Some(false) && input.guardrails_clear == Some(true)
            && input.mean_cpu_percent->Some_0 < CPU_UTILIZATION_THRESHOLD_PERCENT
            && input.metric_window_seconds->Some_0 >= CPU_LOOKBACK_SECONDS
            && input.allocated_vcpu_milli->Some_0 > 0
            && input.target_vcpu_milli->Some_0 > 0
            && input.target_vcpu_milli->Some_0 < input.allocated_vcpu_milli->Some_0
            && input.target_vcpu_milli->Some_0 >= input.minimum_safe_vcpu_milli->Some_0
            ==> result == (SignalClassification::Eligible {
                vcpu_milli: (input.allocated_vcpu_milli->Some_0
                    - input.target_vcpu_milli->Some_0) as u32,
                memory_milli_mib: None,
            }))
        && (input.observed_at == input.now && input.scope == Some(ScopeEvidence::Complete)
            && input.fargate.is_some() && input.active_deployment.is_some()
            && input.protected.is_some() && input.guardrails_clear.is_some()
            && input.mean_cpu_percent.is_some() && input.metric_window_seconds.is_some()
            && input.allocated_vcpu_milli.is_some() && input.target_vcpu_milli.is_some()
            && input.minimum_safe_vcpu_milli.is_some()
            && input.fargate == Some(true) && input.active_deployment == Some(true)
            && input.protected == Some(false) && input.guardrails_clear == Some(true)
            && input.mean_cpu_percent->Some_0 < CPU_UTILIZATION_THRESHOLD_PERCENT
            && input.metric_window_seconds->Some_0 >= CPU_LOOKBACK_SECONDS
            && input.allocated_vcpu_milli->Some_0 > 0
            && input.target_vcpu_milli->Some_0 > 0
            && input.target_vcpu_milli->Some_0 < input.allocated_vcpu_milli->Some_0
            && input.target_vcpu_milli->Some_0 >= input.minimum_safe_vcpu_milli->Some_0
            ==> result == SignalClassification::NoMatch),
))]
pub fn classify_underutilized_service_signal(
    input: UnderutilizedServiceSignalInput,
) -> SignalClassification {
    let scope = input.scope;
    let fargate = input.fargate;
    let active_deployment = input.active_deployment;
    let protected = input.protected;
    let guardrails_clear = input.guardrails_clear;
    let mean_cpu_percent = input.mean_cpu_percent;
    let metric_window_seconds = input.metric_window_seconds;
    let allocated_vcpu_milli = input.allocated_vcpu_milli;
    let target_vcpu_milli = input.target_vcpu_milli;
    let minimum_safe_vcpu_milli = input.minimum_safe_vcpu_milli;
    let observed_at = input.observed_at;
    let now = input.now;
    #[cfg(inventory_verus)]
    proof! { reveal(service_classification_spec); }
    if observed_at != now {
        #[cfg(inventory_verus)]
        proof! {
            reveal(service_classification_spec);
            assert(service_classification_spec(input) == SignalClassification::InvalidInterval);
        }
        return SignalClassification::InvalidInterval;
    }
    if let Some(ScopeEvidence::Incomplete) = scope {
        #[cfg(inventory_verus)]
        proof! {
            reveal(service_classification_spec);
            assert(service_classification_spec(input) == SignalClassification::IncompleteScope);
        }
        return SignalClassification::IncompleteScope;
    }
    if scope_evidence_is_missing(scope) {
        #[cfg(inventory_verus)]
        proof! {
            reveal(service_classification_spec);
            assert(service_classification_spec(input) == SignalClassification::MissingEvidence);
        }
        return SignalClassification::MissingEvidence;
    }
    if fargate.is_none()
        || active_deployment.is_none()
        || protected.is_none()
        || guardrails_clear.is_none()
        || mean_cpu_percent.is_none()
        || metric_window_seconds.is_none()
        || allocated_vcpu_milli.is_none()
        || target_vcpu_milli.is_none()
        || minimum_safe_vcpu_milli.is_none()
    {
        #[cfg(inventory_verus)]
        proof! {
            reveal(service_classification_spec);
            assert(service_classification_spec(input) == SignalClassification::MissingEvidence);
        }
        return SignalClassification::MissingEvidence;
    }
    let (
        Some(fargate),
        Some(active_deployment),
        Some(protected),
        Some(guardrails_clear),
        Some(cpu),
        Some(window),
        Some(allocated),
        Some(target),
        Some(minimum_safe),
    ) = (
        fargate,
        active_deployment,
        protected,
        guardrails_clear,
        mean_cpu_percent,
        metric_window_seconds,
        allocated_vcpu_milli,
        target_vcpu_milli,
        minimum_safe_vcpu_milli,
    )
    else {
        return SignalClassification::MissingEvidence;
    };
    if !service_interval_is_valid(cpu, window) {
        #[cfg(inventory_verus)]
        proof! {
            reveal(service_classification_spec);
            assert(service_classification_spec(input) == SignalClassification::InvalidInterval);
        }
        return SignalClassification::InvalidInterval;
    }
    let result = classify_service_values(ServiceSignalValues {
        cpu,
        window,
        allocated,
        target,
        minimum: minimum_safe,
        active: active_deployment,
        protected,
        fargate,
        guardrails: guardrails_clear,
    });
    #[cfg(inventory_verus)]
    proof! {
        reveal(service_classification_spec);
        assert(result == service_classification_spec(input));
    }
    result
}
