#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/ws308/core.rs"]
mod ws308;

use vstd::prelude::*;
use ws308::{classify, CheckId, Decision, DeleteEvidence, DeleteObservation, Eligibility, StorageKind};

verus! {
    fn witness_standard_ia_cost() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::StandardIa, object_size_bytes: 3_u64 << 30,
            stored_from_day: Some(10), deleted_at_day: Some(39), lookback_start_day: Some(0),
            dependency_scope_complete: true, delete_observation: DeleteObservation::Observed, protected_or_retained: false };
        assert(classify(CheckId::StandardIaEarlyDelete, evidence)
            == Decision::Eligible(Eligibility { check_id: CheckId::StandardIaEarlyDelete,
                subject: evidence.subject, evidence_reference: evidence.evidence_reference,
                period_day: 39, days_short: 1 }));
    }

    fn witness_one_zone_cost() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::OneZoneIa, object_size_bytes: 3_u64 << 30,
            stored_from_day: Some(10), deleted_at_day: Some(39), lookback_start_day: Some(0),
            dependency_scope_complete: true, delete_observation: DeleteObservation::Observed, protected_or_retained: false };
        assert(classify(CheckId::OneZoneIaEarlyDelete, evidence)
            == Decision::Eligible(Eligibility { check_id: CheckId::OneZoneIaEarlyDelete,
                subject: evidence.subject, evidence_reference: evidence.evidence_reference,
                period_day: 39, days_short: 1 }));
    }

    fn witness_glacier_instant_cost() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::GlacierInstantRetrieval, object_size_bytes: 3_u64 << 30,
            stored_from_day: Some(10), deleted_at_day: Some(99), lookback_start_day: Some(0),
            dependency_scope_complete: true, delete_observation: DeleteObservation::Observed, protected_or_retained: false };
        assert(classify(CheckId::GlacierInstantRetrievalEarlyDelete, evidence)
            == Decision::Eligible(Eligibility { check_id: CheckId::GlacierInstantRetrievalEarlyDelete,
                subject: evidence.subject, evidence_reference: evidence.evidence_reference,
                period_day: 99, days_short: 1 }));
    }

    fn witness_glacier_flexible_cost() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::GlacierFlexibleRetrieval, object_size_bytes: 3_u64 << 30,
            stored_from_day: Some(10), deleted_at_day: Some(99), lookback_start_day: Some(0),
            dependency_scope_complete: true, delete_observation: DeleteObservation::Observed, protected_or_retained: false };
        assert(classify(CheckId::GlacierFlexibleRetrievalEarlyDelete, evidence)
            == Decision::Eligible(Eligibility { check_id: CheckId::GlacierFlexibleRetrievalEarlyDelete,
                subject: evidence.subject, evidence_reference: evidence.evidence_reference,
                period_day: 99, days_short: 1 }));
    }

    fn witness_glacier_deep_cost() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::GlacierDeepArchive, object_size_bytes: 3_u64 << 30,
            stored_from_day: Some(10), deleted_at_day: Some(189), lookback_start_day: Some(0),
            dependency_scope_complete: true, delete_observation: DeleteObservation::Observed, protected_or_retained: false };
        assert(classify(CheckId::GlacierDeepArchiveEarlyDelete, evidence)
            == Decision::Eligible(Eligibility { check_id: CheckId::GlacierDeepArchiveEarlyDelete,
                subject: evidence.subject, evidence_reference: evidence.evidence_reference,
                period_day: 189, days_short: 1 }));
    }

    fn witness_missing_interval_unknown() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::StandardIa, object_size_bytes: 3_u64 << 30,
            stored_from_day: None, deleted_at_day: Some(39), lookback_start_day: Some(0),
            dependency_scope_complete: true, delete_observation: DeleteObservation::Observed, protected_or_retained: false };
        assert(classify(CheckId::StandardIaEarlyDelete, evidence)
            == Decision::NotAssessed(ws308::DecisionReason::MissingObservation));
    }

    fn witness_missing_scope_unknown() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::StandardIa, object_size_bytes: 3_u64 << 30,
            stored_from_day: Some(10), deleted_at_day: Some(39), lookback_start_day: Some(0),
            dependency_scope_complete: false, delete_observation: DeleteObservation::Observed, protected_or_retained: false };
        assert(classify(CheckId::StandardIaEarlyDelete, evidence)
            == Decision::NotAssessed(ws308::DecisionReason::MissingDependencyScope));
    }

    fn witness_active_counterexample_no_match() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::StandardIa, object_size_bytes: 3_u64 << 30,
            stored_from_day: Some(10), deleted_at_day: Some(39), lookback_start_day: Some(0),
            dependency_scope_complete: true, delete_observation: DeleteObservation::NotObserved, protected_or_retained: false };
        assert(classify(CheckId::StandardIaEarlyDelete, evidence)
            == Decision::NoMatch);
    }

    fn witness_period_outside_lookback_is_unknown() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::StandardIa, object_size_bytes: 3_u64 << 30,
            stored_from_day: Some(10), deleted_at_day: Some(39), lookback_start_day: Some(-400),
            dependency_scope_complete: true, delete_observation: DeleteObservation::Observed, protected_or_retained: false };
        assert(classify(CheckId::StandardIaEarlyDelete, evidence)
            == Decision::NotAssessed(ws308::DecisionReason::OutsideLookback));
    }

    fn witness_mismatched_storage_class_is_no_match() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::OneZoneIa, object_size_bytes: 3_u64 << 30,
            stored_from_day: Some(10), deleted_at_day: Some(39), lookback_start_day: Some(0),
            dependency_scope_complete: true, delete_observation: DeleteObservation::Observed, protected_or_retained: false };
        assert(classify(CheckId::StandardIaEarlyDelete, evidence) == Decision::NoMatch);
    }

    fn witness_lookback_boundary_is_inclusive() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::StandardIa, object_size_bytes: 3_u64 << 30,
            stored_from_day: Some(10), deleted_at_day: Some(39), lookback_start_day: Some(-327),
            dependency_scope_complete: true, delete_observation: DeleteObservation::Observed, protected_or_retained: false };
        assert(classify(CheckId::StandardIaEarlyDelete, evidence)
            == Decision::Eligible(Eligibility { check_id: CheckId::StandardIaEarlyDelete,
                subject: evidence.subject, evidence_reference: evidence.evidence_reference,
                period_day: 39, days_short: 1 }));
    }

    fn main() {}
}
