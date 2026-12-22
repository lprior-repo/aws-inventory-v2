#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
pub const ORPHAN_LOOKBACK_SECONDS: u64 = 24 * 60 * 60;
#[cfg_attr(inventory_verus, verus_verify)]
pub const CPU_LOOKBACK_SECONDS: u64 = 14 * 24 * 60 * 60;
#[cfg_attr(inventory_verus, verus_verify)]
pub const CPU_UTILIZATION_THRESHOLD_PERCENT: u8 = 20;
#[path = "wcontainers05/flux_core.rs"]
mod flux_core;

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

#[cfg(inventory_verus)]
verus! {

pub closed spec fn orphan_classification_spec(
    scope: Option<ScopeEvidence>,
    running: Option<bool>,
    fargate: Option<bool>,
    service_attached: Option<bool>,
    started_at: Option<u64>,
    allocated_vcpu_milli: Option<u32>,
    allocated_memory_milli_mib: Option<u32>,
    protected: Option<bool>,
    observed_at: u64,
    now: u64,
) -> SignalClassification {
    if observed_at != now {
        SignalClassification::InvalidInterval
    } else if scope == Some(ScopeEvidence::Incomplete) && observed_at == now {
        SignalClassification::IncompleteScope
    } else if scope != Some(ScopeEvidence::Complete)
        || running.is_none()
        || fargate.is_none()
        || service_attached.is_none()
        || started_at.is_none()
        || allocated_vcpu_milli.is_none()
        || allocated_memory_milli_mib.is_none()
        || protected.is_none()
    {
        SignalClassification::MissingEvidence
    } else if running == Some(true)
        && fargate == Some(true)
        && service_attached == Some(false)
        && protected == Some(false)
        && now < started_at->Some_0
    {
        SignalClassification::InvalidInterval
    } else if running == Some(true)
        && fargate == Some(true)
        && service_attached == Some(false)
        && protected == Some(false)
        && now >= started_at->Some_0
        && now - started_at->Some_0 < ORPHAN_LOOKBACK_SECONDS
    {
        SignalClassification::NoMatch
    } else if running == Some(true)
        && fargate == Some(true)
        && service_attached == Some(false)
        && protected == Some(false)
        && now >= started_at->Some_0
        && now - started_at->Some_0 >= ORPHAN_LOOKBACK_SECONDS
        && (allocated_vcpu_milli->Some_0 == 0 || allocated_memory_milli_mib->Some_0 == 0)
    {
        SignalClassification::NoMatch
    } else if running == Some(true)
        && fargate == Some(true)
        && service_attached == Some(false)
        && protected == Some(false)
        && now >= started_at->Some_0
        && now - started_at->Some_0 >= ORPHAN_LOOKBACK_SECONDS
        && allocated_vcpu_milli->Some_0 > 0
        && allocated_memory_milli_mib->Some_0 > 0
    {
        SignalClassification::Eligible {
            vcpu_milli: allocated_vcpu_milli->Some_0,
            memory_milli_mib: Some(allocated_memory_milli_mib->Some_0),
        }
    } else {
        SignalClassification::NoMatch
    }
}

pub closed spec fn service_classification_spec(
    scope: Option<ScopeEvidence>,
    fargate: Option<bool>,
    active_deployment: Option<bool>,
    protected: Option<bool>,
    guardrails_clear: Option<bool>,
    mean_cpu_percent: Option<u8>,
    metric_window_seconds: Option<u64>,
    allocated_vcpu_milli: Option<u32>,
    target_vcpu_milli: Option<u32>,
    minimum_safe_vcpu_milli: Option<u32>,
    observed_at: u64,
    now: u64,
) -> SignalClassification {
    if observed_at != now {
        SignalClassification::InvalidInterval
    } else if scope == Some(ScopeEvidence::Incomplete) && observed_at == now {
        SignalClassification::IncompleteScope
    } else if scope != Some(ScopeEvidence::Complete)
        || fargate.is_none()
        || active_deployment.is_none()
        || protected.is_none()
        || guardrails_clear.is_none()
        || mean_cpu_percent.is_none()
        || metric_window_seconds.is_none()
        || allocated_vcpu_milli.is_none()
        || target_vcpu_milli.is_none()
        || minimum_safe_vcpu_milli.is_none()
    {
        SignalClassification::MissingEvidence
    } else if mean_cpu_percent->Some_0 > 100 || metric_window_seconds->Some_0 == 0 {
        SignalClassification::InvalidInterval
    } else if fargate == Some(true)
        && active_deployment == Some(false)
        && protected == Some(false)
        && guardrails_clear == Some(true)
        && mean_cpu_percent->Some_0 <= 100
        && metric_window_seconds->Some_0 > 0
        && (mean_cpu_percent->Some_0 >= CPU_UTILIZATION_THRESHOLD_PERCENT
            || metric_window_seconds->Some_0 < CPU_LOOKBACK_SECONDS
            || allocated_vcpu_milli->Some_0 == 0 || target_vcpu_milli->Some_0 == 0
            || target_vcpu_milli->Some_0 >= allocated_vcpu_milli->Some_0
            || target_vcpu_milli->Some_0 < minimum_safe_vcpu_milli->Some_0)
    {
        SignalClassification::NoMatch
    } else if fargate == Some(true)
        && active_deployment == Some(false)
        && protected == Some(false)
        && guardrails_clear == Some(true)
        && mean_cpu_percent->Some_0 < CPU_UTILIZATION_THRESHOLD_PERCENT
        && metric_window_seconds->Some_0 >= CPU_LOOKBACK_SECONDS
        && allocated_vcpu_milli->Some_0 > 0
        && target_vcpu_milli->Some_0 > 0
        && target_vcpu_milli->Some_0 < allocated_vcpu_milli->Some_0
        && target_vcpu_milli->Some_0 >= minimum_safe_vcpu_milli->Some_0
    {
        SignalClassification::Eligible {
            vcpu_milli: (allocated_vcpu_milli->Some_0 - target_vcpu_milli->Some_0) as u32,
            memory_milli_mib: None,
        }
    } else {
        SignalClassification::NoMatch
    }
}

}

