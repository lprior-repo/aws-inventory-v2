#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcontainers02.rs"]
mod wcontainers02;

use vstd::prelude::*;
use wcontainers02::*;

verus! {

pub open spec fn mem_ev(requested: i128, p95: Observed, rate: Option<i128>) -> ContainerEvidence {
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
        cleanup_safety: CleanupSafety::Clear,
        memory_rate_per_mib_month: rate,
        reserved_unit_rate_per_month: None,
    }
}

pub open spec fn svc_ev(units: i128, assigned: Observed, rate: Option<i128>) -> ContainerEvidence {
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
        cleanup_safety: CleanupSafety::Clear,
        memory_rate_per_mib_month: None,
        reserved_unit_rate_per_month: rate,
    }
}

fn witness_memory_priced_exact_25pct() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 768 }),
{
    proof! {
            assert(call_ensures(classify,
                (CheckId::LowRequestedMemory, mem_ev(1024, Observed::Known(256), Some(1))),
                Classification::Priced { monthly_savings: 768 }));
        }
    classify(CheckId::LowRequestedMemory, mem_ev(1024, Observed::Known(256), Some(1)))
}

fn witness_memory_near_miss() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { delta: 767 }),
{
    proof! {
            assert(call_ensures(classify,
                (CheckId::LowRequestedMemory, mem_ev(1024, Observed::Known(257), Some(1))),
                Classification::BelowThreshold { delta: 767 }));
        }
    classify(CheckId::LowRequestedMemory, mem_ev(1024, Observed::Known(257), Some(1)))
}

fn witness_memory_missing_p95_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingP95Usage),
{
    proof! {
            assert(call_ensures(classify,
                (CheckId::LowRequestedMemory, mem_ev(1024, Observed::Missing, Some(1))),
                Classification::NotAssessed(NotAssessedReason::MissingP95Usage)));
        }
    classify(CheckId::LowRequestedMemory, mem_ev(1024, Observed::Missing, Some(1)))
}

fn witness_memory_missing_rate_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingUnitRate),
{
    proof! {
            assert(call_ensures(classify,
                (CheckId::LowRequestedMemory, mem_ev(1024, Observed::Known(256), None)),
                Classification::NotAssessed(NotAssessedReason::MissingUnitRate)));
        }
    classify(CheckId::LowRequestedMemory, mem_ev(1024, Observed::Known(256), None))
}

fn witness_memory_negative_request_invalid() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    proof! {
            assert(call_ensures(classify,
                (CheckId::LowRequestedMemory, mem_ev(-5, Observed::Known(1), Some(1))),
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)));
        }
    classify(CheckId::LowRequestedMemory, mem_ev(-5, Observed::Known(1), Some(1)))
}

fn witness_memory_zero_delta_no_claim() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { delta: 0 }),
{
    proof! {
            assert(call_ensures(classify,
                (CheckId::LowRequestedMemory, mem_ev(1024, Observed::Known(1024), Some(1))),
                Classification::BelowThreshold { delta: 0 }));
        }
    classify(CheckId::LowRequestedMemory, mem_ev(1024, Observed::Known(1024), Some(1)))
}

fn witness_memory_scaled_overflow_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
{
    proof! {
            assert(call_ensures(classify,
                (CheckId::LowRequestedMemory, mem_ev(i128::MAX, Observed::Known(i128::MAX), Some(1))),
                Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)));
        }
    classify(CheckId::LowRequestedMemory, mem_ev(i128::MAX, Observed::Known(i128::MAX), Some(1)))
}

fn witness_memory_savings_overflow_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
{
    proof! {
            assert(call_ensures(classify,
                (CheckId::LowRequestedMemory, mem_ev(2, Observed::Known(0), Some(i128::MAX))),
                Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)));
        }
    classify(CheckId::LowRequestedMemory, mem_ev(2, Observed::Known(0), Some(i128::MAX)))
}

