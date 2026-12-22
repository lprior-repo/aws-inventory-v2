#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wbackup01.rs"]
mod wbackup01;

use vstd::prelude::*;
use wbackup01::*;

verus! {

fn witness_old_manual_exact_threshold_both_sides() {
    let at_threshold = classify_old_manual(
        Observed::Known(0),
        Observed::Known(91),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    assert(at_threshold == CoreOutcome::Waste { age_days: 91 });
    let below_threshold = classify_old_manual(
        Observed::Known(1),
        Observed::Known(91),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    assert(below_threshold == CoreOutcome::BelowAgeThreshold { observed_age_days: 90 });
}

fn witness_shared_decision_matches_spec_symbolically(check: CheckId, facts: EvidenceFacts) {
    let actual = decide(check, facts);
    assert(actual == decide_spec(check, facts));
    assert(check_id_literal_spec(CheckId::OldManualDbSnapshot)
        == b"backup.old_manual_db_snapshot"@);
    assert(check_id_literal_spec(CheckId::UnreferencedEbsSnapshot)
        == b"backup.unreferenced_ebs_snapshot"@);
    assert(check_id_literal_spec(CheckId::OldManualDbSnapshot) != check_id_literal_spec(
        CheckId::UnreferencedEbsSnapshot,
    ));
}

fn witness_ebs_exact_threshold_and_references() {
    let at_threshold = classify_unreferenced_ebs(
        Observed::Known(0),
        Observed::Known(91),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(false),
        Observed::Known(ProtectionState::Unprotected),
    );
    assert(at_threshold == CoreOutcome::Waste { age_days: 91 });
    let below_threshold = classify_unreferenced_ebs(
        Observed::Known(1),
        Observed::Known(91),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(false),
        Observed::Known(ProtectionState::Unprotected),
    );
    assert(below_threshold == CoreOutcome::BelowAgeThreshold { observed_age_days: 90 });
    let ami_referenced = classify_unreferenced_ebs(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(ProtectionState::Unprotected),
    );
    assert(ami_referenced == CoreOutcome::AmIReferenced);
    let volume_referenced = classify_unreferenced_ebs(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    assert(volume_referenced == CoreOutcome::VolumeReferenced);
}

fn witness_invalid_age_is_invalid_observation() {
    let result = classify_old_manual(
        Observed::Known(100),
        Observed::Known(90),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    assert(result == CoreOutcome::InvalidObservation {
        created_at_epoch_day: 100,
        window_end_epoch_day: 90,
    });
    assert(threshold_exact_created(100, 90));
    assert(threshold_exact_ebs(100, 90));
}

fn witness_protection_is_exclusion() {
    let legal_hold = classify_old_manual(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(ProtectionState::LegalHold),
    );
    assert(legal_hold == CoreOutcome::ExclusionProtected { state: ProtectionState::LegalHold });
    let vault_lock = classify_old_manual(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(ProtectionState::VaultLock),
    );
    assert(vault_lock == CoreOutcome::ExclusionProtected { state: ProtectionState::VaultLock });
}

fn witness_ebs_missing_and_protected_never_authorize_cleanup() {
    let missing = classify_unreferenced_ebs(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(false),
        Observed::Missing,
    );
    assert(missing == CoreOutcome::MissingProtectionState);
    let partial = classify_unreferenced_ebs(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(false),
        Observed::Partial,
    );
    assert(partial == CoreOutcome::MissingProtectionState);
    let protected = classify_unreferenced_ebs(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(false),
        Observed::Known(ProtectionState::RetainedPolicy),
    );
    assert(protected == CoreOutcome::ExclusionProtected { state: ProtectionState::RetainedPolicy });
}

fn duplicate_facts(created: Observed<i64>, size: Observed<i128>) -> (result: EvidenceFacts)
    ensures
        result.created_at_epoch_day == created,
        result.size_bytes == size,
        result.window_end_epoch_day == Observed::Known(120),
        result.manual == Observed::Known(true),
        result.protection == Observed::Known(ProtectionState::Unprotected),
        result.scope_complete == Observed::Known(true),
        result.ami_referenced == Observed::Known(false),
        result.volume_referenced == Observed::Known(false),
{
    EvidenceFacts {
        created_at_epoch_day: created,
        window_end_epoch_day: Observed::Known(120),
        manual: Observed::Known(true),
        protection: Observed::Known(ProtectionState::Unprotected),
        size_bytes: size,
        scope_complete: Observed::Known(true),
        ami_referenced: Observed::Known(false),
        volume_referenced: Observed::Known(false),
    }
}

fn witness_conflicting_duplicates_are_order_independent() {
    let first = duplicate_facts(Observed::Known(0), Observed::Known(1024));
    let missing_created = duplicate_facts(Observed::Missing, Observed::Known(1024));
    let missing_size = duplicate_facts(Observed::Known(0), Observed::Missing);
    let exact = decide_duplicate(first, first, false);
    let created_conflict = decide_duplicate(first, missing_created, false);
    let reversed_created_conflict = decide_duplicate(missing_created, first, false);
    let size_conflict = decide_duplicate(first, missing_size, false);
    let reversed_size_conflict = decide_duplicate(missing_size, first, false);
    let retained_conflict = decide_duplicate(first, missing_created, true);
    reveal(duplicate_decision_spec);
    reveal(evidence_facts_equal_spec);
    reveal(observed_i64_equal_spec);
    reveal(observed_i128_equal_spec);
    reveal(observed_bool_equal_spec);
    reveal(observed_protection_equal_spec);
    assert(!evidence_facts_equal_spec(first, missing_created));
    assert(!evidence_facts_equal_spec(first, missing_size));
    assert(exact == DuplicateDecision::KeepExisting);
    assert(match created_conflict {
        DuplicateDecision::MarkConflicting => true,
        DuplicateDecision::KeepExisting => false,
    });
    assert(match reversed_created_conflict {
        DuplicateDecision::MarkConflicting => true,
        DuplicateDecision::KeepExisting => false,
    });
    assert(match size_conflict {
        DuplicateDecision::MarkConflicting => true,
        DuplicateDecision::KeepExisting => false,
    });
    assert(match reversed_size_conflict {
        DuplicateDecision::MarkConflicting => true,
        DuplicateDecision::KeepExisting => false,
    });
    assert(retained_conflict == DuplicateDecision::KeepExisting);
}

fn witness_missing_creation_time_is_not_waste() {
    let missing_creation = classify_old_manual(
        Observed::Missing,
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    assert(missing_creation == CoreOutcome::MissingCreationTime);
    let missing_ebs_creation = classify_unreferenced_ebs(
        Observed::Missing,
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(false),
        Observed::Known(ProtectionState::Unprotected),
    );
    assert(missing_ebs_creation == CoreOutcome::MissingCreationTime);
    let missing_window_end = classify_old_manual(
        Observed::Known(0),
        Observed::Missing,
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    assert(missing_window_end == CoreOutcome::MissingWindowEnd);
}

fn witness_deployed_classification_gate_matches_spec(
    check: CheckId,
    kind: ResourceKind,
    source: &str,
    window_end: Observed<i64>,
    observed_at_ms: u64,
    evidence_period: u64,
) {
    let result = classification_gate(
        check,
        kind,
        source,
        window_end,
        observed_at_ms,
        evidence_period,
    );
    assert(result == classification_gate_spec(
        check,
        kind,
        source@,
        window_end,
        observed_at_ms,
        evidence_period,
    ));
}

fn witness_publication_decision_matches_spec_symbolically(
    check: CheckId,
    kind: ResourceKind,
    facts: EvidenceFacts,
) {
    let result = publication_for(check, kind, facts);
    let eligible = eligibility_for(check, kind);
    assert(result.id == check);
    assert(result.evidence == publication_evidence_spec(facts));
    assert(publication_disposition_matches_spec(check, eligible, facts, result.disposition));
    assert(publication_effect_matches_spec(check, eligible, facts, result.economic_effect));
    assert(result.remediation == publication_remediation_spec(check, eligible, facts));
}

fn witness_publication_identity_evidence_effect_and_pack_admission() {
    let facts = duplicate_facts(Observed::Known(0), Observed::Known(1024));
    reveal(publication_evidence_spec);
    assert(facts.created_at_epoch_day == Observed::Known(0));
    assert(facts.window_end_epoch_day == Observed::Known(120));
    assert(facts.size_bytes == Observed::Known(1024));
    assert(publication_evidence_spec(facts).age_days == Some(120));
    assert(publication_evidence_spec(facts).size_bytes == Some(1024));
    let evidence = publication_evidence_for(facts);
    let result = publication_for(CheckId::OldManualDbSnapshot, ResourceKind::RdsDbSnapshot, facts);
    assert(result.id == CheckId::OldManualDbSnapshot);
    let rds_check = check_for_kind(ResourceKind::RdsDbSnapshot);
    let ebs_check = check_for_kind(ResourceKind::EbsSnapshot);
    assert(rds_check == CheckId::OldManualDbSnapshot);
    assert(ebs_check == CheckId::UnreferencedEbsSnapshot);
    assert(match evidence.age_days {
        Some(age_days) => age_days == 120,
        None => false,
    });
    assert(match evidence.size_bytes {
        Some(size_bytes) => size_bytes == 1024,
        None => false,
    });
    assert(match result.economic_effect {
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly) => true,
        _ => false,
    });
    let admission = decide_pack_admission(None, facts);
    assert(admission == PackAdmission::Admit);

    let duplicate = decide_duplicate(facts, facts, false);
    assert(duplicate == DuplicateDecision::KeepExisting);
    let changed = duplicate_facts(Observed::Known(0), Observed::Missing);
    let conflict_decision = decide_duplicate(facts, changed, false);
    assert(conflict_decision == DuplicateDecision::MarkConflicting);
    let conflict = conflicting_publication(CheckId::OldManualDbSnapshot);
    assert(conflict_publication_matches_spec(CheckId::OldManualDbSnapshot, conflict));
}

}
