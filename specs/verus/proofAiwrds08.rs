#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wrds08.rs"]
mod wrds08;
use vstd::prelude::*;
use wrds08::{
    Classification, CloneMarker, CloneMarkerSource, DbState, DependencyScope, ExpiryEvidence,
    ExpirySource, Guidance, ObservationInterval, PriceEvidence, PriceUnit, RdsEvidence,
    ResourceKind,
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

pub open spec fn trusted_price_witness() -> PriceEvidence {
    PriceEvidence::trusted_quote_witness()
}

fn accepted_clone_has_only_its_evidenced_priced_component() {
    let price = trusted_price_witness();
    assert(price.resource_bound_to(valid_evidence()));
    assert(price.exact_scope_bound_to(valid_evidence()));
    assert(price.quote_metadata_valid());
    assert(wrds08::classify(valid_evidence(), Some(trusted_price_witness()))
        == Classification::Priced {
        monthly_savings_micros: 10_000_000,
        guidance: Guidance::ReviewAndCleanupEligible,
    });
}

fn missing_storage_contract_facts_are_unknown() {
    assert(wrds08::classify(
        RdsEvidence { storage_type: None, ..valid_evidence() },
        Some(trusted_price_witness()),
    ) == Classification::NotAssessed(wrds08::NotAssessedReason::MissingStorageType));
    assert(wrds08::classify(
        RdsEvidence { database_engine: None, ..valid_evidence() },
        Some(trusted_price_witness()),
    ) == Classification::NotAssessed(wrds08::NotAssessedReason::PriceBindingMismatch));
    assert(wrds08::classify(
        RdsEvidence { deployment: None, ..valid_evidence() },
        Some(trusted_price_witness()),
    ) == Classification::NotAssessed(wrds08::NotAssessedReason::PriceBindingMismatch));
}

fn missing_scope_after_acceptance_is_unknown_and_unpriced() {
    assert(wrds08::classify(
        RdsEvidence { dependency_scope: None, ..valid_evidence() },
        Some(trusted_price_witness()),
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
        Some(trusted_price_witness()),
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

fn quote_currency_date_unit_and_dimensions_match_authenticated_index_contract() {
    let price = trusted_price_witness();
    assert(price.quote_metadata_valid());
    assert(price.resource_bound_to(valid_evidence()));
    assert(price.region_bound_to(valid_evidence()));
    assert(price.exact_scope_bound_to(valid_evidence()));
    assert(price.currency == *b"USD");
    assert(price.unit == PriceUnit::GbMonth);
    assert(price.source_digest != [0;32]);
    assert(price.source_date == (2026, 1, 1));
    assert(price.effective_date == (2026, 1, 1));
    assert(price.resource_digest == [7;32]);
    assert(price.region_digest == [8;32]);
    assert(price.scope_digest == [10;32]);
}

fn missing_interval_is_unknown() {
    assert(wrds08::classify(
        RdsEvidence { observation: None, ..valid_evidence() },
        Some(trusted_price_witness()),
    ) == Classification::NotAssessed(wrds08::NotAssessedReason::MissingObservationInterval));
}

} // verus!
fn main() {}
