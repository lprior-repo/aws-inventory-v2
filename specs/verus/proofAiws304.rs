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

fn witness_cold_ia_unpriced_without_authoritative_quote() {
    let evidence = ia_obj(100);
    let policy = policy_default();
    let result = classify(CheckId::ColdIaObjects, evidence, policy, rates_all());
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let other_check_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        ia_obj(100),
        policy_default(),
        rates_all(),
    );
    assert(other_check_result == Classification::NotEligible);
}

fn witness_archive_unpriced_without_authoritative_quote() {
    let evidence = archive_obj(500, 120);
    let policy = policy_default();
    let result = classify(CheckId::ArchiveRetrievalBreakeven, evidence, policy, rates_all());
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let other_check_result = classify(
        CheckId::ColdIaObjects,
        archive_obj(500, 120),
        policy_default(),
        rates_all(),
    );
    assert(other_check_result == Classification::NotEligible);
}

fn witness_production_adapter_has_no_authoritative_quote() {
    let ia_evidence = ia_obj(100);
    let ia_policy = policy_default();
    let ia = ws304_consumer_core_input(CheckId::ColdIaObjects, ia_evidence, ia_policy);
    assert(ia.check == 0);
    assert(ia.threshold_hundredths_month == 10);
    assert(ia.lookback_days == 30);

    let archive_evidence = archive_obj(500, 120);
    let archive_policy = policy_default();
    let archive = ws304_consumer_core_input(
        CheckId::ArchiveRetrievalBreakeven,
        archive_evidence,
        archive_policy,
    );
    assert(archive.check == 1);
    assert(archive.threshold_hundredths_month == 1);
    assert(archive.lookback_days == 90);

    let ia_result = classify(CheckId::ColdIaObjects, ia_evidence, ia_policy, rates_all());
    assert(ia_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let archive_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        archive_evidence,
        archive_policy,
        rates_all(),
    );
    assert(archive_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

fn witness_missing_rate_not_assessed() {
    let rates = Ws304Rates { ia_per_gib_month: None, archive_per_gib_month: Some(1) };
    let result = classify(CheckId::ColdIaObjects, ia_obj(100), policy_default(), rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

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

fn witness_wrong_class_not_eligible() {
    let obj = ObjectEvidence { storage_class: StorageClass::Standard, ..ia_obj(100) };
    let result = classify(CheckId::ColdIaObjects, obj, policy_default(), rates_all());
    assert(result == Classification::NotEligible);
}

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

fn witness_real_core_never_prices(input: Ws304CoreInput) {
    let result = classify_ws304_core(input);
    assert(result.decision == 0 || result.decision == 1);
    assert(result.decision != 2);
    assert(result.decision != 3);
    assert(result.component_hundredths_month == 0);
}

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

fn witness_policy_thresholds_and_lookbacks() {
    let base = policy_default();
    let ia = ia_obj(100);
    let archive = archive_obj(500, 120);

    let ia_invalid = Ws304Policy { cold_ia_threshold: -1, ..base };
    let ia_invalid_result = classify(CheckId::ColdIaObjects, ia, ia_invalid, rates_all());
    assert(ia_invalid_result == Classification::NotAssessed(NotAssessedReason::InvalidPolicy));
    let ia_zero = Ws304Policy { cold_ia_threshold: 0, ..base };
    let ia_zero_result = classify(CheckId::ColdIaObjects, ia, ia_zero, rates_all());
    assert(ia_zero_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let ia_below_boundary = Ws304Policy { cold_ia_threshold: 9, ..base };
    let ia_below_result = classify(CheckId::ColdIaObjects, ia, ia_below_boundary, rates_all());
    assert(ia_below_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let ia_at_boundary = Ws304Policy { cold_ia_threshold: 10, ..base };
    let ia_at_result = classify(CheckId::ColdIaObjects, ia, ia_at_boundary, rates_all());
    assert(ia_at_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let ia_above_boundary = Ws304Policy { cold_ia_threshold: 11, ..base };
    let ia_above_result = classify(CheckId::ColdIaObjects, ia, ia_above_boundary, rates_all());
    assert(ia_above_result == Classification::NotAssessed(NotAssessedReason::MissingRate));

    let archive_invalid = Ws304Policy { archive_break_even_threshold: -1, ..base };
    let archive_invalid_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        archive,
        archive_invalid,
        rates_all(),
    );
    assert(archive_invalid_result == Classification::NotAssessed(NotAssessedReason::InvalidPolicy));
    let archive_below_boundary = Ws304Policy { archive_break_even_threshold: 0, ..base };
    let archive_below_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        archive,
        archive_below_boundary,
        rates_all(),
    );
    assert(archive_below_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let archive_at_boundary = Ws304Policy { archive_break_even_threshold: 1, ..base };
    let archive_at_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        archive,
        archive_at_boundary,
        rates_all(),
    );
    assert(archive_at_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let archive_above_boundary = Ws304Policy { archive_break_even_threshold: 2, ..base };
    let archive_above_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        archive,
        archive_above_boundary,
        rates_all(),
    );
    assert(archive_above_result == Classification::NotAssessed(NotAssessedReason::MissingRate));

    let ia_before = ObjectEvidence { last_accessed_days_ago: Some(29), ..ia };
    let ia_at = ObjectEvidence { last_accessed_days_ago: Some(30), ..ia };
    let ia_after = ObjectEvidence { last_accessed_days_ago: Some(31), ..ia };
    let ia_before_result = classify(CheckId::ColdIaObjects, ia_before, base, rates_all());
    let ia_at_result = classify(CheckId::ColdIaObjects, ia_at, base, rates_all());
    let ia_after_result = classify(CheckId::ColdIaObjects, ia_after, base, rates_all());
    assert(ia_before_result == Classification::NotEligible);
    assert(ia_at_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(ia_after_result == Classification::NotAssessed(NotAssessedReason::MissingRate));

    let archive_before = ObjectEvidence { last_accessed_days_ago: Some(89), ..archive };
    let archive_at = ObjectEvidence { last_accessed_days_ago: Some(90), ..archive };
    let archive_after = ObjectEvidence { last_accessed_days_ago: Some(91), ..archive };
    let archive_before_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        archive_before,
        base,
        rates_all(),
    );
    let archive_at_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        archive_at,
        base,
        rates_all(),
    );
    let archive_after_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        archive_after,
        base,
        rates_all(),
    );
    assert(archive_before_result == Classification::NotEligible);
    assert(archive_at_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    assert(archive_after_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

fn witness_negative_observations_invalid() {
    let ia_evidence = ObjectEvidence { last_accessed_days_ago: Some(-1), ..ia_obj(100) };
    let ia_result = classify(CheckId::ColdIaObjects, ia_evidence, policy_default(), rates_all());
    assert(ia_result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    let ia_core_input = ws304_consumer_core_input(
        CheckId::ColdIaObjects,
        ia_evidence,
        policy_default(),
    );
    let ia_core_result = classify_ws304_core(ia_core_input);
    assert(ia_core_result.decision == 1 && ia_core_result.reason == 1);

    let archive_evidence = ObjectEvidence {
        last_accessed_days_ago: Some(-1),
        ..archive_obj(500, 120)
    };
    let archive_result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        archive_evidence,
        policy_default(),
        rates_all(),
    );
    assert(archive_result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    let archive_core_input = ws304_consumer_core_input(
        CheckId::ArchiveRetrievalBreakeven,
        archive_evidence,
        policy_default(),
    );
    let archive_core_result = classify_ws304_core(archive_core_input);
    assert(archive_core_result.decision == 1 && archive_core_result.reason == 1);
}

fn witness_negative_retrieval_invalid() {
    let evidence = archive_obj(500, -1);
    let result = classify(
        CheckId::ArchiveRetrievalBreakeven,
        evidence,
        policy_default(),
        rates_all(),
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

fn witness_negative_quantity_invalid() {
    let result = classify(CheckId::ColdIaObjects, ia_obj(-5i128), policy_default(), rates_all());
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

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

}