fn witness_reserved_clear_recovers_pricing() -> (result: Classification)
    ensures result == Classification::Priced { monthly_savings: 30 },
{
    proof! {
        assert(call_ensures(classify,
            (CheckId::UnscheduledReservedCapacity, svc_ev(3, Observed::Known(0), Some(10))),
            Classification::Priced { monthly_savings: 30 }));
    }
    classify(CheckId::UnscheduledReservedCapacity, svc_ev(3, Observed::Known(0), Some(10)))
}

fn witness_reserved_protected_is_excluded() -> (result: Classification)
    ensures result == Classification::Excluded { reason: ExclusionReason::ProtectionEnabled },
{
    proof! {
        assert(call_ensures(classify,
            (CheckId::UnscheduledReservedCapacity, ContainerEvidence {
                cleanup_safety: CleanupSafety::ProtectionEnabled,
                ..svc_ev(3, Observed::Known(0), Some(10))
            }),
            Classification::Excluded { reason: ExclusionReason::ProtectionEnabled }));
    }
    classify(
        CheckId::UnscheduledReservedCapacity,
        ContainerEvidence {
            cleanup_safety: CleanupSafety::ProtectionEnabled,
            ..svc_ev(3, Observed::Known(0), Some(10))
        },
    )
}

fn witness_reserved_retained_is_excluded() -> (result: Classification)
    ensures result == Classification::Excluded { reason: ExclusionReason::RetentionPolicyActive },
{
    proof! {
        assert(call_ensures(classify,
            (CheckId::UnscheduledReservedCapacity, ContainerEvidence {
                cleanup_safety: CleanupSafety::RetentionActive,
                ..svc_ev(3, Observed::Known(0), Some(10))
            }),
            Classification::Excluded { reason: ExclusionReason::RetentionPolicyActive }));
    }
    classify(
        CheckId::UnscheduledReservedCapacity,
        ContainerEvidence {
            cleanup_safety: CleanupSafety::RetentionActive,
            ..svc_ev(3, Observed::Known(0), Some(10))
        },
    )
}

fn witness_reserved_unknown_safety_not_assessed() -> (result: Classification)
    ensures result == Classification::NotAssessed(NotAssessedReason::MissingCleanupSafety),
{
    proof! {
        assert(call_ensures(classify,
            (CheckId::UnscheduledReservedCapacity, ContainerEvidence {
                cleanup_safety: CleanupSafety::Unknown,
                ..svc_ev(3, Observed::Known(0), Some(10))
            }),
            Classification::NotAssessed(NotAssessedReason::MissingCleanupSafety)));
    }
    classify(
        CheckId::UnscheduledReservedCapacity,
        ContainerEvidence {
            cleanup_safety: CleanupSafety::Unknown,
            ..svc_ev(3, Observed::Known(0), Some(10))
        },
    )
}

fn witness_reserved_priced_zero_assigned() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 30 }),
{
    proof! {
            assert(call_ensures(classify,
                (CheckId::UnscheduledReservedCapacity, svc_ev(3, Observed::Known(0), Some(10))),
                Classification::Priced { monthly_savings: 30 }));
        }
    classify(CheckId::UnscheduledReservedCapacity, svc_ev(3, Observed::Known(0), Some(10)))
}

fn witness_reserved_one_assigned_below() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { delta: 1 }),
{
    proof! {
            assert(call_ensures(classify,
                (CheckId::UnscheduledReservedCapacity, svc_ev(3, Observed::Known(1), Some(10))),
                Classification::BelowThreshold { delta: 1 }));
        }
    classify(CheckId::UnscheduledReservedCapacity, svc_ev(3, Observed::Known(1), Some(10)))
}

fn witness_reserved_missing_assigned_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingAssignedTaskCount),
{
    proof! {
            assert(call_ensures(classify,
                (CheckId::UnscheduledReservedCapacity, svc_ev(3, Observed::Missing, Some(10))),
                Classification::NotAssessed(NotAssessedReason::MissingAssignedTaskCount)));
        }
    classify(CheckId::UnscheduledReservedCapacity, svc_ev(3, Observed::Missing, Some(10)))
}

