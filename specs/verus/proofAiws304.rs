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

/// A cold IA object plus unbound legacy scalar rates stays unpriced.
fn witness_cold_ia_unpriced_without_authoritative_quote() {
    let cold_result = classify(CheckId::ColdIaObjects, ia_obj(100), policy_default(), rates_all());
    assert(cold_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let input = ws304_consumer_core_input(CheckId::ColdIaObjects, ia_obj(100), policy_default());
    let raw_output = classify_ws304_core(input);
    assert(raw_output.decision == 1);
    assert(raw_output.reason == 5);
    assert(ws304_classification_from_core(raw_output) == cold_result);
    let other_check_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        ia_obj(100),
        policy_default(),
        rates_all(),
    );
    assert(other_check_result == Classification::NotEligible);
}

/// Archive retrieval evidence plus an unbound scalar rate remains unpriced.
fn witness_archive_unpriced_without_authoritative_quote() {
    let archive_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        archive_obj(500, 120),
        policy_default(),
        rates_all(),
    );
    let input = ws304_consumer_core_input(
        CheckId::ArchiveRetrievalBreakeven,
        archive_obj(500, 120),
        policy_default(),
    );
    let raw_output = classify_ws304_core(input);
    assert(raw_output.decision == 1);
    assert(raw_output.reason == 5);
    assert(ws304_classification_from_core(raw_output) == archive_result);
    assert(archive_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let other_check_result = classify(
        CheckId::ColdIaObjects,
        archive_obj(500, 120),
        policy_default(),
        rates_all(),
    );
    assert(other_check_result == Classification::NotEligible);
}

