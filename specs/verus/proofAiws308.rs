#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/ws308/core.rs"]
mod ws308;

use vstd::prelude::*;
use ws308::{
    classify, CheckId, Decision, DeleteEvidence, DeleteObservation, Eligibility, StorageKind,
};

verus! {

exec fn witness_standard_ia_cost() {
    let evidence = DeleteEvidence {
        subject: "bucket/key/v1",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::StandardIa,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(39),
        lookback_start_day: Some(0),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: false,
    };
    let result = classify(CheckId::StandardIaEarlyDelete, evidence);
    reveal(ws308::classify_spec);
    assert(result == ws308::classify_spec(CheckId::StandardIaEarlyDelete, evidence));
    reveal(ws308::storage_check_id_spec);
    reveal(ws308::storage_matches_spec);
    reveal(ws308::observation_present_spec);
    reveal(ws308::minimum_days_spec);
    reveal(ws308::before_minimum_spec);
    reveal(ws308::shortfall_days_spec);
    let storage_match = evidence.storage_kind.matches_check(CheckId::StandardIaEarlyDelete);
    assert(storage_match);
    let observation = evidence.delete_observation.is_observed();
    assert(observation);
    let minimum = CheckId::StandardIaEarlyDelete.minimum_days();
    assert(minimum == 30);
    let shortfall = ws308::shortfall_days(minimum, 29);
    assert(shortfall == 1);
    assert(ws308::storage_matches_spec(evidence.storage_kind, CheckId::StandardIaEarlyDelete));
    assert(evidence.dependency_scope_complete);
    assert(ws308::observation_present_spec(evidence.delete_observation));
    assert(evidence.stored_from_day == Some(10));
    assert(evidence.deleted_at_day == Some(39));
    assert(evidence.lookback_start_day == Some(0));
    assert(!evidence.protected_or_retained);
    assert(result == Decision::Eligible(
        Eligibility {
            check_id: CheckId::StandardIaEarlyDelete,
            subject: evidence.subject,
            evidence_reference: evidence.evidence_reference,
            period_day: 39,
            days_short: shortfall,
        },
    ));
}

exec fn witness_one_zone_cost() {
    let evidence = DeleteEvidence {
        subject: "bucket/key/v1",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::OneZoneIa,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(39),
        lookback_start_day: Some(0),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: false,
    };
    let result = classify(CheckId::OneZoneIaEarlyDelete, evidence);
    reveal(ws308::classify_spec);
    assert(result == ws308::classify_spec(CheckId::OneZoneIaEarlyDelete, evidence));
    reveal(ws308::storage_check_id_spec);
    reveal(ws308::storage_matches_spec);
    reveal(ws308::observation_present_spec);
    reveal(ws308::minimum_days_spec);
    reveal(ws308::shortfall_days_spec);
    assert(result == ws308::classify_spec(CheckId::OneZoneIaEarlyDelete, evidence));
    assert(result == Decision::Eligible(
        Eligibility {
            check_id: CheckId::OneZoneIaEarlyDelete,
            subject: evidence.subject,
            evidence_reference: evidence.evidence_reference,
            period_day: 39,
            days_short: 1,
        },
    ));
}

exec fn witness_glacier_instant_cost() {
    let evidence = DeleteEvidence {
        subject: "bucket/key/v1",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::GlacierInstantRetrieval,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(99),
        lookback_start_day: Some(0),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: false,
    };
    let result = classify(CheckId::GlacierInstantRetrievalEarlyDelete, evidence);
    reveal(ws308::classify_spec);
    assert(result == ws308::classify_spec(CheckId::GlacierInstantRetrievalEarlyDelete, evidence));
    reveal(ws308::storage_check_id_spec);
    reveal(ws308::storage_matches_spec);
    reveal(ws308::observation_present_spec);
    reveal(ws308::minimum_days_spec);
    reveal(ws308::shortfall_days_spec);
    assert(result == ws308::classify_spec(CheckId::GlacierInstantRetrievalEarlyDelete, evidence));
    assert(result == Decision::Eligible(
        Eligibility {
            check_id: CheckId::GlacierInstantRetrievalEarlyDelete,
            subject: evidence.subject,
            evidence_reference: evidence.evidence_reference,
            period_day: 99,
            days_short: 1,
        },
    ));
}

exec fn witness_glacier_flexible_cost() {
    let evidence = DeleteEvidence {
        subject: "bucket/key/v1",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::GlacierFlexibleRetrieval,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(99),
        lookback_start_day: Some(0),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: false,
    };
    let result = classify(CheckId::GlacierFlexibleRetrievalEarlyDelete, evidence);
    reveal(ws308::classify_spec);
    assert(result == ws308::classify_spec(CheckId::GlacierFlexibleRetrievalEarlyDelete, evidence));
    reveal(ws308::storage_check_id_spec);
    reveal(ws308::storage_matches_spec);
    reveal(ws308::observation_present_spec);
    reveal(ws308::minimum_days_spec);
    reveal(ws308::shortfall_days_spec);
    assert(result == ws308::classify_spec(CheckId::GlacierFlexibleRetrievalEarlyDelete, evidence));
    assert(result == Decision::Eligible(
        Eligibility {
            check_id: CheckId::GlacierFlexibleRetrievalEarlyDelete,
            subject: evidence.subject,
            evidence_reference: evidence.evidence_reference,
            period_day: 99,
            days_short: 1,
        },
    ));
}

exec fn witness_glacier_deep_cost() {
    let evidence = DeleteEvidence {
        subject: "bucket/key/v1",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::GlacierDeepArchive,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(189),
        lookback_start_day: Some(0),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: false,
    };
    let result = classify(CheckId::GlacierDeepArchiveEarlyDelete, evidence);
    reveal(ws308::classify_spec);
    assert(result == ws308::classify_spec(CheckId::GlacierDeepArchiveEarlyDelete, evidence));
    reveal(ws308::storage_check_id_spec);
    reveal(ws308::storage_matches_spec);
    reveal(ws308::observation_present_spec);
    reveal(ws308::minimum_days_spec);
    reveal(ws308::shortfall_days_spec);
    assert(result == ws308::classify_spec(CheckId::GlacierDeepArchiveEarlyDelete, evidence));
    assert(result == Decision::Eligible(
        Eligibility {
            check_id: CheckId::GlacierDeepArchiveEarlyDelete,
            subject: evidence.subject,
            evidence_reference: evidence.evidence_reference,
            period_day: 189,
            days_short: 1,
        },
    ));
}

exec fn witness_missing_deletion_date_unknown() {
    let evidence = DeleteEvidence {
        subject: "bucket/key/v1",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::StandardIa,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: None,
        lookback_start_day: Some(0),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: false,
    };
    let result = classify(CheckId::StandardIaEarlyDelete, evidence);
    reveal(ws308::classify_spec);
    reveal(ws308::storage_check_id_spec);
    reveal(ws308::storage_matches_spec);
    reveal(ws308::observation_present_spec);
    reveal(ws308::minimum_days_spec);
    assert(result == ws308::classify_spec(CheckId::StandardIaEarlyDelete, evidence));
    let observed = evidence.delete_observation.is_observed();
    assert(observed);
    assert(evidence.deleted_at_day.is_none());
    let expected = Decision::NotAssessed(ws308::DecisionReason::MissingObservation);
    assert(result == expected);
    assert(result == Decision::NotAssessed(ws308::DecisionReason::MissingObservation));
}

exec fn witness_missing_scope_unknown() {
    let evidence = DeleteEvidence {
        subject: "bucket/key/v1",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::StandardIa,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(39),
        lookback_start_day: Some(0),
        dependency_scope_complete: false,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: false,
    };
    let result = classify(CheckId::StandardIaEarlyDelete, evidence);
    assert(result == ws308::classify_spec(CheckId::StandardIaEarlyDelete, evidence));
    reveal(ws308::classify_spec);
    reveal(ws308::storage_check_id_spec);
    reveal(ws308::storage_matches_spec);
    reveal(ws308::observation_present_spec);
    reveal(ws308::minimum_days_spec);
    reveal(ws308::before_minimum_spec);
    assert(result == Decision::NotAssessed(ws308::DecisionReason::MissingDependencyScope));
}

exec fn witness_active_counterexample_no_match() {
    let evidence = DeleteEvidence {
        subject: "bucket/key/v1",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::StandardIa,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(39),
        lookback_start_day: Some(0),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::NotObserved,
        protected_or_retained: false,
    };
    let result = classify(CheckId::StandardIaEarlyDelete, evidence);
    assert(result == ws308::classify_spec(CheckId::StandardIaEarlyDelete, evidence));
    reveal(ws308::classify_spec);
    reveal(ws308::storage_check_id_spec);
    reveal(ws308::storage_matches_spec);
    reveal(ws308::observation_present_spec);
    reveal(ws308::minimum_days_spec);
    reveal(ws308::before_minimum_spec);
    assert(result == Decision::NoMatch);
}

exec fn witness_period_outside_lookback_is_unknown() {
    let evidence = DeleteEvidence {
        subject: "bucket/key/v1",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::StandardIa,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(39),
        lookback_start_day: Some(-400),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: false,
    };
    let result = classify(CheckId::StandardIaEarlyDelete, evidence);
    assert(result == ws308::classify_spec(CheckId::StandardIaEarlyDelete, evidence));
    reveal(ws308::classify_spec);
    reveal(ws308::storage_check_id_spec);
    reveal(ws308::storage_matches_spec);
    reveal(ws308::observation_present_spec);
    reveal(ws308::minimum_days_spec);
    assert(result == ws308::classify_spec(CheckId::StandardIaEarlyDelete, evidence));
    assert(result == Decision::NotAssessed(ws308::DecisionReason::OutsideLookback));
}

exec fn witness_mismatched_storage_class_is_no_match() {
    let evidence = DeleteEvidence {
        subject: "bucket/key/v1",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::OneZoneIa,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(39),
        lookback_start_day: Some(0),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: false,
    };
    let result = classify(CheckId::StandardIaEarlyDelete, evidence);
    assert(result == ws308::classify_spec(CheckId::StandardIaEarlyDelete, evidence));
    reveal(ws308::classify_spec);
    reveal(ws308::storage_check_id_spec);
    reveal(ws308::storage_matches_spec);
    assert(result == ws308::classify_spec(CheckId::StandardIaEarlyDelete, evidence));
    assert(result == Decision::NoMatch);
}

exec fn witness_lookback_boundary_is_inclusive() {
    let evidence = DeleteEvidence {
        subject: "bucket/key/v1",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::StandardIa,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(39),
        lookback_start_day: Some(-327),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: false,
    };
    let result = classify(CheckId::StandardIaEarlyDelete, evidence);
    assert(result == ws308::classify_spec(CheckId::StandardIaEarlyDelete, evidence));
    reveal(ws308::classify_spec);
    reveal(ws308::storage_check_id_spec);
    reveal(ws308::storage_matches_spec);
    reveal(ws308::observation_present_spec);
    reveal(ws308::minimum_days_spec);
    reveal(ws308::before_minimum_spec);
    assert(result == ws308::classify_spec(CheckId::StandardIaEarlyDelete, evidence));
    assert(result == Decision::Eligible(
        Eligibility {
            check_id: CheckId::StandardIaEarlyDelete,
            subject: evidence.subject,
            evidence_reference: evidence.evidence_reference,
            period_day: 39,
            days_short: 1,
        },
    ));
}

exec fn witness_exact_minimum_is_not_eligible() {
    let evidence = DeleteEvidence {
        subject: "bucket/key/v1",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::StandardIa,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(40),
        lookback_start_day: Some(0),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: false,
    };
    let result = classify(CheckId::StandardIaEarlyDelete, evidence);
    assert(result == ws308::classify_spec(CheckId::StandardIaEarlyDelete, evidence));
    reveal(ws308::classify_spec);
    reveal(ws308::storage_check_id_spec);
    reveal(ws308::storage_matches_spec);
    reveal(ws308::observation_present_spec);
    reveal(ws308::minimum_days_spec);
    reveal(ws308::before_minimum_spec);
    assert(result == Decision::NoMatch);
}

exec fn witness_missing_delete_observation_is_unknown() {
    let evidence = DeleteEvidence {
        subject: "bucket/key/v1",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::StandardIa,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(39),
        lookback_start_day: Some(0),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::Missing,
        protected_or_retained: false,
    };
    let result = classify(CheckId::StandardIaEarlyDelete, evidence);
    assert(result == ws308::classify_spec(CheckId::StandardIaEarlyDelete, evidence));
    reveal(ws308::classify_spec);
    reveal(ws308::storage_check_id_spec);
    reveal(ws308::storage_matches_spec);
    reveal(ws308::observation_present_spec);
    reveal(ws308::minimum_days_spec);
    reveal(ws308::before_minimum_spec);
    assert(result == Decision::NotAssessed(ws308::DecisionReason::MissingDeleteObservation));
}

exec fn witness_protected_evidence_is_unknown() {
    let evidence = DeleteEvidence {
        subject: "bucket/key/v1",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::StandardIa,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(39),
        lookback_start_day: Some(0),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: true,
    };
    let result = classify(CheckId::StandardIaEarlyDelete, evidence);
    assert(result == ws308::classify_spec(CheckId::StandardIaEarlyDelete, evidence));
    reveal(ws308::classify_spec);
    reveal(ws308::storage_check_id_spec);
    reveal(ws308::storage_matches_spec);
    reveal(ws308::observation_present_spec);
    reveal(ws308::minimum_days_spec);
    assert(result == ws308::classify_spec(CheckId::StandardIaEarlyDelete, evidence));
    assert(result == Decision::NotAssessed(ws308::DecisionReason::ProtectedOrRetained));
}

exec fn witness_empty_subject_is_unknown() {
    let evidence = DeleteEvidence {
        subject: "",
        evidence_reference: "event-17",
        region: "us-east-1",
        storage_kind: StorageKind::StandardIa,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(39),
        lookback_start_day: Some(0),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: false,
    };
    let result = classify(CheckId::StandardIaEarlyDelete, evidence);
    assert(result == ws308::classify_spec(CheckId::StandardIaEarlyDelete, evidence));
    reveal(ws308::classify_spec);
    reveal(ws308::storage_check_id_spec);
    reveal(ws308::storage_matches_spec);
    reveal(ws308::observation_present_spec);
    reveal(ws308::minimum_days_spec);
    reveal(ws308::before_minimum_spec);
    assert(result == Decision::NotAssessed(ws308::DecisionReason::MissingSubject));
}

exec fn witness_missing_evidence_reference_is_unknown() {
    let evidence = DeleteEvidence {
        subject: "bucket/key/v1",
        evidence_reference: "",
        region: "us-east-1",
        storage_kind: StorageKind::StandardIa,
        object_size_bytes: 3_u64 << 30,
        stored_from_day: Some(10),
        deleted_at_day: Some(39),
        lookback_start_day: Some(0),
        dependency_scope_complete: true,
        delete_observation: DeleteObservation::Observed,
        protected_or_retained: false,
    };
    let result = classify(CheckId::StandardIaEarlyDelete, evidence);
    assert(result == ws308::classify_spec(CheckId::StandardIaEarlyDelete, evidence));
    reveal(ws308::classify_spec);
    reveal(ws308::storage_check_id_spec);
    reveal(ws308::storage_matches_spec);
    reveal(ws308::observation_present_spec);
    reveal(ws308::minimum_days_spec);
    reveal(ws308::before_minimum_spec);
    assert(result == Decision::NotAssessed(ws308::DecisionReason::MissingEvidenceReference));
}

fn main() {
}

}
