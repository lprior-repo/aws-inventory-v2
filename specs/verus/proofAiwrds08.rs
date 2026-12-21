#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wrds08.rs"]
mod wrds08;
use vstd::prelude::*;
use wrds08::{
    Classification, CloneMarker, CloneMarkerSource, DbState, DependencyScope, ExpiryEvidence,
    ExpirySource, ObservationInterval, RdsEvidence, ResourceKind,
};

verus! {

pub open spec fn valid_evidence() -> RdsEvidence {
    RdsEvidence {
        kind: ResourceKind::TemporaryRdsClone,
        resource_digest: Some([7;32]),
        region_digest: Some([8;32]),
        state: Some(DbState::Available),
        clone_marker: Some(
            CloneMarker { source: CloneMarkerSource::TemporaryCloneTag, is_temporary_clone: true },
        ),
        expiry: Some(
            ExpiryEvidence {
                expires_at: 1000,
                observed_at: 1000,
                observed_through: 5_185_000,
                source: ExpirySource::TemporaryCloneExpiresAtTag,
            },
        ),
        observation: Some(
            ObservationInterval { started_at: 1000, ended_at: 5_185_000, complete: true },
        ),
        dependency_scope: Some(
            DependencyScope {
                resource_digest: [7;32],
                scope_digest: [10;32],
                observed_through: 5_185_000,
                complete: true,
                dependent_count: 0,
            },
        ),
        allocated_storage_gib: Some(10),
        storage_type: Some(wrds08::StorageType::Gp3),
        database_engine: Some(wrds08::DatabaseEngine::MySql),
        deployment: Some(wrds08::Deployment::Instance),
        deletion_protection: Some(false),
        retention_until: Some(0),
    }
}

fn accepted_clone_without_price_authority_is_explicitly_unpriced() {
    assert(wrds08::classify(valid_evidence(), None)
        == Classification::NotAssessed(wrds08::NotAssessedReason::MissingPrice));
}

fn missing_storage_contract_facts_are_unknown() {
    assert(wrds08::classify(
        RdsEvidence { storage_type: None, ..valid_evidence() },
        None,
    ) == Classification::NotAssessed(wrds08::NotAssessedReason::MissingStorageType));
    assert(wrds08::classify(
        RdsEvidence { database_engine: None, ..valid_evidence() },
        None,
    ) == Classification::NotAssessed(wrds08::NotAssessedReason::MissingPrice));
    assert(wrds08::classify(
        RdsEvidence { deployment: None, ..valid_evidence() },
        None,
    ) == Classification::NotAssessed(wrds08::NotAssessedReason::MissingPrice));
}

fn missing_scope_after_acceptance_is_unknown_and_unpriced() {
    assert(wrds08::classify(
        RdsEvidence { dependency_scope: None, ..valid_evidence() },
        None,
    ) == Classification::NotAssessed(wrds08::NotAssessedReason::MissingDependencyScope));
}

fn active_counterexample_is_not_eligible() {
    assert(wrds08::classify(
        RdsEvidence {
            expiry: Some(
                ExpiryEvidence {
                    expires_at: 5_185_000,
                    observed_at: 1000,
                    observed_through: 5_185_000,
                    source: ExpirySource::TemporaryCloneExpiresAtTag,
                },
            ),
            ..valid_evidence()
        },
        None,
    ) == Classification::NotEligible);
}

fn production_price_decisions_are_linked_to_verifiable_policy_guards() {
    assert(wrds08::effective_date_not_after_source((2026, 1, 1), (2026, 1, 1)));
    assert(!wrds08::effective_date_not_after_source((2026, 1, 2), (2026, 1, 1)));
    assert(wrds08::effective_interval_covers_observation(None, 100));
    assert(!wrds08::effective_interval_covers_observation(Some(100), 100));
    assert(wrds08::resolved_identity_matches(true, true, true, true, true, true, true));
    assert(!wrds08::resolved_identity_matches(true, true, true, true, true, true, false));
    assert(wrds08::effective_interval_covers_observation(Some(101), 100));
    assert(!wrds08::effective_interval_covers_observation(Some(100), 100));
    assert(wrds08::resolved_identity_matches(true, true, true, true, true, true, true));
    assert(!wrds08::resolved_identity_matches(true, true, true, true, true, true, false));
}

fn price_identity_guards_require_all_dimensions() {
    assert(wrds08::resolved_identity_matches(true, true, true, true, true, true, true));
    assert(!wrds08::resolved_identity_matches(false, true, true, true, true, true, true));
    assert(!wrds08::resolved_identity_matches(true, false, true, true, true, true, true));
    assert(!wrds08::resolved_identity_matches(true, true, false, true, true, true, true));
    assert(!wrds08::resolved_identity_matches(true, true, true, false, true, true, true));
    assert(!wrds08::resolved_identity_matches(true, true, true, true, false, true, true));
    assert(!wrds08::resolved_identity_matches(true, true, true, true, true, false, true));
    assert(!wrds08::resolved_identity_matches(true, true, true, true, true, true, false));
}

fn missing_interval_is_unknown() {
    assert(wrds08::classify(
        RdsEvidence { observation: None, ..valid_evidence() },
        None,
    ) == Classification::NotAssessed(wrds08::NotAssessedReason::MissingObservationInterval));
}

} // verus!
fn main() {}
