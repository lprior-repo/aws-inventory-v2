#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcontainers02.rs"]
mod wcontainers02;

use vstd::prelude::*;
use wcontainers02::*;

verus! {

fn mem_ev(
    requested: i128,
    p95: Observed,
    rate: Option<i128>,
    family: TaskDefinitionFamily,
) -> (result: ContainerEvidence)
    ensures
        result.kind == ResourceKind::EcsTaskDefinition,
        result.requested_mib == Observed::Known(requested),
        result.p95_used_mib == p95,
        result.task_definition_revision == Observed::Known(7),
        result.task_definition_family == ObservedFamily::known_spec(family),
        result.active_task_definition_family == ObservedFamily::known_spec(family),
        result.metric_task_definition_family == ObservedFamily::known_spec(family),
        result.memory_window_task_definition_family == ObservedFamily::known_spec(family),
        ObservedFamily::is_known(result.task_definition_family),
        ObservedFamily::is_known(result.active_task_definition_family),
        ObservedFamily::is_known(result.metric_task_definition_family),
        ObservedFamily::is_known(result.memory_window_task_definition_family),
        ObservedFamily::known_family(result.task_definition_family) == family,
        ObservedFamily::known_family(result.active_task_definition_family) == family,
        ObservedFamily::known_family(result.metric_task_definition_family) == family,
        ObservedFamily::known_family(result.memory_window_task_definition_family) == family,
        result.active_task_definition_revision == Observed::Known(7),
        result.metric_task_definition_revision == Observed::Known(7),
        result.memory_window_task_definition_revision == Observed::Known(7),
        result.memory_window_start_day == Observed::Known(0),
        result.memory_window_end_day == Observed::Known(30),
        result.memory_window_sample_count == Observed::Known(30),
        result.memory_window_required_sample_count == Observed::Known(30),
        result.memory_window_covered_day_count == Observed::Known(30),
        result.p95_sample_count == Observed::Known(30),
        result.p95_required_sample_count == Observed::Known(30),
        result.p95_covered_day_count == Observed::Known(30),
        result.p95_window_start_day == Observed::Known(0),
        result.p95_window_end_day == Observed::Known(30),
        result.memory_window_complete,
        result.reserved_units == Observed::Missing,
        result.assigned_tasks == Observed::Missing,
        result.schedule_window_start_day == Observed::Missing,
        result.schedule_window_end_day == Observed::Missing,
        result.schedule_window_covered_day_count == Observed::Missing,
        result.task_history_start_day == Observed::Missing,
        result.task_history_end_day == Observed::Missing,
        result.task_history_covered_day_count == Observed::Missing,
        !result.standby,
        result.cleanup_safety == CleanupSafety::Clear,
        result.memory_rate_per_mib_month == rate,
        result.reserved_unit_rate_per_month == None::<i128>,
{
    ContainerEvidence {
        kind: ResourceKind::EcsTaskDefinition,
        requested_mib: Observed::Known(requested),
        p95_used_mib: p95,
        task_definition_revision: Observed::Known(7),
        task_definition_family: ObservedFamily::known(family),
        active_task_definition_revision: Observed::Known(7),
        active_task_definition_family: ObservedFamily::known(family),
        metric_task_definition_revision: Observed::Known(7),
        metric_task_definition_family: ObservedFamily::known(family),
        memory_window_task_definition_revision: Observed::Known(7),
        memory_window_task_definition_family: ObservedFamily::known(family),
        memory_window_start_day: Observed::Known(0),
        memory_window_end_day: Observed::Known(30),
        memory_window_sample_count: Observed::Known(30),
        memory_window_required_sample_count: Observed::Known(30),
        memory_window_covered_day_count: Observed::Known(30),
        p95_sample_count: Observed::Known(30),
        p95_required_sample_count: Observed::Known(30),
        p95_covered_day_count: Observed::Known(30),
        p95_window_start_day: Observed::Known(0),
        p95_window_end_day: Observed::Known(30),
        memory_window_complete: true,
        reserved_units: Observed::Missing,
        assigned_tasks: Observed::Missing,
        schedule_window_start_day: Observed::Missing,
        schedule_window_end_day: Observed::Missing,
        schedule_window_covered_day_count: Observed::Missing,
        task_history_start_day: Observed::Missing,
        task_history_end_day: Observed::Missing,
        task_history_covered_day_count: Observed::Missing,
        standby: false,
        cleanup_safety: CleanupSafety::Clear,
        memory_rate_per_mib_month: rate,
        reserved_unit_rate_per_month: None,
    }
}

fn svc_ev(units: i128, assigned: Observed, rate: Option<i128>) -> (result: ContainerEvidence)
    ensures
        result.kind == ResourceKind::EcsService,
        result.requested_mib == Observed::Missing,
        result.p95_used_mib == Observed::Missing,
        result.task_definition_revision == Observed::Missing,
        result.active_task_definition_revision == Observed::Missing,
        result.metric_task_definition_revision == Observed::Missing,
        result.memory_window_task_definition_revision == Observed::Missing,
        result.memory_window_start_day == Observed::Missing,
        result.memory_window_end_day == Observed::Missing,
        !result.memory_window_complete,
        result.reserved_units == Observed::Known(units),
        result.assigned_tasks == assigned,
        result.schedule_window_start_day == Observed::Known(0),
        result.schedule_window_end_day == Observed::Known(30),
        result.schedule_window_covered_day_count == Observed::Known(30),
        result.task_history_start_day == Observed::Known(0),
        result.task_history_end_day == Observed::Known(30),
        result.task_history_covered_day_count == Observed::Known(30),
        !result.standby,
        result.cleanup_safety == CleanupSafety::Clear,
        result.memory_rate_per_mib_month == None::<i128>,
        result.reserved_unit_rate_per_month == rate,
{
    ContainerEvidence {
        kind: ResourceKind::EcsService,
        requested_mib: Observed::Missing,
        p95_used_mib: Observed::Missing,
        task_definition_revision: Observed::Missing,
        task_definition_family: ObservedFamily::missing(),
        active_task_definition_revision: Observed::Missing,
        active_task_definition_family: ObservedFamily::missing(),
        metric_task_definition_revision: Observed::Missing,
        metric_task_definition_family: ObservedFamily::missing(),
        memory_window_task_definition_revision: Observed::Missing,
        memory_window_task_definition_family: ObservedFamily::missing(),
        memory_window_start_day: Observed::Missing,
        memory_window_end_day: Observed::Missing,
        memory_window_sample_count: Observed::Missing,
        memory_window_required_sample_count: Observed::Missing,
        memory_window_covered_day_count: Observed::Missing,
        p95_sample_count: Observed::Missing,
        p95_required_sample_count: Observed::Missing,
        p95_covered_day_count: Observed::Missing,
        p95_window_start_day: Observed::Missing,
        p95_window_end_day: Observed::Missing,
        memory_window_complete: false,
        reserved_units: Observed::Known(units),
        assigned_tasks: assigned,
        schedule_window_start_day: Observed::Known(0),
        schedule_window_end_day: Observed::Known(30),
        schedule_window_covered_day_count: Observed::Known(30),
        task_history_start_day: Observed::Known(0),
        task_history_end_day: Observed::Known(30),
        task_history_covered_day_count: Observed::Known(30),
        standby: false,
        cleanup_safety: CleanupSafety::Clear,
        memory_rate_per_mib_month: None,
        reserved_unit_rate_per_month: rate,
    }
}

fn witness_memory_exact_threshold() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 768 }),
{
    let evidence = mem_ev(
        1024,
        Observed::Known(256),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(mem_classification_model(evidence) == (Classification::Priced { monthly_savings: 768 }));
    assert(result == (Classification::Priced { monthly_savings: 768 }));
    result
}

fn witness_memory_one_mib_outside_threshold() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { delta: 767 }),
{
    let evidence = mem_ev(
        1024,
        Observed::Known(257),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(mem_classification_model(evidence) == (Classification::BelowThreshold { delta: 767 }));
    assert(result == (Classification::BelowThreshold { delta: 767 }));
    result
}

fn witness_memory_stale_active_revision() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
{
    let complete = mem_ev(
        1024,
        Observed::Known(256),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let evidence = ContainerEvidence {
        active_task_definition_revision: Observed::Known(8),
        ..complete
    };
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
    result
}

fn witness_memory_stale_metric_revision() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
{
    let complete = mem_ev(
        1024,
        Observed::Known(256),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let evidence = ContainerEvidence {
        metric_task_definition_revision: Observed::Known(8),
        ..complete
    };
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
    result
}

fn witness_memory_matching_revisions() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 768 }),
{
    let evidence = mem_ev(
        1024,
        Observed::Known(256),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(mem_classification_model(evidence) == (Classification::Priced { monthly_savings: 768 }));
    assert(result == (Classification::Priced { monthly_savings: 768 }));
    result
}

fn witness_memory_missing_observation() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingP95Usage),
{
    let evidence = mem_ev(
        1024,
        Observed::Missing,
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingP95Usage));
    result
}