/// The production adapter itself is proved to ignore both legacy scalar
/// rates while preserving the check-specific mapping and evidence fields.
fn witness_production_adapter_has_no_authoritative_quote() {
    let ia = ws304_consumer_core_input(CheckId::ColdIaObjects, ia_obj(100), policy_default());
    assert(ia.check == 0);
    assert(ia.threshold_hundredths_month == 10);
    assert(ia.lookback_days == 30);

    let archive = ws304_consumer_core_input(
        CheckId::ArchiveRetrievalBreakeven,
        archive_obj(500, 120),
        policy_default(),
    );
    assert(archive.check == 1);
    assert(archive.threshold_hundredths_month == 1);
    assert(archive.lookback_days == 90);

    let ia_result = ws304_classification_from_core(classify_ws304_core(ia));
    assert(ia_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let archive_result = ws304_classification_from_core(classify_ws304_core(archive));
    assert(archive_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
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

/// The production core never creates threshold or priced outcomes without
/// an authoritative scoped quote, independently of amounts or policy.
fn witness_real_core_never_prices(input: Ws304CoreInput) {
    let result = classify_ws304_core(input);
    assert(result.decision != 2);
    assert(result.decision != 3);
    assert(result.component_hundredths_month == 0);
}

/// The candidate amount and threshold cannot create a claim without a quote.
fn witness_unpriced_across_threshold_inputs() {
    let at_threshold = classify(CheckId::ColdIaObjects, ia_obj(10), policy_default(), rates_all());
    assert(at_threshold == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let above_threshold = classify(
        CheckId::ColdIaObjects,
        ia_obj(100),
        policy_default(),
        rates_all(),
    );
    assert(above_threshold == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let locked = ObjectEvidence { retention_locked: true, ..ia_obj(100) };
    let locked_result = classify(CheckId::ColdIaObjects, locked, policy_default(), rates_all());
    assert(locked_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

/// The policy gates are USD hundredths/month, while the observation gates are
/// days; each check evaluates the exact threshold and adjacent values.
fn witness_policy_thresholds_and_lookbacks() {
    let base = policy_default();
    let ia = ia_obj(100);
    let archive = archive_obj(500, 120);

    let ia_invalid = Ws304Policy { cold_ia_threshold: -1, ..base };
    assert(classify(CheckId::ColdIaObjects, ia, ia_invalid, rates_all())
        == Classification::NotAssessed(NotAssessedReason::InvalidPolicy));
    let ia_zero = Ws304Policy { cold_ia_threshold: 0, ..base };
    assert(classify(CheckId::ColdIaObjects, ia, ia_zero, rates_all())
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let ia_below_boundary = Ws304Policy { cold_ia_threshold: 9, ..base };
    assert(classify(CheckId::ColdIaObjects, ia, ia_below_boundary, rates_all())
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let ia_at_boundary = Ws304Policy { cold_ia_threshold: 10, ..base };
    assert(
        classify(CheckId::ColdIaObjects, ia, ia_at_boundary, rates_all())
            == Classification::NotAssessed(NotAssessedReason::MissingRate),
    );
    let ia_below_boundary = Ws304Policy { cold_ia_threshold: 9, ..base };
    assert(
        classify(CheckId::ColdIaObjects, ia, ia_below_boundary, rates_all())
            == Classification::NotAssessed(NotAssessedReason::MissingRate),
    );
    let ia_at_boundary = Ws304Policy { cold_ia_threshold: 10, ..base };
    assert(
        classify(CheckId::ColdIaObjects, ia, ia_at_boundary, rates_all())
            == Classification::NotAssessed(NotAssessedReason::MissingRate),
    );
    let ia_above_boundary = Ws304Policy { cold_ia_threshold: 11, ..base };
    assert(
        classify(CheckId::ColdIaObjects, ia, ia_above_boundary, rates_all())
            == Classification::NotAssessed(NotAssessedReason::MissingRate),
    );

    let archive_invalid = Ws304Policy { archive_break_even_threshold: -1, ..base };
    assert(classify(CheckId::ArchiveRetrievalBreakeven, archive, archive_invalid, rates_all())
        == Classification::NotAssessed(NotAssessedReason::InvalidPolicy));
    let archive_below_boundary = Ws304Policy { archive_break_even_threshold: 0, ..base };
    assert(classify(
        CheckId::ArchiveRetrievalBreakeven,
        archive,
        archive_below_boundary,
        rates_all(),
    ) == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let archive_at_boundary = Ws304Policy { archive_break_even_threshold: 1, ..base };
    assert(classify(CheckId::ArchiveRetrievalBreakeven, archive, archive_at_boundary, rates_all())
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let archive_above_boundary = Ws304Policy { archive_break_even_threshold: 2, ..base };
    assert(classify(
        CheckId::ArchiveRetrievalBreakeven,
        archive,
        archive_above_boundary,
        rates_all(),
    ) == Classification::NotAssessed(NotAssessedReason::MissingRate));

    let ia_before = ObjectEvidence { last_accessed_days_ago: Some(29), ..ia };
    let ia_at = ObjectEvidence { last_accessed_days_ago: Some(30), ..ia };
    let ia_after = ObjectEvidence { last_accessed_days_ago: Some(31), ..ia };
    assert(classify(CheckId::ColdIaObjects, ia_before, base, rates_all())
        == Classification::NotEligible);
    assert(classify(CheckId::ColdIaObjects, ia_at, base, rates_all())
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(classify(CheckId::ColdIaObjects, ia_after, base, rates_all())
        == Classification::NotAssessed(NotAssessedReason::MissingRate));

    let archive_before = ObjectEvidence { last_accessed_days_ago: Some(89), ..archive };
    let archive_at = ObjectEvidence { last_accessed_days_ago: Some(90), ..archive };
    let archive_after = ObjectEvidence { last_accessed_days_ago: Some(91), ..archive };
    assert(classify(CheckId::ArchiveRetrievalBreakeven, archive_before, base, rates_all())
        == Classification::NotEligible);
    assert(classify(CheckId::ArchiveRetrievalBreakeven, archive_at, base, rates_all())
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(classify(CheckId::ArchiveRetrievalBreakeven, archive_after, base, rates_all())
        == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

/// A negative proven quantity is InvalidQuantity, never priced.
fn witness_negative_quantity_invalid() {
    let result = classify(CheckId::ColdIaObjects, ia_obj(-5i128), policy_default(), rates_all());
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

/// Archive candidates remain unpriced without authoritative quote evidence,
/// independent of the legacy scalar rate inputs.
fn witness_archive_remains_unpriced_without_quote() {
    let delta_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        archive_obj(100i128, 500i128),
        policy_default(),
        rates_all(),
    );
    assert(delta_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

fn main() {
}

} // verus!