#[cfg_attr(flux, flux::sig(fn(age: u64, vcpu: u32, memory: u32) -> bool[age >= ORPHAN_LOOKBACK_SECONDS && vcpu > 0 && memory > 0]))]
pub(super) fn orphan_task_quantity_is_eligible(age: u64, vcpu: u32, memory: u32) -> bool {
    orphan_values_are_eligible(0, age, true, true, false, false, vcpu, memory)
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

#[cfg_attr(flux, flux::sig(fn(started_at: u64, now: u64, running: bool, fargate: bool, attached: bool, protected: bool, vcpu: u32, memory: u32) -> bool[flux_core::elapsed_meets_lookback(started_at, now, ORPHAN_LOOKBACK_SECONDS) && running && fargate && !attached && !protected && vcpu > 0 && memory > 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (flux_core::elapsed_meets_lookback(started_at, now, ORPHAN_LOOKBACK_SECONDS) && running && fargate && !attached && !protected && vcpu > 0 && memory > 0)))]
pub(super) fn orphan_values_are_eligible(
    started_at: u64,
    now: u64,
    running: bool,
    fargate: bool,
    attached: bool,
    protected: bool,
    vcpu: u32,
    memory: u32,
) -> bool {
    flux_core::elapsed_meets_lookback(started_at, now, ORPHAN_LOOKBACK_SECONDS)
        && running
        && fargate
        && !attached
        && !protected
        && vcpu > 0
        && memory > 0
}

#[cfg_attr(flux, flux::sig(fn(started_at: u64, now: u64, running: bool, fargate: bool, attached: bool, protected: bool, vcpu: u32, memory: u32) -> SignalClassification[if !running || !fargate || attached || protected { 3 } else if now < started_at { 2 } else if !flux_core::elapsed_meets_lookback(started_at, now, ORPHAN_LOOKBACK_SECONDS) || vcpu == 0 || memory == 0 { 3 } else { 4 }, if running && fargate && !attached && !protected && flux_core::elapsed_meets_lookback(started_at, now, ORPHAN_LOOKBACK_SECONDS) && vcpu > 0 && memory > 0 { vcpu } else { 0 }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == if !running || !fargate || attached || protected { SignalClassification::NoMatch } else if now < started_at { SignalClassification::InvalidInterval } else if !flux_core::elapsed_meets_lookback(started_at, now, ORPHAN_LOOKBACK_SECONDS) || vcpu == 0 || memory == 0 { SignalClassification::NoMatch } else { SignalClassification::Eligible { vcpu_milli: vcpu, memory_milli_mib: Some(memory) } }))]
pub(super) fn classify_orphan_values(
    started_at: u64,
    now: u64,
    running: bool,
    fargate: bool,
    attached: bool,
    protected: bool,
    vcpu: u32,
    memory: u32,
) -> SignalClassification {
    if !running || !fargate || attached || protected {
        SignalClassification::NoMatch
    } else if now < started_at {
        SignalClassification::InvalidInterval
    } else if !orphan_values_are_eligible(
        started_at, now, running, fargate, attached, protected, vcpu, memory,
    ) {
        SignalClassification::NoMatch
    } else {
        SignalClassification::Eligible {
            vcpu_milli: vcpu,
            memory_milli_mib: Some(memory),
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(cpu: u8, window: u64, allocated: u32, target: u32, minimum: u32, active: bool, protected: bool, fargate: bool, guardrails: bool) -> bool[fargate && !active && !protected && guardrails && cpu < CPU_UTILIZATION_THRESHOLD_PERCENT && window >= CPU_LOOKBACK_SECONDS && allocated > 0 && target > 0 && target < allocated && target >= minimum]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (fargate && !active && !protected && guardrails && cpu < CPU_UTILIZATION_THRESHOLD_PERCENT && window >= CPU_LOOKBACK_SECONDS && allocated > 0 && target > 0 && target < allocated && target >= minimum)))]
pub(super) fn service_values_are_eligible(
    cpu: u8,
    window: u64,
    allocated: u32,
    target: u32,
    minimum: u32,
    active: bool,
    protected: bool,
    fargate: bool,
    guardrails: bool,
) -> bool {
    fargate
        && !active
        && !protected
        && guardrails
        && cpu < CPU_UTILIZATION_THRESHOLD_PERCENT
        && window >= CPU_LOOKBACK_SECONDS
        && allocated > 0
        && target > 0
        && target < allocated
        && target >= minimum
}

#[cfg_attr(flux, flux::sig(fn(cpu: u8, window: u64, allocated: u32, target: u32, minimum: u32, active: bool, protected: bool, fargate: bool, guardrails: bool) -> SignalClassification[if fargate && !active && !protected && guardrails && cpu < CPU_UTILIZATION_THRESHOLD_PERCENT && window >= CPU_LOOKBACK_SECONDS && allocated > 0 && target > 0 && target < allocated && target >= minimum { 4 } else { 3 }, if fargate && !active && !protected && guardrails && cpu < CPU_UTILIZATION_THRESHOLD_PERCENT && window >= CPU_LOOKBACK_SECONDS && allocated > 0 && target > 0 && target < allocated && target >= minimum { allocated - target } else { 0 }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == if !fargate || active || protected || !guardrails || cpu >= CPU_UTILIZATION_THRESHOLD_PERCENT || window < CPU_LOOKBACK_SECONDS || allocated == 0 || target == 0 || target >= allocated || target < minimum { SignalClassification::NoMatch } else { SignalClassification::Eligible { vcpu_milli: (allocated - target) as u32, memory_milli_mib: None } }))]
pub(super) fn classify_service_values(
    cpu: u8,
    window: u64,
    allocated: u32,
    target: u32,
    minimum: u32,
    active: bool,
    protected: bool,
    fargate: bool,
    guardrails: bool,
) -> SignalClassification {
    if !service_values_are_eligible(
        cpu, window, allocated, target, minimum, active, protected, fargate, guardrails,
    ) {
        SignalClassification::NoMatch
    } else {
        SignalClassification::Eligible {
            vcpu_milli: allocated - target,
            memory_milli_mib: None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == orphan_classification_spec(
        scope,
        running,
        fargate,
        service_attached,
        started_at,
        allocated_vcpu_milli,
        allocated_memory_milli_mib,
        protected,
        observed_at,
        now,
    )
        && (observed_at == now && scope == Some(ScopeEvidence::Incomplete)
            ==> result == SignalClassification::IncompleteScope)
        && (observed_at == now && scope == Some(ScopeEvidence::Complete)
            && running == Some(true) && fargate == Some(true)
            && service_attached == Some(false) && started_at.is_some()
            && allocated_vcpu_milli.is_some() && allocated_memory_milli_mib.is_some()
            && protected == Some(false) && now >= started_at->Some_0
            && now - started_at->Some_0 >= ORPHAN_LOOKBACK_SECONDS
            && allocated_vcpu_milli->Some_0 > 0 && allocated_memory_milli_mib->Some_0 > 0
            ==> result == (SignalClassification::Eligible {
                vcpu_milli: allocated_vcpu_milli->Some_0,
                memory_milli_mib: Some(allocated_memory_milli_mib->Some_0),
            }))
        && (observed_at == now && scope == Some(ScopeEvidence::Complete)
            && running.is_some() && fargate.is_some() && service_attached.is_some()
            && started_at.is_some() && allocated_vcpu_milli.is_some()
            && allocated_memory_milli_mib.is_some() && protected.is_some()
            && running == Some(true) && fargate == Some(true)
            && service_attached == Some(true) && protected == Some(false)
            ==> result == SignalClassification::NoMatch),
))]
pub fn classify_orphan_task_signal(
    scope: Option<ScopeEvidence>,
    running: Option<bool>,
    fargate: Option<bool>,
    service_attached: Option<bool>,
    started_at: Option<u64>,
    allocated_vcpu_milli: Option<u32>,
    allocated_memory_milli_mib: Option<u32>,
    protected: Option<bool>,
    observed_at: u64,
    now: u64,
) -> SignalClassification {
    #[cfg(inventory_verus)]
    proof! { reveal(orphan_classification_spec); }
    if observed_at != now {
        #[cfg(inventory_verus)]
        proof! {
            reveal(orphan_classification_spec);
            assert(orphan_classification_spec(scope, running, fargate, service_attached, started_at, allocated_vcpu_milli, allocated_memory_milli_mib, protected, observed_at, now) == SignalClassification::InvalidInterval);
            assert(orphan_classification_spec(
                scope,
                running,
                fargate,
                service_attached,
                started_at,
                allocated_vcpu_milli,
                allocated_memory_milli_mib,
                protected,
                observed_at,
                now,
            ) == SignalClassification::InvalidInterval);
        }
        return SignalClassification::InvalidInterval;
    }
    if let Some(ScopeEvidence::Incomplete) = scope {
        return SignalClassification::IncompleteScope;
    }
    if scope_evidence_is_missing(scope) {
        #[cfg(inventory_verus)]
        proof! {
            reveal(orphan_classification_spec);
            assert(orphan_classification_spec(
                scope, running, fargate, service_attached, started_at,
                allocated_vcpu_milli, allocated_memory_milli_mib, protected, observed_at, now,
            ) == SignalClassification::MissingEvidence);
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
            assert(orphan_classification_spec(
                scope, running, fargate, service_attached, started_at,
                allocated_vcpu_milli, allocated_memory_milli_mib, protected, observed_at, now,
            ) == SignalClassification::MissingEvidence);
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
    let result = classify_orphan_values(
        started_at,
        now,
        running,
        fargate,
        service_attached,
        protected,
        vcpu_milli,
        memory_milli_mib,
    );
    #[cfg(inventory_verus)]
    proof! {
        reveal(orphan_classification_spec);
        assert(orphan_classification_spec(
            Some(ScopeEvidence::Complete), Some(running), Some(fargate), Some(service_attached),
            Some(started_at), Some(vcpu_milli), Some(memory_milli_mib), Some(protected),
            observed_at, now,
        ) == if !running || !fargate || service_attached || protected {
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
    result == service_classification_spec(
        scope,
        fargate,
        active_deployment,
        protected,
        guardrails_clear,
        mean_cpu_percent,
        metric_window_seconds,
        allocated_vcpu_milli,
        target_vcpu_milli,
        minimum_safe_vcpu_milli,
        observed_at,
        now,
    )
        && (observed_at != now ==> result == SignalClassification::InvalidInterval)
        && (scope == Some(ScopeEvidence::Incomplete) && observed_at == now
            ==> result == SignalClassification::IncompleteScope)
        && (observed_at == now && scope.is_none()
            ==> result == SignalClassification::MissingEvidence)
        && (observed_at == now && scope == Some(ScopeEvidence::Complete)
            && (fargate.is_none()
                || active_deployment.is_none()
                || protected.is_none()
                || guardrails_clear.is_none()
                || mean_cpu_percent.is_none()
                || metric_window_seconds.is_none()
                || allocated_vcpu_milli.is_none()
                || target_vcpu_milli.is_none()
                || minimum_safe_vcpu_milli.is_none())
            ==> result == SignalClassification::MissingEvidence)
        && (observed_at == now && scope == Some(ScopeEvidence::Complete)
            && fargate.is_some() && active_deployment.is_some() && protected.is_some()
            && guardrails_clear.is_some() && mean_cpu_percent.is_some()
            && metric_window_seconds.is_some() && allocated_vcpu_milli.is_some()
            && target_vcpu_milli.is_some() && minimum_safe_vcpu_milli.is_some()
            && mean_cpu_percent->Some_0 <= 100 && metric_window_seconds->Some_0 > 0
            && (fargate != Some(true) || active_deployment != Some(false)
                || protected != Some(false) || guardrails_clear != Some(true))
            ==> result == SignalClassification::NoMatch)
        && (observed_at == now && scope == Some(ScopeEvidence::Complete)
            && fargate == Some(true) && active_deployment == Some(false)
            && protected == Some(false) && guardrails_clear == Some(true)
            && mean_cpu_percent.is_some() && metric_window_seconds.is_some()
            && allocated_vcpu_milli.is_some() && target_vcpu_milli.is_some()
            && minimum_safe_vcpu_milli.is_some()
            && mean_cpu_percent->Some_0 <= 100 && metric_window_seconds->Some_0 > 0
            && (mean_cpu_percent->Some_0 >= CPU_UTILIZATION_THRESHOLD_PERCENT
                || metric_window_seconds->Some_0 < CPU_LOOKBACK_SECONDS)
            ==> result == SignalClassification::NoMatch)
        && (observed_at == now && scope == Some(ScopeEvidence::Complete)
            && fargate == Some(true) && active_deployment == Some(false)
            && protected == Some(false) && guardrails_clear == Some(true)
            && mean_cpu_percent.is_some() && metric_window_seconds.is_some()
            && allocated_vcpu_milli.is_some() && target_vcpu_milli.is_some()
            && minimum_safe_vcpu_milli.is_some()
            && mean_cpu_percent->Some_0 <= 100 && metric_window_seconds->Some_0 > 0
            && mean_cpu_percent->Some_0 < CPU_UTILIZATION_THRESHOLD_PERCENT
            && metric_window_seconds->Some_0 >= CPU_LOOKBACK_SECONDS
            && (allocated_vcpu_milli->Some_0 == 0 || target_vcpu_milli->Some_0 == 0
                || target_vcpu_milli->Some_0 >= allocated_vcpu_milli->Some_0
                || target_vcpu_milli->Some_0 < minimum_safe_vcpu_milli->Some_0)
            ==> result == SignalClassification::NoMatch)
        && (observed_at == now && scope == Some(ScopeEvidence::Complete)
            && fargate.is_some() && active_deployment.is_some() && protected.is_some()
            && guardrails_clear.is_some() && mean_cpu_percent.is_some()
            && metric_window_seconds.is_some() && allocated_vcpu_milli.is_some()
            && target_vcpu_milli.is_some() && minimum_safe_vcpu_milli.is_some()
            && fargate == Some(true) && active_deployment == Some(false)
            && protected == Some(false) && guardrails_clear == Some(true)
            && (mean_cpu_percent->Some_0 > 100 || metric_window_seconds->Some_0 == 0)
            ==> result == SignalClassification::InvalidInterval)
        && (observed_at == now && scope == Some(ScopeEvidence::Complete)
            && fargate.is_some() && active_deployment.is_some() && protected.is_some()
            && guardrails_clear.is_some() && mean_cpu_percent.is_some()
            && metric_window_seconds.is_some() && allocated_vcpu_milli.is_some()
            && target_vcpu_milli.is_some() && minimum_safe_vcpu_milli.is_some()
            && mean_cpu_percent->Some_0 <= 100 && metric_window_seconds->Some_0 > 0
            && (fargate != Some(true) || active_deployment != Some(false)
                || protected != Some(false) || guardrails_clear != Some(true))
            ==> result == SignalClassification::NoMatch)
        && (mean_cpu_percent.is_some() && metric_window_seconds.is_some()
        && allocated_vcpu_milli.is_some() && target_vcpu_milli.is_some()
        && minimum_safe_vcpu_milli.is_some()
        && fargate == Some(true) && active_deployment == Some(false)
        && protected == Some(false) && guardrails_clear == Some(true)
        && mean_cpu_percent->Some_0 < CPU_UTILIZATION_THRESHOLD_PERCENT
        && metric_window_seconds->Some_0 >= CPU_LOOKBACK_SECONDS
        && allocated_vcpu_milli->Some_0 > 0 && target_vcpu_milli->Some_0 > 0
        && target_vcpu_milli->Some_0 < allocated_vcpu_milli->Some_0
        && target_vcpu_milli->Some_0 >= minimum_safe_vcpu_milli->Some_0
        && observed_at == now && scope == Some(ScopeEvidence::Complete)
        ==> result == (SignalClassification::Eligible {
                vcpu_milli: (allocated_vcpu_milli->Some_0 - target_vcpu_milli->Some_0) as u32,
                memory_milli_mib: None,
            }))
        && (mean_cpu_percent.is_some() && metric_window_seconds.is_some()
            && allocated_vcpu_milli.is_some() && target_vcpu_milli.is_some()
            && minimum_safe_vcpu_milli.is_some()
            && fargate == Some(true) && active_deployment == Some(true)
            && protected == Some(false) && guardrails_clear == Some(true)
            && mean_cpu_percent->Some_0 < CPU_UTILIZATION_THRESHOLD_PERCENT
            && metric_window_seconds->Some_0 >= CPU_LOOKBACK_SECONDS
            && allocated_vcpu_milli->Some_0 > 0 && target_vcpu_milli->Some_0 > 0
            && target_vcpu_milli->Some_0 < allocated_vcpu_milli->Some_0
            && target_vcpu_milli->Some_0 >= minimum_safe_vcpu_milli->Some_0
            && observed_at == now && scope == Some(ScopeEvidence::Complete)
            ==> result == SignalClassification::NoMatch),
))]
pub fn classify_underutilized_service_signal(
    scope: Option<ScopeEvidence>,
    fargate: Option<bool>,
    active_deployment: Option<bool>,
    protected: Option<bool>,
    guardrails_clear: Option<bool>,
    mean_cpu_percent: Option<u8>,
    metric_window_seconds: Option<u64>,
    allocated_vcpu_milli: Option<u32>,
    target_vcpu_milli: Option<u32>,
    minimum_safe_vcpu_milli: Option<u32>,
    observed_at: u64,
    now: u64,
) -> SignalClassification {
    #[cfg(inventory_verus)]
    proof! { reveal(service_classification_spec); }
    if observed_at != now {
        #[cfg(inventory_verus)]
        proof! {
            reveal(service_classification_spec);
            assert(service_classification_spec(scope, fargate, active_deployment, protected, guardrails_clear, mean_cpu_percent, metric_window_seconds, allocated_vcpu_milli, target_vcpu_milli, minimum_safe_vcpu_milli, observed_at, now) == SignalClassification::InvalidInterval);
            assert(service_classification_spec(
                scope,
                fargate,
                active_deployment,
                protected,
                guardrails_clear,
                mean_cpu_percent,
                metric_window_seconds,
                allocated_vcpu_milli,
                target_vcpu_milli,
                minimum_safe_vcpu_milli,
                observed_at,
                now,
            ) == SignalClassification::InvalidInterval);
        }
        return SignalClassification::InvalidInterval;
    }
    if let Some(ScopeEvidence::Incomplete) = scope {
        return SignalClassification::IncompleteScope;
    }
    if scope_evidence_is_missing(scope) {
        #[cfg(inventory_verus)]
        proof! {
            reveal(service_classification_spec);
            assert(service_classification_spec(
                scope, fargate, active_deployment, protected, guardrails_clear,
                mean_cpu_percent, metric_window_seconds, allocated_vcpu_milli,
                target_vcpu_milli, minimum_safe_vcpu_milli, observed_at, now,
            ) == SignalClassification::MissingEvidence);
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
            assert(service_classification_spec(
                scope, fargate, active_deployment, protected, guardrails_clear,
                mean_cpu_percent, metric_window_seconds, allocated_vcpu_milli,
                target_vcpu_milli, minimum_safe_vcpu_milli, observed_at, now,
            ) == SignalClassification::MissingEvidence);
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
        return SignalClassification::InvalidInterval;
    }
    classify_service_values(
        cpu,
        window,
        allocated,
        target,
        minimum_safe,
        active_deployment,
        protected,
        fargate,
        guardrails_clear,
    )
}