fn witness_memory_incomplete_interval() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
{
    let complete = mem_ev(
        1024,
        Observed::Known(256),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let evidence = ContainerEvidence { memory_window_complete: false, ..complete };
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
    result
}

fn witness_memory_missing_task_family() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
{
    let complete = mem_ev(
        1024,
        Observed::Known(0),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let evidence = ContainerEvidence {
        task_definition_family: ObservedFamily::missing(),
        ..complete
    };
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
    result
}

fn witness_memory_sparse_window_coverage() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
{
    let complete = mem_ev(
        1024,
        Observed::Known(0),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let evidence = ContainerEvidence { memory_window_sample_count: Observed::Known(1), ..complete };
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
    result
}

fn witness_memory_clustered_day_coverage() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
{
    let complete = mem_ev(
        1024,
        Observed::Known(256),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let evidence = ContainerEvidence {
        memory_window_covered_day_count: Observed::Known(1),
        p95_covered_day_count: Observed::Known(1),
        ..complete
    };
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
    result
}

fn witness_memory_sparse_p95_coverage() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
{
    let complete = mem_ev(
        1024,
        Observed::Known(0),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let evidence = ContainerEvidence { p95_sample_count: Observed::Known(1), ..complete };
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
    result
}

fn witness_memory_p95_window_mismatch() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
{
    let complete = mem_ev(
        1024,
        Observed::Known(0),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let evidence = ContainerEvidence { p95_window_end_day: Observed::Known(29), ..complete };
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
    result
}

fn witness_memory_missing_revision() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingTaskDefinitionRevision),
{
    let complete = mem_ev(
        1024,
        Observed::Known(256),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let evidence = ContainerEvidence { task_definition_revision: Observed::Missing, ..complete };
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingTaskDefinitionRevision));
    result
}

fn witness_memory_missing_rate() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingUnitRate),
{
    let evidence = mem_ev(
        1024,
        Observed::Known(256),
        None,
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingUnitRate));
    result
}

fn witness_memory_invalid_quantity() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    let evidence = mem_ev(
        -5,
        Observed::Known(1),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    result
}

fn witness_memory_zero_delta() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { delta: 0 }),
{
    let evidence = mem_ev(
        1024,
        Observed::Known(1024),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == (Classification::BelowThreshold { delta: 0 }));
    result
}

fn witness_memory_arithmetic_overflow() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
{
    let evidence = mem_ev(
        i128::MAX,
        Observed::Known(i128::MAX),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
    result
}

fn witness_memory_savings_overflow() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
{
    let evidence = mem_ev(
        2,
        Observed::Known(0),
        Some(i128::MAX),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
    result
}

fn witness_memory_stale_window_revision() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
{
    let complete = mem_ev(
        1024,
        Observed::Known(256),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let evidence = ContainerEvidence {
        memory_window_task_definition_revision: Observed::Known(8),
        ..complete
    };
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
    result
}

fn witness_memory_short_interval_is_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
{
    let complete = mem_ev(
        1024,
        Observed::Known(256),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let evidence = ContainerEvidence { memory_window_end_day: Observed::Known(29), ..complete };
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
    result
}

fn witness_memory_missing_interval_is_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
{
    let complete = mem_ev(
        1024,
        Observed::Known(256),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let evidence = ContainerEvidence { memory_window_end_day: Observed::Missing, ..complete };
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
    result
}

fn witness_memory_partial_observation() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
{
    let evidence = mem_ev(
        1024,
        Observed::Partial,
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let result = classify(CheckId::LowRequestedMemory, evidence);
    reveal(classification_model);
    reveal(mem_classification_model);
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
    result
}

fn witness_reservation_zero_assigned() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 30 }),
{
    let evidence = svc_ev(3, Observed::Known(0), Some(10));
    let result = classify(CheckId::UnscheduledReservedCapacity, evidence);
    assert(result == (Classification::Priced { monthly_savings: 30 }));
    result
}

fn witness_reservation_exactly_one_unit() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 10 }),
{
    let evidence = svc_ev(1, Observed::Known(0), Some(10));
    let result = classify(CheckId::UnscheduledReservedCapacity, evidence);
    assert(result == (Classification::Priced { monthly_savings: 10 }));
    result
}

fn witness_reservation_one_assigned() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { delta: 1 }),
{
    let evidence = svc_ev(3, Observed::Known(1), Some(10));
    let result = classify(CheckId::UnscheduledReservedCapacity, evidence);
    assert(result == (Classification::BelowThreshold { delta: 1 }));
    result
}

fn witness_reservation_missing_assigned() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingAssignedTaskCount),
{
    let evidence = svc_ev(3, Observed::Missing, Some(10));
    let result = classify(CheckId::UnscheduledReservedCapacity, evidence);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingAssignedTaskCount));
    result
}

