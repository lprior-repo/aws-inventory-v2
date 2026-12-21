#[cfg(inventory_verus)]
use vstd::prelude::*;

pub const ORPHAN_LOOKBACK_SECONDS: u64 = 24 * 60 * 60;
pub const CPU_LOOKBACK_SECONDS: u64 = 14 * 24 * 60 * 60;
pub const CPU_UTILIZATION_THRESHOLD_PERCENT: u8 = 20;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeEvidence {
    Complete,
    Incomplete,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalClassification {
    MissingEvidence,
    IncompleteScope,
    InvalidInterval,
    NoMatch,
    Eligible {
        vcpu_milli: u32,
        memory_milli_mib: Option<u32>,
    },
}

/// Shared lower-level task predicate used by production assessment and Verus.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    running == Some(true) && fargate == Some(true) && service_attached == Some(false)
        && protected == Some(false) && started_at matches Some(started)
        && now >= started && now - started >= ORPHAN_LOOKBACK_SECONDS
        && allocated_vcpu_milli matches Some(vcpu) && vcpu > 0
        && allocated_memory_milli_mib matches Some(memory) && memory > 0
        && observed_at == now && scope == Some(ScopeEvidence::Complete)
        ==> result == SignalClassification::Eligible {
            vcpu_milli: vcpu,
            memory_milli_mib: Some(memory),
        },
    service_attached == Some(true) && running == Some(true) && fargate == Some(true)
        && protected == Some(false) && started_at matches Some(started)
        && now >= started && now - started >= ORPHAN_LOOKBACK_SECONDS
        && allocated_vcpu_milli matches Some(vcpu) && vcpu > 0
        && allocated_memory_milli_mib matches Some(memory) && memory > 0
        && observed_at == now && scope == Some(ScopeEvidence::Complete)
        ==> result == SignalClassification::NoMatch,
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
    if observed_at != now {
        return SignalClassification::InvalidInterval;
    }
    if scope == Some(ScopeEvidence::Incomplete) {
        return SignalClassification::IncompleteScope;
    }
    if scope != Some(ScopeEvidence::Complete)
        || running.is_none()
        || fargate.is_none()
        || service_attached.is_none()
        || started_at.is_none()
        || allocated_vcpu_milli.is_none()
        || allocated_memory_milli_mib.is_none()
        || protected.is_none()
    {
        return SignalClassification::MissingEvidence;
    }
    let (
        Some(true),
        Some(true),
        Some(false),
        Some(started_at),
        Some(vcpu_milli),
        Some(memory_milli_mib),
        Some(false),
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
        return SignalClassification::NoMatch;
    };
    let Some(age) = now.checked_sub(started_at) else {
        return SignalClassification::InvalidInterval;
    };
    if age < ORPHAN_LOOKBACK_SECONDS || vcpu_milli == 0 || memory_milli_mib == 0 {
        return SignalClassification::NoMatch;
    }
    SignalClassification::Eligible {
        vcpu_milli,
        memory_milli_mib: Some(memory_milli_mib),
    }
}

/// Shared lower-level service predicate used by production assessment and Verus.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    fargate == Some(true) && active_deployment == Some(false)
        && protected == Some(false) && guardrails_clear == Some(true)
        && mean_cpu_percent matches Some(cpu) && cpu < CPU_UTILIZATION_THRESHOLD_PERCENT
        && metric_window_seconds matches Some(window) && window >= CPU_LOOKBACK_SECONDS
        && allocated_vcpu_milli matches Some(allocated) && allocated > 0
        && target_vcpu_milli matches Some(target) && target > 0 && target < allocated
        && minimum_safe_vcpu_milli matches Some(minimum) && target >= minimum
        && observed_at == now && scope == Some(ScopeEvidence::Complete)
        ==> result == SignalClassification::Eligible {
            vcpu_milli: allocated - target,
            memory_milli_mib: None,
        },
    fargate == Some(true) && active_deployment == Some(true)
        && protected == Some(false) && guardrails_clear == Some(true)
        && mean_cpu_percent matches Some(cpu) && cpu < CPU_UTILIZATION_THRESHOLD_PERCENT
        && metric_window_seconds matches Some(window) && window >= CPU_LOOKBACK_SECONDS
        && allocated_vcpu_milli matches Some(allocated) && allocated > 0
        && target_vcpu_milli matches Some(target) && target > 0 && target < allocated
        && minimum_safe_vcpu_milli matches Some(minimum) && target >= minimum
        && observed_at == now && scope == Some(ScopeEvidence::Complete)
        ==> result == SignalClassification::NoMatch,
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
    if observed_at != now {
        return SignalClassification::InvalidInterval;
    }
    if scope == Some(ScopeEvidence::Incomplete) {
        return SignalClassification::IncompleteScope;
    }
    if scope != Some(ScopeEvidence::Complete)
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
        return SignalClassification::MissingEvidence;
    }
    let (
        Some(true),
        Some(false),
        Some(false),
        Some(true),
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
        return SignalClassification::NoMatch;
    };
    if cpu > 100 || window == 0 {
        return SignalClassification::InvalidInterval;
    }
    if window < CPU_LOOKBACK_SECONDS
        || cpu >= CPU_UTILIZATION_THRESHOLD_PERCENT
        || allocated == 0
        || target == 0
        || target >= allocated
        || target < minimum_safe
    {
        return SignalClassification::NoMatch;
    }
    SignalClassification::Eligible {
        vcpu_milli: allocated - target,
        memory_milli_mib: None,
    }
}
