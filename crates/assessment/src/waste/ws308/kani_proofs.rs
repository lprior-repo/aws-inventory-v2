use super::*;

#[kani::proof]
#[kani::unwind(8)]
fn exact_duration_threshold_and_one_day_short_are_distinct_for_every_id() {
    for id in CheckId::ALL {
        let kind = id.policy().eligible_kind;
        let mut evidence = DeleteEvidence {
            subject: "bucket/key/version", evidence_reference: "event-1", storage_kind: kind,
            object_size_bytes: 3_u64 << 30, stored_from_day: Some(10), deleted_at_day: Some(10),
            lookback_start_day: Some(0), dependency_scope_complete: true, delete_observed: true,
            protected_or_retained: false,
        };
        evidence.deleted_at_day = Some(10 + id.minimum_days());
        assert_eq!(assess(id, evidence, None, Currency::USD), Assessment::NoMatch);
        evidence.deleted_at_day = Some(9 + id.minimum_days());
        assert!(matches!(assess(id, evidence, None, Currency::USD),
            Assessment::NotAssessed(NotAssessedReason::MissingRate)));
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_is_unknown_instead_of_double_counted() {
    let evidence = DeleteEvidence {
        subject: "bucket/key/version", evidence_reference: "event-1",
        storage_kind: StorageKind::StandardIa, object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10), deleted_at_day: Some(39), lookback_start_day: Some(0),
        dependency_scope_complete: true, delete_observed: true, protected_or_retained: false,
    };
    let result = assess_batch(&[evidence, evidence], [None; 5], Currency::USD);
    assert!(matches!(result, Ok(items) if items.len() == 1 &&
        items[0].result == Assessment::NotAssessed(NotAssessedReason::DuplicateEvidence)));
}

#[kani::proof]
#[kani::unwind(8)]
fn retention_blocks_cost_even_with_a_valid_early_delete() {
    let evidence = DeleteEvidence {
        subject: "bucket/key/version", evidence_reference: "event-1",
        storage_kind: StorageKind::StandardIa, object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10), deleted_at_day: Some(39), lookback_start_day: Some(0),
        dependency_scope_complete: true, delete_observed: true, protected_or_retained: true,
    };
    assert_eq!(assess(CheckId::StandardIaEarlyDelete, evidence, None, Currency::USD),
        Assessment::NotAssessed(NotAssessedReason::ProtectedOrRetained));
}

#[kani::proof]
#[kani::unwind(8)]
fn missing_interval_scope_and_live_counterexample_never_price() {
    let mut evidence = DeleteEvidence {
        subject: "bucket/key/version", evidence_reference: "event-1",
        storage_kind: StorageKind::StandardIa, object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10), deleted_at_day: Some(39), lookback_start_day: Some(0),
        dependency_scope_complete: true, delete_observed: true, protected_or_retained: false,
    };
    evidence.stored_from_day = None;
    assert!(matches!(assess(CheckId::StandardIaEarlyDelete, evidence, None, Currency::USD),
        Assessment::NotAssessed(NotAssessedReason::MissingObservation)));
    evidence.stored_from_day = Some(10);
    evidence.dependency_scope_complete = false;
    assert!(matches!(assess(CheckId::StandardIaEarlyDelete, evidence, None, Currency::USD),
        Assessment::NotAssessed(NotAssessedReason::MissingDependencyScope)));
    evidence.dependency_scope_complete = true;
    evidence.delete_observed = false;
    assert_eq!(assess(CheckId::StandardIaEarlyDelete, evidence, None, Currency::USD), Assessment::NoMatch);
}