fn witness_reservation_short_window_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
{
    let complete = svc_ev(3, Observed::Known(0), Some(10));
    let evidence = ContainerEvidence {
        schedule_window_end_day: Observed::Known(1),
        schedule_window_covered_day_count: Observed::Known(1),
        task_history_end_day: Observed::Known(1),
        task_history_covered_day_count: Observed::Known(1),
        ..complete
    };
    let result = classify(CheckId::UnscheduledReservedCapacity, evidence);
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
    result
}

fn witness_reservation_missing_window() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
{
    let complete = svc_ev(3, Observed::Known(0), Some(10));
    let evidence = ContainerEvidence {
        task_history_end_day: Observed::Known(0),
        task_history_covered_day_count: Observed::Known(0),
        ..complete
    };
    let result = classify(CheckId::UnscheduledReservedCapacity, evidence);
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
    result
}

fn witness_reservation_incomplete_schedule() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
{
    let complete = svc_ev(3, Observed::Known(0), Some(10));
    let evidence = ContainerEvidence {
        schedule_window_end_day: Observed::Known(0),
        schedule_window_covered_day_count: Observed::Known(0),
        ..complete
    };
    let result = classify(CheckId::UnscheduledReservedCapacity, evidence);
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
    result
}

fn witness_reservation_partial_assigned() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
{
    let evidence = svc_ev(3, Observed::Partial, Some(10));
    let result = classify(CheckId::UnscheduledReservedCapacity, evidence);
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
    result
}

