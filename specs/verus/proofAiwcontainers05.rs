#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcontainers05_signal.rs"]
mod wcontainers05_signal;

use vstd::prelude::*;

verus! {

use wcontainers05_signal::*;

const NOW: u64 = 2_000_000_000;

/// The orphaned-task ID's production classifier accepts a complete, current,
/// unprotected standalone Fargate task at the inclusive 24-hour boundary.
fn witness_orphaned_task_positive() {
    assert(classify_orphan_task_signal(
        Some(ScopeEvidence::Complete),
        Some(true),
        Some(true),
        Some(false),
        Some(NOW - ORPHAN_LOOKBACK_SECONDS),
        Some(1000),
        Some(1_024_000),
        Some(false),
        NOW,
        NOW,
    ) == SignalClassification::Eligible { vcpu_milli: 1000, memory_milli_mib: Some(1_024_000) });
}

/// An explicitly attached task is the adverse case for the orphaned-task ID.
fn witness_orphaned_task_attached_adverse() {
    assert(classify_orphan_task_signal(
        Some(ScopeEvidence::Complete),
        Some(true),
        Some(true),
        Some(true),
        Some(NOW - ORPHAN_LOOKBACK_SECONDS),
        Some(1000),
        Some(1_024_000),
        Some(false),
        NOW,
        NOW,
    ) == SignalClassification::NoMatch);
}

/// The underutilized-service ID accepts a quiet, guardrail-approved positive
/// CPU reduction after a complete 14-day window.
fn witness_underutilized_service_positive() {
    assert(classify_underutilized_service_signal(
        Some(ScopeEvidence::Complete),
        Some(true),
        Some(false),
        Some(false),
        Some(true),
        Some(19),
        Some(CPU_LOOKBACK_SECONDS),
        Some(2000),
        Some(1000),
        Some(1000),
        NOW,
        NOW,
    ) == SignalClassification::Eligible { vcpu_milli: 1000, memory_milli_mib: None });
}

/// An active deployment is the adverse case for the underutilized-service ID.
fn witness_underutilized_service_active_adverse() {
    assert(classify_underutilized_service_signal(
        Some(ScopeEvidence::Complete),
        Some(true),
        Some(true),
        Some(false),
        Some(true),
        Some(19),
        Some(CPU_LOOKBACK_SECONDS),
        Some(2000),
        Some(1000),
        Some(1000),
        NOW,
        NOW,
    ) == SignalClassification::NoMatch);
}

fn main() {
    witness_orphaned_task_positive();
    witness_orphaned_task_attached_adverse();
    witness_underutilized_service_positive();
    witness_underutilized_service_active_adverse();
}

} // verus!