fn witness_reserved_missing_rate_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingUnitRate),
{
    proof! {
            assert(call_ensures(classify,
                (CheckId::UnscheduledReservedCapacity, svc_ev(3, Observed::Known(0), None)),
                Classification::NotAssessed(NotAssessedReason::MissingUnitRate)));
        }
    classify(CheckId::UnscheduledReservedCapacity, svc_ev(3, Observed::Known(0), None))
}

fn witness_reserved_savings_overflow_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
{
    proof! {
            assert(call_ensures(classify,
                (CheckId::UnscheduledReservedCapacity, svc_ev(i128::MAX, Observed::Known(0), Some(2))),
                Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)));
        }
    classify(CheckId::UnscheduledReservedCapacity, svc_ev(i128::MAX, Observed::Known(0), Some(2)))
}

fn witness_kind_isolation() -> (result: bool)
    ensures
        result,
{
    proof! {
            assert(call_ensures(classify,
                (CheckId::UnscheduledReservedCapacity, mem_ev(1024, Observed::Known(256), Some(1))),
                Classification::NotEligible));
            assert(call_ensures(classify,
                (CheckId::LowRequestedMemory, svc_ev(3, Observed::Known(0), Some(10))),
                Classification::NotEligible));
        }
    classify(CheckId::UnscheduledReservedCapacity, mem_ev(1024, Observed::Known(256), Some(1)))
        == Classification::NotEligible && classify(
        CheckId::LowRequestedMemory,
        svc_ev(3, Observed::Known(0), Some(10)),
    ) == Classification::NotEligible
}

fn witness_idempotence() -> (result: bool)
    ensures
        result,
{
    let memory = mem_ev(1024, Observed::Known(256), Some(1));
    let service = svc_ev(3, Observed::Known(0), Some(10));
    let memory_first = classify(CheckId::LowRequestedMemory, memory);
    let memory_second = classify(CheckId::LowRequestedMemory, memory);
    let reserved_first = classify(CheckId::UnscheduledReservedCapacity, service);
    let reserved_second = classify(CheckId::UnscheduledReservedCapacity, service);
    memory_first == memory_second && reserved_first == reserved_second
}

/// Symbolic either-side memory contract, using the ID-local specification
/// of the same executable classifier rather than a second native implementation.
pub open spec fn wmem_symbolic(requested: i128, p95: i128) -> bool {
    match classification_model(
        CheckId::LowRequestedMemory,
        mem_ev(requested, Observed::Known(p95), Some(1)),
    ) {
        Classification::Priced { monthly_savings } => {
            monthly_savings as int == (requested as int - p95 as int) && requested > p95
                && p95 as int * 4 <= requested as int
        },
        Classification::BelowThreshold { delta } => {
            delta as int == requested as int - p95 as int && (p95 as int * 4 > requested as int
                || requested <= p95)
        },
        _ => false,
    }
}

fn witness_memory_symbolic_either_side() {
    assert(forall|requested: i128, p95: i128|
        0 <= requested && 0 <= p95 && p95 <= requested && p95 as int * 4 <= i128::MAX as int
            ==> wmem_symbolic(requested, p95));
}

/// Symbolic reservation contract: positive units with zero assigned tasks
/// price units x rate; any assigned task reports the assigned count.
pub open spec fn wres_symbolic(units: i128, assigned: i128) -> bool {
    match classification_model(
        CheckId::UnscheduledReservedCapacity,
        svc_ev(units, Observed::Known(assigned), Some(1)),
    ) {
        Classification::Priced { monthly_savings } => units > 0 && assigned == 0
            && monthly_savings as int == units as int,
        Classification::BelowThreshold { delta } => delta as int == assigned as int,
        _ => false,
    }
}

fn witness_reserved_symbolic_either_side() {
    assert(forall|units: i128, assigned: i128|
        0 <= units && 0 <= assigned ==> wres_symbolic(units, assigned));
}

fn main() {
}

} // verus!
