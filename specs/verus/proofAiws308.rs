#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/ws308.rs"]
mod ws308;

use vstd::prelude::*;
use ws308::{verus_assess, CheckId, CoreResult, DeleteEvidence, DeleteObservation, StorageKind};

verus! {
    fn witness_standard_ia_cost() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::StandardIa, object_size_bytes: 3_u64 << 30,
            stored_from_day: Some(10), deleted_at_day: Some(39), lookback_start_day: Some(0),
            dependency_scope_complete: true, delete_observation: DeleteObservation::Observed, protected_or_retained: false };
        assert(verus_assess(CheckId::StandardIaEarlyDelete, evidence, true, true)
            == CoreResult::Cost { id: CheckId::StandardIaEarlyDelete, subject: evidence.subject,
                                  evidence_reference: evidence.evidence_reference, period: 39, days_short: 1 });
    }

    fn witness_one_zone_cost() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::OneZoneIa, object_size_bytes: 3_u64 << 30,
            stored_from_day: Some(10), deleted_at_day: Some(39), lookback_start_day: Some(0),
            dependency_scope_complete: true, delete_observation: DeleteObservation::Observed, protected_or_retained: false };
        assert(verus_assess(CheckId::OneZoneIaEarlyDelete, evidence, true, true)
            == CoreResult::Cost { id: CheckId::OneZoneIaEarlyDelete, subject: evidence.subject,
                                  evidence_reference: evidence.evidence_reference, period: 39, days_short: 1 });
    }

    fn witness_glacier_instant_cost() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::GlacierInstantRetrieval, object_size_bytes: 3_u64 << 30,
            stored_from_day: Some(10), deleted_at_day: Some(99), lookback_start_day: Some(0),
            dependency_scope_complete: true, delete_observation: DeleteObservation::Observed, protected_or_retained: false };
        assert(verus_assess(CheckId::GlacierInstantRetrievalEarlyDelete, evidence, true, true)
            == CoreResult::Cost { id: CheckId::GlacierInstantRetrievalEarlyDelete, subject: evidence.subject,
                                  evidence_reference: evidence.evidence_reference, period: 99, days_short: 1 });
    }

    fn witness_glacier_flexible_cost() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::GlacierFlexibleRetrieval, object_size_bytes: 3_u64 << 30,
            stored_from_day: Some(10), deleted_at_day: Some(99), lookback_start_day: Some(0),
            dependency_scope_complete: true, delete_observation: DeleteObservation::Observed, protected_or_retained: false };
        assert(verus_assess(CheckId::GlacierFlexibleRetrievalEarlyDelete, evidence, true, true)
            == CoreResult::Cost { id: CheckId::GlacierFlexibleRetrievalEarlyDelete, subject: evidence.subject,
                                  evidence_reference: evidence.evidence_reference, period: 99, days_short: 1 });
    }

    fn witness_glacier_deep_cost() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::GlacierDeepArchive, object_size_bytes: 3_u64 << 30,
            stored_from_day: Some(10), deleted_at_day: Some(189), lookback_start_day: Some(0),
            dependency_scope_complete: true, delete_observation: DeleteObservation::Observed, protected_or_retained: false };
        assert(verus_assess(CheckId::GlacierDeepArchiveEarlyDelete, evidence, true, true)
            == CoreResult::Cost { id: CheckId::GlacierDeepArchiveEarlyDelete, subject: evidence.subject,
                                  evidence_reference: evidence.evidence_reference, period: 189, days_short: 1 });
    }

    fn witness_missing_interval_unknown() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::StandardIa, object_size_bytes: 3_u64 << 30,
            stored_from_day: None, deleted_at_day: Some(39), lookback_start_day: Some(0),
            dependency_scope_complete: true, delete_observation: DeleteObservation::Observed, protected_or_retained: false };
        assert(verus_assess(CheckId::StandardIaEarlyDelete, evidence, true, true)
            == CoreResult::NotAssessed);
    }

    fn witness_missing_scope_unknown() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::StandardIa, object_size_bytes: 3_u64 << 30,
            stored_from_day: Some(10), deleted_at_day: Some(39), lookback_start_day: Some(0),
            dependency_scope_complete: false, delete_observation: DeleteObservation::Observed, protected_or_retained: false };
        assert(verus_assess(CheckId::StandardIaEarlyDelete, evidence, true, true)
            == CoreResult::NotAssessed);
    }

    fn witness_active_counterexample_no_match() {
        let evidence = DeleteEvidence { subject: "bucket/key/v1", evidence_reference: "event-17",
            storage_kind: StorageKind::StandardIa, object_size_bytes: 3_u64 << 30,
            stored_from_day: Some(10), deleted_at_day: Some(39), lookback_start_day: Some(0),
            dependency_scope_complete: true, delete_observation: DeleteObservation::NotObserved, protected_or_retained: false };
        assert(verus_assess(CheckId::StandardIaEarlyDelete, evidence, true, true)
            == CoreResult::NoMatch);
    }

    fn main() {}
}
