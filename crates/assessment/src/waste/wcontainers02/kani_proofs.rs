//! Kani harnesses for wcontainers02: exact threshold either side, duplicate
//! evidence idempotence, standby exclusion, and not-assessed gating.

use super::{
    CheckId, Classification, ContainerEvidence, ExclusionReason, NotAssessedReason, Observed,
    ResourceKind, classify,
};

fn memory_ev(requested: i128, p95: Observed, rate: Option<i128>) -> ContainerEvidence {
    ContainerEvidence {
        kind: ResourceKind::EcsTaskDefinition,
        requested_mib: Observed::Known(requested),
        p95_used_mib: p95,
        task_definition_revision: Observed::Known(7),
        memory_window_complete: true,
        reserved_units: Observed::Missing,
        assigned_tasks: Observed::Missing,
        schedule_window_complete: false,
        task_history_complete: false,
        standby: false,
        memory_rate_per_mib_month: rate,
        reserved_unit_rate_per_month: None,
    }
}

fn service_ev(units: i128, assigned: Observed, rate: Option<i128>) -> ContainerEvidence {
    ContainerEvidence {
        kind: ResourceKind::EcsService,
        requested_mib: Observed::Missing,
        p95_used_mib: Observed::Missing,
        task_definition_revision: Observed::Missing,
        memory_window_complete: false,
        reserved_units: Observed::Known(units),
        assigned_tasks: assigned,
        schedule_window_complete: true,
        task_history_complete: true,
        standby: false,
        memory_rate_per_mib_month: None,
        reserved_unit_rate_per_month: rate,
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn memory_threshold_exact_either_side() {
    let requested: i128 = kani::any();
    kani::assume(requested >= 1 && requested <= 4096);
    let p95: i128 = kani::any();
    kani::assume(p95 >= 0 && p95 <= requested);
    let c = classify(
        CheckId::LowRequestedMemory,
        memory_ev(requested, Observed::Known(p95), Some(1)),
    );
    match c {
        Classification::Priced { monthly_savings } => {
            assert(monthly_savings == requested - p95);
            assert(p95 * 4 <= requested);
            assert(requested - p95 > 0);
        }
        Classification::BelowThreshold { delta } => {
            assert(delta == requested - p95);
            assert(p95 * 4 > requested || requested - p95 <= 0);
        }
        _ => unreachable!(),
    }
}

#[kani::proof]
fn memory_concrete_boundary_1024() {
    let at = classify(
        CheckId::LowRequestedMemory,
        memory_ev(1024, Observed::Known(256), Some(1)),
    );
    assert_eq!(
        at,
        Classification::Priced {
            monthly_savings: 768
        }
    );
    let over = classify(
        CheckId::LowRequestedMemory,
        memory_ev(1024, Observed::Known(257), Some(1)),
    );
    assert_eq!(over, Classification::BelowThreshold { delta: 767 });
}

#[kani::proof]
fn duplicate_evidence_is_idempotent() {
    let requested: i128 = kani::any();
    kani::assume(requested >= 0 && requested <= 4096);
    let p95: i128 = kani::any();
    kani::assume(p95 >= 0 && p95 <= 4096);
    let rate: i128 = kani::any();
    kani::assume(rate >= 0 && rate <= 1000);
    let ev = memory_ev(requested, Observed::Known(p95), Some(rate));
    let a = classify(CheckId::LowRequestedMemory, ev);
    let b = classify(CheckId::LowRequestedMemory, ev);
    assert_eq!(a, b);
}

#[kani::proof]
fn standby_blocks_pricing_and_guidance() {
    let units: i128 = kani::any();
    kani::assume(units >= 1 && units <= 1000);
    let rate: i128 = kani::any();
    kani::assume(rate >= 0 && rate <= 1000);
    let mut ev = service_ev(units, Observed::Known(0), Some(rate));
    ev.standby = true;
    let c = classify(CheckId::UnscheduledReservedCapacity, ev);
    assert_eq!(
        c,
        Classification::Excluded {
            reason: ExclusionReason::Standby
        }
    );
    assert!(!matches!(c, Classification::Priced { .. }));
}

#[kani::proof]
fn missing_rate_is_not_assessed_not_priced() {
    let c = classify(
        CheckId::LowRequestedMemory,
        memory_ev(1024, Observed::Known(256), None),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingUnitRate)
    );
    let c2 = classify(
        CheckId::UnscheduledReservedCapacity,
        service_ev(3, Observed::Known(0), None),
    );
    assert_eq!(
        c2,
        Classification::NotAssessed(NotAssessedReason::MissingUnitRate)
    );
}

#[kani::proof]
fn reserved_zero_assigned_prices_positive_units() {
    let units: i128 = kani::any();
    kani::assume(units >= 1 && units <= 10000);
    let rate: i128 = kani::any();
    kani::assume(rate >= 0 && rate <= 10000);
    let c = classify(
        CheckId::UnscheduledReservedCapacity,
        service_ev(units, Observed::Known(0), Some(rate)),
    );
    match c {
        Classification::Priced { monthly_savings } => assert(monthly_savings == units * rate),
        _ => unreachable!(),
    }
    let c2 = classify(
        CheckId::UnscheduledReservedCapacity,
        service_ev(units, Observed::Known(1), Some(rate)),
    );
    match c2 {
        Classification::BelowThreshold { delta } => assert(delta == 1),
        _ => unreachable!(),
    }
}
