#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wbackup01.rs"]
mod wbackup01;

use vstd::prelude::*;
use wbackup01::*;

verus! {

/// Exact boundary on the shared production decision: age exactly 91 flags
/// waste, age 90 does not.
fn witness_old_manual_exact_threshold_both_sides() {
    assert(classify_old_manual(
        Observed::Known(0),
        Observed::Known(91),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    ) == CoreOutcome::Waste { age_days: 91 });
    assert(classify_old_manual(
        Observed::Known(1),
        Observed::Known(91),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    ) == CoreOutcome::BelowAgeThreshold { observed_age_days: 90 });
    assert(threshold_symbolic_either_side());
}


/// Admission proof over the same pure gate used by the deployed classifier.
/// For the exact public age-91/manual RDS facts, this bridge proves the core
/// permits waste while a non-policy source is rejected before publication.
fn witness_public_classifier_gate_cases() {
    assert(classify_old_manual(
        Observed::Known(19_998),
        Observed::Known(20_089),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    ) == CoreOutcome::Waste { age_days: 91 });
    assert(classification_gate(
        CheckId::OldManualDbSnapshot,
        ResourceKind::RdsDbSnapshot,
        "ec2:DescribeSnapshots"@,
        Observed::Known(20_089),
        1_735_689_600_000,
        30,
    ) == ClassificationGate::EvidenceSourceMismatch);
    assert(classification_gate(
        CheckId::OldManualDbSnapshot,
        ResourceKind::RdsDbSnapshot,
        "rds:DescribeDBSnapshots"@,
        Observed::Known(20_089),
        1_735_689_600_000,
        30,
    ) == ClassificationGate::Publish);
    assert(classification_gate(
        CheckId::UnreferencedEbsSnapshot,
        ResourceKind::EbsSnapshot,
        "ec2:DescribeSnapshots/DescribeVolumes/DescribeImages"@,
        Observed::Known(19_724),
        1_735_689_600_000,
        30,
    ) == ClassificationGate::ObservationIntervalMismatch);
    assert(classification_gate(
        CheckId::OldManualDbSnapshot,
        ResourceKind::EbsSnapshot,
        "rds:DescribeDBSnapshots"@,
        Observed::Known(20_089),
        1_735_689_600_000,
        30,
    ) == ClassificationGate::Publish);
}

/// EBS core: exact threshold both sides and reference exclusion.
fn witness_ebs_exact_threshold_and_references() {
    assert(classify_unreferenced_ebs(
        Observed::Known(0),
        Observed::Known(91),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(false),
    ) == CoreOutcome::Waste { age_days: 91 });
    assert(classify_unreferenced_ebs(
        Observed::Known(1),
        Observed::Known(91),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(false),
    ) == CoreOutcome::BelowAgeThreshold { observed_age_days: 90 });
    assert(classify_unreferenced_ebs(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(true),
        Observed::Known(false),
    ) == CoreOutcome::AmIReferenced);
    assert(classify_unreferenced_ebs(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(true),
    ) == CoreOutcome::VolumeReferenced);
    assert(threshold_symbolic_either_side());
}

/// Out-of-range ages (created after window end) are invalid observations,
/// never waste and never a zero-cost claim.
fn witness_invalid_age_is_invalid_observation() {
    assert(classify_old_manual(
        Observed::Known(100),
        Observed::Known(90),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    ) == CoreOutcome::InvalidObservation { created_at_epoch_day: 100, window_end_epoch_day: 90 });
    assert(threshold_exact_created(100, 90));
    assert(threshold_exact_ebs(100, 90));
}

/// Protection produces an exclusion, never cleanup guidance.
fn witness_protection_is_exclusion() {
    assert(classify_old_manual(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(ProtectionState::LegalHold),
    ) == CoreOutcome::ExclusionProtected { state: ProtectionState::LegalHold });
    assert(classify_old_manual(
        Observed::Known(0),
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(ProtectionState::VaultLock),
    ) == CoreOutcome::ExclusionProtected { state: ProtectionState::VaultLock });
}

fn duplicate_facts(created: Observed<i64>, size: Observed<i128>) -> EvidenceFacts {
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

/// Exact duplicates are idempotent; conflicting facts mark the existing
/// result in either order and a later duplicate cannot clear that conflict.
fn witness_conflicting_duplicates_are_order_independent() {
    let first = duplicate_facts(Observed::Known(0), Observed::Known(1024));
    let missing_created = duplicate_facts(Observed::Missing, Observed::Known(1024));
    let missing_size = duplicate_facts(Observed::Known(0), Observed::Missing);
    assert(decide_duplicate(first, first, false) == DuplicateDecision::KeepExisting);
    assert(decide_duplicate(first, missing_created, false) == DuplicateDecision::MarkConflicting);
    assert(decide_duplicate(missing_created, first, false) == DuplicateDecision::MarkConflicting);
    assert(decide_duplicate(first, missing_size, false) == DuplicateDecision::MarkConflicting);
    assert(decide_duplicate(missing_size, first, false) == DuplicateDecision::MarkConflicting);
    assert(decide_duplicate(first, missing_created, true) == DuplicateDecision::KeepExisting);
}

/// Missing creation time is a distinct not-assessed outcome, never waste.
fn witness_missing_creation_time_is_not_waste() {
    assert(classify_old_manual(
        Observed::Missing,
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    ) == CoreOutcome::MissingCreationTime);
    assert(classify_unreferenced_ebs(
        Observed::Missing,
        Observed::Known(120),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(false),
    ) == CoreOutcome::MissingCreationTime);
    assert(classify_old_manual(
        Observed::Known(0),
        Observed::Missing,
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    ) == CoreOutcome::MissingWindowEnd);
}

/// Stable ID strings remain unique in the proof-side enum; the public
/// Cargo dispatch and literal registrations are checked at its boundary.
fn witness_registered_check_ids_are_distinct() {
    assert(check_id_literal_spec(CheckId::OldManualDbSnapshot) == "backup.old_manual_db_snapshot"@);
    assert(check_id_literal_spec(CheckId::UnreferencedEbsSnapshot)
        == "backup.unreferenced_ebs_snapshot"@);
    assert(check_id_literal_spec(CheckId::OldManualDbSnapshot) != check_id_literal_spec(
        CheckId::UnreferencedEbsSnapshot,
    ));
}

/// The shipped publication function, not a parallel model, fixes all
/// fields consumed by classify/evaluate_pack for arbitrary inputs.
fn witness_publication_decision_matches_spec_symbolically(
    check: CheckId,
    kind: ResourceKind,
    facts: EvidenceFacts,
) {
    let result = publication_for(check, kind, facts);
    let eligible = eligibility_spec(check, kind);
    assert(result.id == check);
    assert(result.evidence == publication_evidence_spec(facts));
    assert(publication_disposition_matches_spec(check, eligible, facts, result.disposition));
    assert(publication_effect_matches_spec(check, eligible, facts, result.economic_effect));
    assert(result.remediation == publication_remediation_spec(check, eligible, facts));
}

/// Concrete identity, evidence, effect and pack admission witnesses bind
/// the pure decision to the consuming boundary's observable contract.
fn witness_publication_identity_evidence_effect_and_pack_admission() {
    let facts = duplicate_facts(Observed::Known(0), Observed::Known(1024));
    let result = publication_for(CheckId::OldManualDbSnapshot, ResourceKind::RdsDbSnapshot, facts);
    assert(result.id == CheckId::OldManualDbSnapshot);
    assert(check_for_kind(ResourceKind::RdsDbSnapshot) == CheckId::OldManualDbSnapshot);
    assert(check_for_kind(ResourceKind::EbsSnapshot) == CheckId::UnreferencedEbsSnapshot);
    assert(result.evidence.age_days == Some(120));
    assert(result.evidence.size_bytes == Some(1024));
    assert(match result.economic_effect {
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly) => true,
        _ => false,
    });
    assert(decide_pack_admission(None, facts) == PackAdmission::Admit);

    let previous = PreviousPublication { index: 7, facts, already_conflicting: false };
    assert(decide_pack_admission(Some(previous), facts) == PackAdmission::KeepExisting);
    let changed = duplicate_facts(Observed::Known(0), Observed::Missing);
    assert(decide_pack_admission(Some(previous), changed) == PackAdmission::MarkConflicting(7));
    let conflict = conflicting_publication(CheckId::OldManualDbSnapshot);
    assert(conflict_publication_matches_spec(CheckId::OldManualDbSnapshot, conflict));
}

} // verus!
