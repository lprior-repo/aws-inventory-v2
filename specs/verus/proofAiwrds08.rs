#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wrds08.rs"]
mod wrds08;
use vstd::prelude::*;
use wrds08::{
    Classification, CloneMarker, CloneMarkerSource, DbState, DependencyScope, ExpiryEvidence,
    ExpirySource, ObservationInterval, RdsEvidence, ResourceKind,
};

verus! {

fn valid_evidence(
    resource_digest: [u8; 32],
    region_digest: [u8; 32],
    scope_digest: [u8; 32],
) -> (result: RdsEvidence)
    requires
        scope_digest[0] != 0,
    ensures
        result.kind == ResourceKind::TemporaryRdsClone,
        result.resource_digest == Some(resource_digest),
        result.region_digest == Some(region_digest),
        result.state == Some(DbState::Available),
        result.clone_marker == Some(
            CloneMarker { source: CloneMarkerSource::TemporaryCloneTag, is_temporary_clone: true, owner_confirmed_disposable: Some(true) },
        ),
        result.expiry == Some(
            ExpiryEvidence {
                expires_at: 2_505_600,
                observed_at: 0,
                observed_through: 2_592_000,
                source: ExpirySource::TemporaryCloneExpiresAtTag,
            },
        ),
        result.observation == Some(
            ObservationInterval { started_at: 0, ended_at: 2_592_000, complete: true },
        ),
        result.dependency_scope == Some(
            DependencyScope {
                resource_digest,
                scope_digest,
                observed_through: 2_592_000,
                complete: true,
                dependent_count: 0,
            },
        ),
        match result.dependency_scope {
            Some(scope) => scope.complete && scope.resource_digest == resource_digest
                && scope.observed_through >= 2_592_000 && scope.scope_digest[0] != 0
                && scope.dependent_count == 0,
            None => false,
        },
        result.allocated_storage_gib == Some(10i128),
        result.storage_type == Some(wrds08::StorageType::Gp3),
        result.database_engine == Some(wrds08::DatabaseEngine::MySql),
        result.deployment == Some(wrds08::Deployment::Instance),
        result.deletion_protection == Some(false),
        result.retention_until == Some(0i64),
{
    RdsEvidence {
        kind: ResourceKind::TemporaryRdsClone,
        resource_digest: Some(resource_digest),
        region_digest: Some(region_digest),
        state: Some(DbState::Available),
        clone_marker: Some(
            CloneMarker { source: CloneMarkerSource::TemporaryCloneTag, is_temporary_clone: true, owner_confirmed_disposable: Some(true) },
        ),
        expiry: Some(
            ExpiryEvidence {
                expires_at: 2_505_600,
                observed_at: 0,
                observed_through: 2_592_000,
                source: ExpirySource::TemporaryCloneExpiresAtTag,
            },
        ),
        observation: Some(
            ObservationInterval { started_at: 0, ended_at: 2_592_000, complete: true }
        ),
        dependency_scope: Some(
            DependencyScope {
                resource_digest,
                scope_digest,
                observed_through: 2_592_000,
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
    let evidence = valid_evidence([7u8;32], [8u8;32], [10u8;32]);
    let result = wrds08::classify(evidence, None);
    proof! { reveal(wrds08::classify_trusted_price_evidence_spec); }
    assert(result == Classification::NotAssessed(wrds08::NotAssessedReason::MissingPrice));
}

fn dependent_resource_counterexample_is_not_eligible() {
    let base = valid_evidence([7u8;32], [8u8;32], [10u8;32]);
    let resource_digest = base.resource_digest.unwrap();
    let evidence = RdsEvidence {
        dependency_scope: Some(
            DependencyScope {
                resource_digest,
                scope_digest: [10u8;32],
                observed_through: 2_592_000,
                complete: true,
                dependent_count: 1,
            },
        ),
        ..base
    };
    let result = wrds08::classify(evidence, None);
    proof! { reveal(wrds08::classify_trusted_price_evidence_spec); }
    assert(result == Classification::NotEligible);
}

fn missing_storage_contract_facts_are_unknown() {
    let evidence = valid_evidence([7u8;32], [8u8;32], [10u8;32]);
    let result = wrds08::classify(RdsEvidence { storage_type: None, ..evidence }, None);
    proof! { reveal(wrds08::classify_trusted_price_evidence_spec); }
    assert(result == Classification::NotAssessed(wrds08::NotAssessedReason::MissingStorageType));
}

fn missing_scope_after_acceptance_is_unknown_and_unpriced() {
    let evidence = valid_evidence([7u8;32], [8u8;32], [10u8;32]);
    let result = wrds08::classify(RdsEvidence { dependency_scope: None, ..evidence }, None);
    proof! { reveal(wrds08::classify_trusted_price_evidence_spec); }
    assert(result == Classification::NotAssessed(
        wrds08::NotAssessedReason::MissingDependencyScope,
    ));
}

fn active_counterexample_is_not_eligible() {
    let base = valid_evidence([7u8;32], [8u8;32], [10u8;32]);
    let accepted = wrds08::classify(base, None);
    proof! { reveal(wrds08::classify_trusted_price_evidence_spec); }
    assert(accepted == Classification::NotAssessed(wrds08::NotAssessedReason::MissingPrice));
    let evidence = RdsEvidence {
        expiry: Some(
            ExpiryEvidence {
                expires_at: 2_592_001,
                observed_at: 0,
                observed_through: 2_592_000,
                source: ExpirySource::TemporaryCloneExpiresAtTag,
            },
        ),
        ..base
    };
    let result = wrds08::classify(evidence, None);
    proof! { reveal(wrds08::classify_trusted_price_evidence_spec); }
    assert(result == Classification::NotEligible);
}

fn production_price_decisions_are_linked_to_verifiable_policy_guards() {
    let result = wrds08::effective_date_not_after_source((2026, 1, 1), (2026, 1, 1));
    proof! { reveal(wrds08::effective_date_not_after_source_spec); }
    assert(result);
    let result = wrds08::effective_date_not_after_source((2026, 1, 2), (2026, 1, 1));
    proof! { reveal(wrds08::effective_date_not_after_source_spec); }
    assert(!result);
    let result = wrds08::effective_interval_covers_observation(None, 100);
    proof! { reveal(wrds08::effective_interval_covers_observation_spec); }
    assert(result);
    let result = wrds08::effective_interval_covers_observation(Some(100), 100);
    proof! { reveal(wrds08::effective_interval_covers_observation_spec); }
    assert(!result);
    let result = wrds08::effective_interval_covers_observation(Some(101), 100);
    proof! { reveal(wrds08::effective_interval_covers_observation_spec); }
    assert(result);
    let result = wrds08::resolved_identity_matches(true, true, true, true, true, true, true);
    assert(result == wrds08::resolved_identity_matches_spec(
        true,
        true,
        true,
        true,
        true,
        true,
        true,
    ));
    assert(result);
    let result = wrds08::resolved_identity_matches(true, true, true, true, true, true, false);
    assert(result == wrds08::resolved_identity_matches_spec(
        true,
        true,
        true,
        true,
        true,
        true,
        false,
    ));
    assert(!result);
}

fn price_identity_guards_require_all_dimensions() {
    let result = wrds08::resolved_identity_matches(true, true, true, true, true, true, true);
    assert(result == wrds08::resolved_identity_matches_spec(
        true,
        true,
        true,
        true,
        true,
        true,
        true,
    ));
    assert(result);
    let result = wrds08::resolved_identity_matches(false, true, true, true, true, true, true);
    assert(result == wrds08::resolved_identity_matches_spec(
        false,
        true,
        true,
        true,
        true,
        true,
        true,
    ));
    assert(!result);
    let result = wrds08::resolved_identity_matches(true, false, true, true, true, true, true);
    assert(result == wrds08::resolved_identity_matches_spec(
        true,
        false,
        true,
        true,
        true,
        true,
        true,
    ));
    assert(!result);
    let result = wrds08::resolved_identity_matches(true, true, false, true, true, true, true);
    assert(result == wrds08::resolved_identity_matches_spec(
        true,
        true,
        false,
        true,
        true,
        true,
        true,
    ));
    assert(!result);
    let result = wrds08::resolved_identity_matches(true, true, true, false, true, true, true);
    assert(result == wrds08::resolved_identity_matches_spec(
        true,
        true,
        true,
        false,
        true,
        true,
        true,
    ));
    assert(!result);
    let result = wrds08::resolved_identity_matches(true, true, true, true, false, true, true);
    assert(result == wrds08::resolved_identity_matches_spec(
        true,
        true,
        true,
        true,
        false,
        true,
        true,
    ));
    assert(!result);
    let result = wrds08::resolved_identity_matches(true, true, true, true, true, false, true);
    assert(result == wrds08::resolved_identity_matches_spec(
        true,
        true,
        true,
        true,
        true,
        false,
        true,
    ));
    assert(!result);
    let result = wrds08::resolved_identity_matches(true, true, true, true, true, true, false);
    assert(result == wrds08::resolved_identity_matches_spec(
        true,
        true,
        true,
        true,
        true,
        true,
        false,
    ));
    assert(!result);
}

fn missing_interval_is_unknown() {
    let evidence = valid_evidence([7u8;32], [8u8;32], [10u8;32]);
    let result = wrds08::classify(RdsEvidence { observation: None, ..evidence }, None);
    proof! { reveal(wrds08::classify_trusted_price_evidence_spec); }
    assert(result == Classification::NotAssessed(
        wrds08::NotAssessedReason::MissingObservationInterval,
    ));
}

fn admitted_price_constructor_is_linked_to_the_admission_gate() {
    let all_admitted = wrds08::PriceAdmissionFacts {
        resource_present: true,
        region_present: true,
        region_digest_matches: true,
        storage_type_present: true,
        database_engine_present: true,
        deployment_present: true,
        usage_type_present: true,
        scope_present: true,
        interval_present: true,
        interval_valid: true,
        scope_valid: true,
        publication_resolved: true,
        publication_not_after_interval: true,
        rate_resolved: true,
        effective_window_resolved: true,
        effective_window_contains: true,
        identity_matches: true,
        source_date_within_interval: true,
        rate_date_within_interval: true,
        scaled_usd_exact: true,
    };
    let price = wrds08::price_evidence_if_admitted(
        all_admitted,
        [1u8; 32],
        [2u8; 32],
        [3u8; 32],
        (2026, 1, 1),
        (2026, 1, 1),
        100,
        None,
        wrds08::StorageType::Gp3,
        wrds08::DatabaseEngine::MySql,
        wrds08::Deployment::Instance,
        [4u8; 32],
        1_000_000,
    );
    proof! { reveal(wrds08::price_admission_admitted_spec); }
    assert(price.is_some());
    let rejected = wrds08::PriceAdmissionFacts { identity_matches: false, ..all_admitted };
    let no_price = wrds08::price_evidence_if_admitted(
        rejected,
        [1u8; 32],
        [2u8; 32],
        [3u8; 32],
        (2026, 1, 1),
        (2026, 1, 1),
        100,
        None,
        wrds08::StorageType::Gp3,
        wrds08::DatabaseEngine::MySql,
        wrds08::Deployment::Instance,
        [4u8; 32],
        1_000_000,
    );
    assert(no_price.is_none());
}

fn admitted_storage_quote_is_unpriced_without_savings() {
    let evidence = valid_evidence([7u8;32], [8u8;32], [10u8;32]);
    let price = wrds08::construct_admitted_price_evidence(
        [7u8;32],
        [8u8;32],
        [4u8;32],
        (2026, 1, 1),
        (2026, 1, 1),
        100,
        None,
        wrds08::StorageType::Gp3,
        wrds08::DatabaseEngine::MySql,
        wrds08::Deployment::Instance,
        [10u8;32],
        1_000_000,
    );
    let scope = wrds08::DependencyScope {
        resource_digest: [7u8;32],
        scope_digest: [10u8;32],
        observed_through: 2_592_000,
        complete: true,
        dependent_count: 0,
    };
    proof! {
        wrds08::admitted_price_bindings_hold(
            evidence, price, scope,
            wrds08::StorageType::Gp3, wrds08::DatabaseEngine::MySql, wrds08::Deployment::Instance,
        );
    }
    let result = wrds08::classify(evidence, Some(price));
    proof! { reveal(wrds08::classify_trusted_price_evidence_spec); }
    assert(result == Classification::FindingUnpriced {
        guidance: wrds08::Guidance::ReviewAndCleanupEligible,
        reason: wrds08::NoSavingsReason::InstanceQuoteUnavailable,
    });
}

fn protected_storage_quote_is_blocked_without_savings() {
    let evidence = valid_evidence([7u8;32], [8u8;32], [10u8;32]);
    let price = wrds08::construct_admitted_price_evidence(
        [7u8;32],
        [8u8;32],
        [4u8;32],
        (2026, 1, 1),
        (2026, 1, 1),
        100,
        None,
        wrds08::StorageType::Gp3,
        wrds08::DatabaseEngine::MySql,
        wrds08::Deployment::Instance,
        [10u8;32],
        1_000_000,
    );
    let protected = RdsEvidence { deletion_protection: Some(true), ..evidence };
    let scope = wrds08::DependencyScope {
        resource_digest: [7u8;32],
        scope_digest: [10u8;32],
        observed_through: 2_592_000,
        complete: true,
        dependent_count: 0,
    };
    proof! {
        wrds08::admitted_price_bindings_hold(
            protected, price, scope,
            wrds08::StorageType::Gp3, wrds08::DatabaseEngine::MySql, wrds08::Deployment::Instance,
        );
    }
    let result = wrds08::classify(protected, Some(price));
    proof! { reveal(wrds08::classify_trusted_price_evidence_spec); }
    assert(result == Classification::FindingUnpriced {
        guidance: wrds08::Guidance::BlockedByProtection,
        reason: wrds08::NoSavingsReason::InstanceQuoteUnavailable,
    });
}

} // verus!
fn main() {}
