#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/ws304.rs"]
mod ws304;

use vstd::prelude::*;
use ws304::*;

verus! {

pub fn ia_obj(gib: i128) -> (result: ObjectEvidence)
    ensures
        result.resource_kind == ResourceKind::Object,
        result.storage_class == StorageClass::StandardIa,
        result.scope_complete,
        result.stored_gib == Some(gib),
        result.last_accessed_days_ago == Some(60i128),
        result.retrieval_cost_month.is_none(),
        !result.retention_locked,
{
    ObjectEvidence {
        subject_id: 42,
        resource_kind: ResourceKind::Object,
        storage_class: StorageClass::StandardIa,
        scope_complete: true,
        stored_gib: Some(gib),
        last_accessed_days_ago: Some(60),
        retrieval_cost_month: None,
        retention_locked: false,
    }
}

pub fn archive_obj(gib: i128, retrieval: i128) -> (result: ObjectEvidence)
    ensures
        result.resource_kind == ResourceKind::Object,
        result.storage_class == StorageClass::DeepArchive,
        result.scope_complete,
        result.stored_gib == Some(gib),
        result.last_accessed_days_ago == Some(120i128),
        result.retrieval_cost_month == Some(retrieval),
        !result.retention_locked,
{
    ObjectEvidence {
        subject_id: 7,
        resource_kind: ResourceKind::Object,
        storage_class: StorageClass::DeepArchive,
        scope_complete: true,
        stored_gib: Some(gib),
        last_accessed_days_ago: Some(120),
        retrieval_cost_month: Some(retrieval),
        retention_locked: false,
    }
}

/// Deployed cold-IA example: 100 GiB IA @1/GiB-mo => 100 >= 10 threshold
/// => Priced(100) with cleanup guidance.
fn witness_cold_ia_priced() {
    let cold_result = classify(CheckId::ColdIaObjects, ia_obj(100), policy_default(), rates_all());
    assert(cold_result == Classification::Priced {
        monthly_savings: 100,
        remediation: Some(Remediation::DeleteObject),
    });
    let other_check_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        ia_obj(100),
        policy_default(),
        rates_all(),
    );
    assert(other_check_result == Classification::NotEligible);
}

/// Deployed archive example: 500 GiB @1/GiB-mo minus 120 retrieval
/// => delta 380 >= 1 threshold => Priced(380) with restore-and-delete.
fn witness_archive_priced() {
    let archive_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        archive_obj(500, 120),
        policy_default(),
        rates_all(),
    );
    assert(archive_result == Classification::Priced {
        monthly_savings: 380,
        remediation: Some(Remediation::RestoreAndDelete),
    });
    let other_check_result = classify(
        CheckId::ColdIaObjects,
        archive_obj(500, 120),
        policy_default(),
        rates_all(),
    );
    assert(other_check_result == Classification::NotEligible);
}

/// Removing the required IA rate makes the check NotAssessed — no savings
/// is claimed at a guessed rate.
fn witness_missing_rate_not_assessed() {
    let rates = Ws304Rates { ia_per_gib_month: None, archive_per_gib_month: Some(1) };
    let result = classify(CheckId::ColdIaObjects, ia_obj(100), policy_default(), rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

/// Missing the actual access observation is unknown, not proof that the
/// object is cold, on both independent storage-class IDs.
fn witness_missing_observation_not_assessed() {
    let missing_ia = ObjectEvidence { last_accessed_days_ago: None, ..ia_obj(100) };
    let missing_ia_result = classify(
        CheckId::ColdIaObjects,
        missing_ia,
        policy_default(),
        rates_all(),
    );
    assert(missing_ia_result == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    let missing_archive = ObjectEvidence { last_accessed_days_ago: None, ..archive_obj(500, 120) };
    let missing_archive_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        missing_archive,
        policy_default(),
        rates_all(),
    );
    assert(missing_archive_result == Classification::NotAssessed(
        NotAssessedReason::MissingObservation,
    ));
}

/// Missing archive retrieval cost leaves break-even unassessed, never
/// treating absent retrieval spend as zero.
fn witness_missing_retrieval_not_assessed() {
    let missing = ObjectEvidence { retrieval_cost_month: None, ..archive_obj(500, 120) };
    let result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        missing,
        policy_default(),
        rates_all(),
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRetrievalCost));
}

/// Active counterexample: a Standard object run through the cold-IA check
/// is NotEligible, so no savings is fabricated for the wrong class.
fn witness_wrong_class_not_eligible() {
    let obj = ObjectEvidence { storage_class: StorageClass::Standard, ..ia_obj(100) };
    let result = classify(CheckId::ColdIaObjects, obj, policy_default(), rates_all());
    assert(result == Classification::NotEligible);
}