fn witness_reservation_arithmetic_overflow() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
{
    let evidence = svc_ev(i128::MAX, Observed::Known(0), Some(2));
    let result = classify(CheckId::UnscheduledReservedCapacity, evidence);
    assert(result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
    result
}

fn witness_reservation_partial_units() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
{
    let complete = svc_ev(3, Observed::Known(0), Some(10));
    let evidence = ContainerEvidence { reserved_units: Observed::Partial, ..complete };
    let result = classify(CheckId::UnscheduledReservedCapacity, evidence);
    assert(result == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
    result
}

fn witness_reservation_missing_rate() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingUnitRate),
{
    let evidence = svc_ev(3, Observed::Known(0), None);
    let result = classify(CheckId::UnscheduledReservedCapacity, evidence);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingUnitRate));
    result
}

fn witness_reservation_protection() -> (result: Classification)
    ensures
        result == (Classification::Excluded { reason: ExclusionReason::ProtectionEnabled }),
{
    let complete = svc_ev(3, Observed::Known(0), Some(10));
    let evidence = ContainerEvidence {
        cleanup_safety: CleanupSafety::ProtectionEnabled,
        ..complete
    };
    let result = classify(CheckId::UnscheduledReservedCapacity, evidence);
    assert(result == (Classification::Excluded { reason: ExclusionReason::ProtectionEnabled }));
    result
}

fn witness_reservation_retention() -> (result: Classification)
    ensures
        result == (Classification::Excluded { reason: ExclusionReason::RetentionPolicyActive }),
{
    let complete = svc_ev(3, Observed::Known(0), Some(10));
    let evidence = ContainerEvidence { cleanup_safety: CleanupSafety::RetentionActive, ..complete };
    let result = classify(CheckId::UnscheduledReservedCapacity, evidence);
    assert(result == (Classification::Excluded { reason: ExclusionReason::RetentionPolicyActive }));
    result
}

fn witness_reservation_unknown_safety() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingCleanupSafety),
{
    let complete = svc_ev(3, Observed::Known(0), Some(10));
    let evidence = ContainerEvidence { cleanup_safety: CleanupSafety::Unknown, ..complete };
    let result = classify(CheckId::UnscheduledReservedCapacity, evidence);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingCleanupSafety));
    result
}

fn witness_reservation_standby() -> (result: Classification)
    ensures
        result == (Classification::Excluded { reason: ExclusionReason::Standby }),
{
    let complete = svc_ev(3, Observed::Known(0), Some(10));
    let evidence = ContainerEvidence { standby: true, ..complete };
    let result = classify(CheckId::UnscheduledReservedCapacity, evidence);
    assert(result == (Classification::Excluded { reason: ExclusionReason::Standby }));
    result
}

fn witness_check_id_kind_isolation() -> (result: bool)
    ensures
        result,
{
    let service = svc_ev(3, Observed::Known(0), Some(10));
    let memory_result = classify(CheckId::LowRequestedMemory, service);
    assert(memory_result == Classification::NotEligible);
    let task = mem_ev(
        1024,
        Observed::Known(256),
        Some(1),
        TaskDefinitionFamily::from_single_ascii(65u8).unwrap(),
    );
    let reservation_result = classify(CheckId::UnscheduledReservedCapacity, task);
    assert(reservation_result == Classification::NotEligible);
    true
}

fn main() {
}

}
