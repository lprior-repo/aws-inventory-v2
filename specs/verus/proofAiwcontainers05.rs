#![feature(proc_macro_hygiene)]
use vstd::prelude::*;

#[path = "../../crates/assessment/src/waste/wcontainers05/flux_core.rs"]
mod flux_core;
#[path = "../../crates/assessment/src/waste/wcontainers05_signal.rs"]
pub mod wcontainers05_signal;
use wcontainers05_signal::{
    ScopeEvidence, SignalClassification, CPU_LOOKBACK_SECONDS, ORPHAN_LOOKBACK_SECONDS,
};

verus! {

const NOW: u64 = 2_000_000_000;

fn witness_orphaned_task_positive() {
    let scope = Some(ScopeEvidence::Complete);
    let running = Some(true);
    let fargate = Some(true);
    let service_attached = Some(false);
    let started_at = Some(NOW - ORPHAN_LOOKBACK_SECONDS);
    let allocated_vcpu_milli = Some(1000);
    let allocated_memory_milli_mib = Some(1_024_000);
    let protected = Some(false);
    let observed_at = NOW;
    let now = NOW;
    let result = wcontainers05_signal::classify_orphan_task_signal(
        wcontainers05_signal::OrphanTaskSignalInput {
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
        },
    );

    assert(result == (SignalClassification::Eligible {
        vcpu_milli: 1000,
        memory_milli_mib: Some(1_024_000),
    }));
}

fn witness_orphaned_task_attached_adverse() {
    let scope = Some(ScopeEvidence::Complete);
    let running = Some(true);
    let fargate = Some(true);
    let service_attached = Some(true);
    let started_at = Some(NOW - ORPHAN_LOOKBACK_SECONDS);
    let allocated_vcpu_milli = Some(1000);
    let allocated_memory_milli_mib = Some(1_024_000);
    let protected = Some(false);
    let observed_at = NOW;
    let now = NOW;
    let result = wcontainers05_signal::classify_orphan_task_signal(
        wcontainers05_signal::OrphanTaskSignalInput {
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
        },
    );

    assert(result == SignalClassification::NoMatch);
}

fn witness_underutilized_service_positive() {
    let scope = Some(ScopeEvidence::Complete);
    let fargate = Some(true);
    let active_deployment = Some(false);
    let protected = Some(false);
    let guardrails_clear = Some(true);
    let mean_cpu_percent = Some(19);
    let metric_window_seconds = Some(CPU_LOOKBACK_SECONDS);
    let allocated_vcpu_milli = Some(2000);
    let target_vcpu_milli = Some(1000);
    let minimum_safe_vcpu_milli = Some(1000);
    let observed_at = NOW;
    let now = NOW;
    let result = wcontainers05_signal::classify_underutilized_service_signal(
        wcontainers05_signal::UnderutilizedServiceSignalInput {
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
        },
    );

    assert(result == (SignalClassification::Eligible { vcpu_milli: 1000, memory_milli_mib: None }));
}

fn witness_underutilized_service_active_adverse() {
    let scope = Some(ScopeEvidence::Complete);
    let fargate = Some(true);
    let active_deployment = Some(true);
    let protected = Some(false);
    let guardrails_clear = Some(true);
    let mean_cpu_percent = Some(19);
    let metric_window_seconds = Some(CPU_LOOKBACK_SECONDS);
    let allocated_vcpu_milli = Some(2000);
    let target_vcpu_milli = Some(1000);
    let minimum_safe_vcpu_milli = Some(1000);
    let observed_at = NOW;
    let now = NOW;
    let result = wcontainers05_signal::classify_underutilized_service_signal(
        wcontainers05_signal::UnderutilizedServiceSignalInput {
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
        },
    );

    assert(result == SignalClassification::NoMatch);
}

fn witness_orphaned_missing_scope() {
    let incomplete_scope = Some(ScopeEvidence::Incomplete);
    let incomplete_result = wcontainers05_signal::classify_orphan_task_signal(
        wcontainers05_signal::OrphanTaskSignalInput {
            scope: incomplete_scope,
            running: Some(true),
            fargate: Some(true),
            service_attached: Some(false),
            started_at: Some(NOW - ORPHAN_LOOKBACK_SECONDS),
            allocated_vcpu_milli: Some(1000),
            allocated_memory_milli_mib: Some(1_024_000),
            protected: Some(false),
            observed_at: NOW,
            now: NOW,
        },
    );
    assert(incomplete_result == SignalClassification::IncompleteScope);
    let scope = None;
    let running = Some(true);
    let fargate = Some(true);
    let service_attached = Some(false);
    let started_at = Some(NOW - ORPHAN_LOOKBACK_SECONDS);
    let allocated_vcpu_milli = Some(1000);
    let allocated_memory_milli_mib = Some(1_024_000);
    let protected = Some(false);
    let observed_at = NOW;
    let now = NOW;
    let result = wcontainers05_signal::classify_orphan_task_signal(
        wcontainers05_signal::OrphanTaskSignalInput {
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
        },
    );

    assert(result == SignalClassification::MissingEvidence);
}

fn main() {
    witness_orphaned_task_positive();
    witness_orphaned_task_attached_adverse();
    witness_underutilized_service_positive();
    witness_underutilized_service_active_adverse();
    witness_orphaned_missing_scope();
}

}