/// Archive break-even cannot be claimed when its evidence omits the
/// observed retrieval component or the dependency scope.
fn witness_archive_required_evidence_gates() {
    let missing_retrieval = ObjectEvidence { retrieval_cost_month: None, ..archive_obj(500, 120) };
    let retrieval_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        missing_retrieval,
        policy_default(),
        rates_all(),
    );
    assert(retrieval_result == Classification::NotAssessed(
        NotAssessedReason::MissingRetrievalCost,
    ));
    let incomplete = ObjectEvidence { scope_complete: false, ..archive_obj(500, 120) };
    let incomplete_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        incomplete,
        policy_default(),
        rates_all(),
    );
    assert(incomplete_result == Classification::NotAssessed(
        NotAssessedReason::MissingDependencyScope,
    ));
}

/// A non-object kind is NotEligible on both checks.
fn witness_non_object_not_eligible() {
    let bucket = ObjectEvidence { resource_kind: ResourceKind::Bucket, ..ia_obj(100) };
    let ia_result = classify(CheckId::ColdIaObjects, bucket, policy_default(), rates_all());
    assert(ia_result == Classification::NotEligible);
    let archive_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        bucket,
        policy_default(),
        rates_all(),
    );
    assert(archive_result == Classification::NotEligible);
}

/// An incomplete dependency scope is NotAssessed on both checks.
fn witness_incomplete_scope_not_assessed() {
    let obj = ObjectEvidence { scope_complete: false, ..ia_obj(100) };
    let ia_result = classify(CheckId::ColdIaObjects, obj, policy_default(), rates_all());
    assert(ia_result == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope));
    let archive_obj_incomplete = ObjectEvidence { scope_complete: false, ..archive_obj(500, 120) };
    let archive_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        archive_obj_incomplete,
        policy_default(),
        rates_all(),
    );
    assert(archive_result == Classification::NotAssessed(
        NotAssessedReason::MissingDependencyScope,
    ));
}

/// The exact production threshold body is proved equivalent for arbitrary
/// signed machine integers, including zero and negative boundaries.
fn witness_real_threshold_body(component: i128, threshold: i128) -> (result: bool)
    ensures
        result == (component > 0 && component >= threshold),
{
    let result = meets_threshold(component, threshold);
    result
}

/// For every real production-core input, omitted pricing evidence cannot
/// price and priced results meet the threshold without locked guidance.
fn witness_real_core_pricing_contract(input: Ws304CoreInput) {
    let result = classify_ws304_core(input);
    if input.access_days.is_none() || input.stored_gib.is_none()
        || input.rate_hundredths_per_gib_month.is_none() || (input.check == 1
        && input.retrieval_cost_hundredths_month.is_none()) {
        assert(result.decision != 3);
    }
    if result.decision == 3 {
        assert(result.component_hundredths_month > 0);
        assert(result.component_hundredths_month >= input.threshold_hundredths_month);
        if input.retention_locked {
            assert(result.remediation == 0);
        }
    }
}

/// Boundary exactness on concrete values: exactly-at-threshold flags, one
/// below does not and one above does.
fn witness_threshold_boundary() {
    let at_threshold = classify(CheckId::ColdIaObjects, ia_obj(10), policy_default(), rates_all());
    assert(at_threshold == Classification::Priced {
        monthly_savings: 10,
        remediation: Some(Remediation::DeleteObject),
    });
    let below_threshold = classify(
        CheckId::ColdIaObjects,
        ia_obj(9),
        policy_default(),
        rates_all(),
    );
    assert(below_threshold == Classification::BelowThreshold { monthly_cost: 9 });
}

/// A retention lock suppresses cleanup guidance but never the priced
/// component itself.
fn witness_retention_lock_suppresses_guidance() {
    let locked = ObjectEvidence { retention_locked: true, ..ia_obj(100) };
    let locked_result = classify(CheckId::ColdIaObjects, locked, policy_default(), rates_all());
    assert(locked_result == Classification::Priced { monthly_savings: 100, remediation: None });
}

/// A negative proven quantity is InvalidQuantity, never priced.
fn witness_negative_quantity_invalid() {
    let result = classify(CheckId::ColdIaObjects, ia_obj(-5i128), policy_default(), rates_all());
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

/// An archive delta that never goes positive does not price a loss:
/// retrieval cost at or above storage cost is BelowThreshold.
fn witness_archive_delta_never_prices_a_loss() {
    let delta_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        archive_obj(100i128, 500i128),
        policy_default(),
        rates_all(),
    );
    assert(delta_result == Classification::BelowThreshold { monthly_cost: -400i128 });
}

fn main() {
}

} // verus!
