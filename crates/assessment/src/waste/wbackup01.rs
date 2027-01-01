#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
use crate::evidence::fact::{AmountBasis, EvidenceReference};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::BillingPeriod;

#[path = "wbackup01/flux_core.rs"]
mod flux_core;

#[cfg(inventory_verus)]
verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    OldManualDbSnapshot,
    UnreferencedEbsSnapshot,
}

pub open spec fn check_id_literal_spec(check: CheckId) -> Seq<u8> {
    match check {
        CheckId::OldManualDbSnapshot => b"backup.old_manual_db_snapshot"@,
        CheckId::UnreferencedEbsSnapshot => b"backup.unreferenced_ebs_snapshot"@,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observed<T> {
    Known(T),
    Missing,
    Partial,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionState {
    Unprotected,
    LegalHold,
    VaultLock,
    RetainedPolicy,
}

pub const OLD_SNAPSHOT_AGE_DAYS: i64 = 91;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreOutcome {
    Waste { age_days: i64 },
    ExclusionProtected { state: ProtectionState },
    BelowAgeThreshold { observed_age_days: i64 },
    NotManual,
    AmIReferenced,
    VolumeReferenced,
    MissingCreationTime,
    MissingWindowEnd,
    MissingManualFlag,
    MissingProtectionState,
    MissingScope,
    PartialScope,
    IncompleteScopeCoverage { window_end_epoch_day: i64 },
    MissingAmIReference,
    MissingVolumeReference,
    InvalidObservation { created_at_epoch_day: i64, window_end_epoch_day: i64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvidenceFacts {
    pub created_at_epoch_day: Observed<i64>,
    pub window_end_epoch_day: Observed<i64>,
    pub manual: Observed<bool>,
    pub protection: Observed<ProtectionState>,
    pub size_bytes: Observed<i128>,
    pub scope_complete: Observed<bool>,
    pub ami_referenced: Observed<bool>,
    pub volume_referenced: Observed<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DuplicateDecision {
    KeepExisting,
    MarkConflicting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    RdsDbSnapshot,
    EbsSnapshot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingClass {
    Waste,
    Exclusion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingReason {
    OldManualDbSnapshot,
    UnreferencedEbsSnapshot,
    ProtectedResource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PredicateObserved {
    AgeDays(i64),
    AgeThresholdDays(i64),
    Manual,
    Automated,
    Unprotected,
    Protected(ProtectionState),
    AmIReferenced,
    VolumeReferenced,
    Unreferenced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    PredicateFalse {
        observed: PredicateObserved,
        threshold_or_counterexample: PredicateObserved,
    },
    NotEligible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissingField {
    SnapshotCreatedAt,
    ObservationWindowEnd,
    ManualFlag,
    ProtectionState,
    DependencyScope,
    AmIReferences,
    VolumeReferences,
}

#[derive(Clone, Copy, Debug)]
pub enum NotAssessedReason {
    MissingEvidence(MissingField),
    ConflictingEvidence,
    IncompleteCoverage {
        source: &'static str,
        window_end_epoch_day: i64,
    },
    InvalidObservation {
        created_at_epoch_day: i64,
        window_end_epoch_day: i64,
    },
}

#[derive(Clone, Copy, Debug)]
pub enum Disposition {
    Finding {
        class: FindingClass,
        reason: FindingReason,
    },
    NoFinding(NoFindingReason),
    NotAssessed(NotAssessedReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuoteSource {
    SyntheticFixture,
    Catalog,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoEconomicClaimReason {
    HygieneOnly,
    NoVerifiedOpportunity,
}

#[derive(Clone, Copy, Debug)]
pub enum EconomicEffect {
    AvoidableSavings {
        key: &'static str,
        quantity: i128,
        unit: &'static str,
        quote_source: QuoteSource,
        baseline: i128,
        alternative: i128,
        delta: i128,
        currency: &'static str,
        period: &'static str,
    },
    IncurredCost {
        key: &'static str,
        quantity: i128,
        unit: &'static str,
        observed_charge: i128,
        currency: &'static str,
        period: &'static str,
    },
    EvidenceOnly {
        key: &'static str,
        primary_id: CheckId,
    },
    NoEconomicClaim(NoEconomicClaimReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    OwnerReviewExpiryAndRetention,
    OwnerReviewReferenceClosure,
}

pub const EBS_SCOPE_SOURCE: &str = "ec2:DescribeSnapshots/DescribeVolumes/DescribeImages";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PublicationEvidence {
    pub age_days: Option<i64>,
    pub size_bytes: Option<i128>,
}

#[derive(Clone, Copy, Debug)]
pub struct PublicationDecision {
    pub id: CheckId,
    pub disposition: Disposition,
    pub evidence: PublicationEvidence,
    pub economic_effect: EconomicEffect,
    pub remediation: Option<Remediation>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackAdmission {
    Admit,
    KeepExisting,
    MarkConflicting(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct PreviousPublication {
    pub index: usize,
    pub facts: EvidenceFacts,
    pub already_conflicting: bool,
}

pub open spec fn classify_old_manual_spec(
    created: Observed<i64>,
    window_end: Observed<i64>,
    manual: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    match (created, window_end) {
        (Observed::Known(c), Observed::Known(w)) => {
            let age = w as int - c as int;
            if age < 0 || age > i64::MAX as int {
                CoreOutcome::InvalidObservation {
                    created_at_epoch_day: c,
                    window_end_epoch_day: w,
                }
            } else {
                match manual {
                    Observed::Missing | Observed::Partial => CoreOutcome::MissingManualFlag,
                    Observed::Known(b) => {
                        if !b {
                            CoreOutcome::NotManual
                        } else if age < OLD_SNAPSHOT_AGE_DAYS as int {
                            CoreOutcome::BelowAgeThreshold { observed_age_days: age as i64 }
                        } else {
                            match protection {
                                Observed::Missing | Observed::Partial => {
                                    CoreOutcome::MissingProtectionState
                                }
                                Observed::Known(ProtectionState::Unprotected) => {
                                    CoreOutcome::Waste { age_days: age as i64 }
                                }
                                Observed::Known(p) => {
                                    CoreOutcome::ExclusionProtected { state: p }
                                }
                            }
                        }
                    }
                }
            }
        }
        (Observed::Missing, _) | (Observed::Partial, _) => CoreOutcome::MissingCreationTime,
        (_, Observed::Missing) => CoreOutcome::MissingWindowEnd,
        (_, Observed::Partial) => CoreOutcome::MissingWindowEnd,
    }
}

pub open spec fn cleanup_authorized_spec(protection: Observed<ProtectionState>) -> bool {
    protection == Observed::Known(ProtectionState::Unprotected)
}

pub open spec fn classify_unreferenced_ebs_spec(
    created: Observed<i64>,
    window_end: Observed<i64>,
    scope_complete: Observed<bool>,
    ami_referenced: Observed<bool>,
    volume_referenced: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    match (created, window_end) {
        (Observed::Known(c), Observed::Known(w)) => {
            let age = w as int - c as int;
            if age < 0 || age > i64::MAX as int {
                CoreOutcome::InvalidObservation {
                    created_at_epoch_day: c,
                    window_end_epoch_day: w,
                }
            } else if age < OLD_SNAPSHOT_AGE_DAYS as int {
                CoreOutcome::BelowAgeThreshold { observed_age_days: age as i64 }
            } else {
                match scope_complete {
                    Observed::Missing => CoreOutcome::MissingScope,
                    Observed::Partial => CoreOutcome::PartialScope,
                    Observed::Known(false) => {
                        CoreOutcome::IncompleteScopeCoverage { window_end_epoch_day: w }
                    }
                    Observed::Known(true) => match ami_referenced {
                        Observed::Missing | Observed::Partial => CoreOutcome::MissingAmIReference,
                        Observed::Known(true) => CoreOutcome::AmIReferenced,
                            Observed::Known(false) => match volume_referenced {
                                Observed::Missing | Observed::Partial => {
                                    CoreOutcome::MissingVolumeReference
                                }
                                Observed::Known(true) => CoreOutcome::VolumeReferenced,
                                Observed::Known(false) => match protection {
                                    Observed::Missing | Observed::Partial => {
                                        CoreOutcome::MissingProtectionState
                                    }
                                    Observed::Known(ProtectionState::Unprotected) => {
                                        CoreOutcome::Waste { age_days: age as i64 }
                                    }
                                    Observed::Known(state) => {
                                        CoreOutcome::ExclusionProtected { state }
                                    }
                                },
                            },
                    },
                }
            }
        }
        (Observed::Missing, _) | (Observed::Partial, _) => CoreOutcome::MissingCreationTime,
        (_, Observed::Missing) => CoreOutcome::MissingWindowEnd,
        (_, Observed::Partial) => CoreOutcome::MissingWindowEnd,
    }
}

pub open spec fn decide_spec(check: CheckId, facts: EvidenceFacts) -> CoreOutcome {
    match check {
        CheckId::OldManualDbSnapshot => classify_old_manual_spec(
            facts.created_at_epoch_day,
            facts.window_end_epoch_day,
            facts.manual,
            facts.protection,
        ),
        CheckId::UnreferencedEbsSnapshot => classify_unreferenced_ebs_spec(
            facts.created_at_epoch_day,
            facts.window_end_epoch_day,
            facts.scope_complete,
            facts.ami_referenced,
            facts.volume_referenced,
            facts.protection,
        ),
    }
}

pub open spec fn eligibility_spec(check: CheckId, kind: ResourceKind) -> bool {
    match (check, kind) {
        (CheckId::OldManualDbSnapshot, ResourceKind::RdsDbSnapshot)
        | (CheckId::UnreferencedEbsSnapshot, ResourceKind::EbsSnapshot) => true,
        _ => false,
    }
}


pub open spec fn check_for_kind_spec(kind: ResourceKind) -> CheckId {
    match kind {
        ResourceKind::RdsDbSnapshot => CheckId::OldManualDbSnapshot,
        ResourceKind::EbsSnapshot => CheckId::UnreferencedEbsSnapshot,
    }
}

pub open spec fn policy_source_spec(check: CheckId) -> Seq<char> {
    match check {
        CheckId::OldManualDbSnapshot => "rds:DescribeDBSnapshots"@,
        CheckId::UnreferencedEbsSnapshot => "ec2:DescribeSnapshots/DescribeVolumes/DescribeImages"@,
    }
}

pub open spec fn policy_source_matches_spec(check: CheckId, source: Seq<char>) -> bool {
    source == policy_source_spec(check)
}

pub open spec fn observation_interval_matches_spec(
    window_end: Observed<i64>,
    observed_at_ms: u64,
    evidence_period: u64,
) -> bool {
    match window_end {
        Observed::Known(end) => {
            let observed_day = observed_at_ms as int / 86400000;
            observed_day >= end as int
                && observed_day - end as int <= evidence_period as int
        },
        Observed::Missing | Observed::Partial => false,
    }
}

pub open spec fn classification_gate_spec(
    check: CheckId,
    kind: ResourceKind,
    source: Seq<char>,
    window_end: Observed<i64>,
    observed_at_ms: u64,
    evidence_period: u64,
) -> flux_core::AdmissionGate {
    if eligibility_spec(check, kind) && !policy_source_matches_spec(check, source) {
        flux_core::AdmissionGate::EvidenceSourceMismatch
    } else if !observation_interval_matches_spec(window_end, observed_at_ms, evidence_period) {
        flux_core::AdmissionGate::ObservationIntervalMismatch
    } else {
        flux_core::AdmissionGate::Publish
    }
}

pub open spec fn finding_reason_spec(check: CheckId) -> FindingReason {
    match check {
        CheckId::OldManualDbSnapshot => FindingReason::OldManualDbSnapshot,
        CheckId::UnreferencedEbsSnapshot => FindingReason::UnreferencedEbsSnapshot,
    }
}

pub open spec fn publication_evidence_spec(facts: EvidenceFacts) -> PublicationEvidence {
    let age_days = match (facts.created_at_epoch_day, facts.window_end_epoch_day) {
        (Observed::Known(created), Observed::Known(window_end)) => {
            let age = window_end as int - created as int;
            if age >= 0 && age <= i64::MAX as int {
                Some(age as i64)
            } else {
                None
            }
        }
        _ => None,
    };
    let size_bytes = match facts.size_bytes {
        Observed::Known(size) => Some(size),
        Observed::Missing | Observed::Partial => None,
    };
    PublicationEvidence { age_days, size_bytes }
}

pub open spec fn effect_reason_for_outcome_spec(outcome: CoreOutcome) -> NoEconomicClaimReason {
    match outcome {
        CoreOutcome::Waste { .. } => NoEconomicClaimReason::HygieneOnly,
        _ => NoEconomicClaimReason::NoVerifiedOpportunity,
    }
}

pub open spec fn effect_matches_outcome_spec(
    outcome: CoreOutcome,
    effect: EconomicEffect,
) -> bool {
    match effect {
        EconomicEffect::NoEconomicClaim(actual) => {
            actual == effect_reason_for_outcome_spec(outcome)
        }
        _ => false,
    }
}

pub open spec fn remediation_for_outcome_spec(
    check: CheckId,
    outcome: CoreOutcome,
) -> Option<Remediation> {
    match outcome {
        CoreOutcome::Waste { .. } => match check {
            CheckId::OldManualDbSnapshot => Some(Remediation::OwnerReviewExpiryAndRetention),
            CheckId::UnreferencedEbsSnapshot => Some(Remediation::OwnerReviewReferenceClosure),
        },
        _ => None,
    }
}

pub open spec fn disposition_matches_outcome_spec(
    check: CheckId,
    outcome: CoreOutcome,
    disposition: Disposition,
) -> bool {
    match outcome {
        CoreOutcome::Waste { .. } => match disposition {
            Disposition::Finding { class: FindingClass::Waste, reason } => {
                reason == finding_reason_spec(check)
            }
            _ => false,
        },
        CoreOutcome::ExclusionProtected { .. } => match disposition {
            Disposition::Finding {
                class: FindingClass::Exclusion,
                reason: FindingReason::ProtectedResource,
            } => true,
            _ => false,
        },
        CoreOutcome::BelowAgeThreshold { observed_age_days } => match disposition {
            Disposition::NoFinding(NoFindingReason::PredicateFalse {
                observed: PredicateObserved::AgeDays(actual_age),
                threshold_or_counterexample: PredicateObserved::AgeThresholdDays(threshold),
            }) => actual_age == observed_age_days && threshold == OLD_SNAPSHOT_AGE_DAYS,
            _ => false,
        },
        CoreOutcome::NotManual => match disposition {
            Disposition::NoFinding(NoFindingReason::PredicateFalse {
                observed: PredicateObserved::Automated,
                threshold_or_counterexample: PredicateObserved::Manual,
            }) => true,
            _ => false,
        },
        CoreOutcome::AmIReferenced => match disposition {
            Disposition::NoFinding(NoFindingReason::PredicateFalse {
                observed: PredicateObserved::AmIReferenced,
                threshold_or_counterexample: PredicateObserved::Unreferenced,
            }) => true,
            _ => false,
        },
        CoreOutcome::VolumeReferenced => match disposition {
            Disposition::NoFinding(NoFindingReason::PredicateFalse {
                observed: PredicateObserved::VolumeReferenced,
                threshold_or_counterexample: PredicateObserved::Unreferenced,
            }) => true,
            _ => false,
        },
        CoreOutcome::MissingCreationTime => match disposition {
            Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
                MissingField::SnapshotCreatedAt,
            )) => true,
            _ => false,
        },
        CoreOutcome::MissingWindowEnd => match disposition {
            Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
                MissingField::ObservationWindowEnd,
            )) => true,
            _ => false,
        },
        CoreOutcome::MissingManualFlag => match disposition {
            Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
                MissingField::ManualFlag,
            )) => true,
            _ => false,
        },
        CoreOutcome::MissingProtectionState => match disposition {
            Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
                MissingField::ProtectionState,
            )) => true,
            _ => false,
        },
        CoreOutcome::MissingScope | CoreOutcome::PartialScope => match disposition {
            Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
                MissingField::DependencyScope,
            )) => true,
            _ => false,
        },
        CoreOutcome::IncompleteScopeCoverage { window_end_epoch_day } => match disposition {
            Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
                source,
                window_end_epoch_day: actual_window_end,
            }) => actual_window_end == window_end_epoch_day && source@ == EBS_SCOPE_SOURCE@,
            _ => false,
        },
        CoreOutcome::MissingAmIReference => match disposition {
            Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
                MissingField::AmIReferences,
            )) => true,
            _ => false,
        },
        CoreOutcome::MissingVolumeReference => match disposition {
            Disposition::NotAssessed(NotAssessedReason::MissingEvidence(
                MissingField::VolumeReferences,
            )) => true,
            _ => false,
        },
        CoreOutcome::InvalidObservation {
            created_at_epoch_day,
            window_end_epoch_day,
        } => match disposition {
            Disposition::NotAssessed(NotAssessedReason::InvalidObservation {
                created_at_epoch_day: actual_created,
                window_end_epoch_day: actual_window_end,
            }) => {
                actual_created == created_at_epoch_day
                    && actual_window_end == window_end_epoch_day
            }
            _ => false,
        },
    }
}

pub open spec fn publication_effect_reason_spec(
    check: CheckId,
    eligible: bool,
    facts: EvidenceFacts,
) -> NoEconomicClaimReason {
    if eligible {
        effect_reason_for_outcome_spec(decide_spec(check, facts))
    } else {
        NoEconomicClaimReason::NoVerifiedOpportunity
    }
}

pub open spec fn publication_effect_matches_spec(
    check: CheckId,
    eligible: bool,
    facts: EvidenceFacts,
    effect: EconomicEffect,
) -> bool {
    match effect {
        EconomicEffect::NoEconomicClaim(actual) => {
            actual == publication_effect_reason_spec(check, eligible, facts)
        }
        _ => false,
    }
}

pub open spec fn publication_remediation_spec(
    check: CheckId,
    eligible: bool,
    facts: EvidenceFacts,
) -> Option<Remediation> {
    if eligible {
        remediation_for_outcome_spec(check, decide_spec(check, facts))
    } else {
        None
    }
}

pub open spec fn publication_disposition_matches_spec(
    check: CheckId,
    eligible: bool,
    facts: EvidenceFacts,
    disposition: Disposition,
) -> bool {
    if eligible {
        disposition_matches_outcome_spec(check, decide_spec(check, facts), disposition)
    } else {
        match disposition {
            Disposition::NoFinding(NoFindingReason::NotEligible) => true,
            _ => false,
        }
    }
}

pub open spec fn conflict_publication_matches_spec(
    id: CheckId,
    result: PublicationDecision,
) -> bool {
    result.id == id
        && match result.disposition {
            Disposition::NotAssessed(NotAssessedReason::ConflictingEvidence) => true,
            _ => false,
        }
        && result.evidence == PublicationEvidence { age_days: None, size_bytes: None }
        && match result.economic_effect {
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity) => true,
            _ => false,
        }
        && result.remediation == None
}

pub open spec fn observed_i64_equal_spec(left: Observed<i64>, right: Observed<i64>) -> bool {
    match (left, right) {
        (Observed::Known(left), Observed::Known(right)) => left == right,
        (Observed::Missing, Observed::Missing) | (Observed::Partial, Observed::Partial) => true,
        (Observed::Known(_), Observed::Missing | Observed::Partial)
        | (Observed::Missing | Observed::Partial, Observed::Known(_))
        | (Observed::Missing, Observed::Partial)
        | (Observed::Partial, Observed::Missing) => false,
    }
}

pub open spec fn observed_bool_equal_spec(left: Observed<bool>, right: Observed<bool>) -> bool {
    match (left, right) {
        (Observed::Known(left), Observed::Known(right)) => left == right,
        (Observed::Missing, Observed::Missing) | (Observed::Partial, Observed::Partial) => true,
        (Observed::Known(_), Observed::Missing | Observed::Partial)
        | (Observed::Missing | Observed::Partial, Observed::Known(_))
        | (Observed::Missing, Observed::Partial)
        | (Observed::Partial, Observed::Missing) => false,
    }
}

pub open spec fn observed_i128_equal_spec(left: Observed<i128>, right: Observed<i128>) -> bool {
    match (left, right) {
        (Observed::Known(left), Observed::Known(right)) => left == right,
        (Observed::Missing, Observed::Missing) | (Observed::Partial, Observed::Partial) => true,
        (Observed::Known(_), Observed::Missing | Observed::Partial)
        | (Observed::Missing | Observed::Partial, Observed::Known(_))
        | (Observed::Missing, Observed::Partial)
        | (Observed::Partial, Observed::Missing) => false,
    }
}

pub open spec fn observed_protection_equal_spec(
    left: Observed<ProtectionState>,
    right: Observed<ProtectionState>,
) -> bool {
    match (left, right) {
        (Observed::Known(ProtectionState::Unprotected), Observed::Known(ProtectionState::Unprotected))
        | (Observed::Known(ProtectionState::LegalHold), Observed::Known(ProtectionState::LegalHold))
        | (Observed::Known(ProtectionState::VaultLock), Observed::Known(ProtectionState::VaultLock))
        | (Observed::Known(ProtectionState::RetainedPolicy), Observed::Known(ProtectionState::RetainedPolicy))
        | (Observed::Missing, Observed::Missing)
        | (Observed::Partial, Observed::Partial) => true,
        (Observed::Known(_), Observed::Missing | Observed::Partial)
        | (Observed::Missing | Observed::Partial, Observed::Known(_))
        | (Observed::Missing, Observed::Partial)
        | (Observed::Partial, Observed::Missing) => false,
        (Observed::Known(_), Observed::Known(_)) => false,
    }
}

pub open spec fn evidence_facts_equal_spec(previous: EvidenceFacts, current: EvidenceFacts) -> bool {
    observed_i64_equal_spec(previous.created_at_epoch_day, current.created_at_epoch_day)
        && observed_i64_equal_spec(previous.window_end_epoch_day, current.window_end_epoch_day)
        && observed_bool_equal_spec(previous.manual, current.manual)
        && observed_protection_equal_spec(previous.protection, current.protection)
        && observed_i128_equal_spec(previous.size_bytes, current.size_bytes)
        && observed_bool_equal_spec(previous.scope_complete, current.scope_complete)
        && observed_bool_equal_spec(previous.ami_referenced, current.ami_referenced)
        && observed_bool_equal_spec(previous.volume_referenced, current.volume_referenced)
}

pub open spec fn duplicate_decision_spec(
    previous: EvidenceFacts,
    current: EvidenceFacts,
    already_conflicting: bool,
) -> DuplicateDecision {
    if already_conflicting || evidence_facts_equal_spec(previous, current) {
        DuplicateDecision::KeepExisting
    } else {
        DuplicateDecision::MarkConflicting
    }
}

pub open spec fn pack_admission_spec(
    previous: Option<PreviousPublication>,
    current: EvidenceFacts,
) -> PackAdmission {
    match previous {
        None => PackAdmission::Admit,
        Some(previous) => match duplicate_decision_spec(
            previous.facts,
            current,
            previous.already_conflicting,
        ) {
            DuplicateDecision::KeepExisting => PackAdmission::KeepExisting,
            DuplicateDecision::MarkConflicting => PackAdmission::MarkConflicting(previous.index),
        },
    }
}

pub open spec fn threshold_exact_created(c: i64, w: i64) -> bool {
    let age = w as int - c as int;
    let r = classify_old_manual_spec(
        Observed::Known(c),
        Observed::Known(w),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    if age >= 0 && age <= i64::MAX as int {
        (r == CoreOutcome::Waste { age_days: age as i64 }) == (age >= OLD_SNAPSHOT_AGE_DAYS as int)
            && (r == CoreOutcome::BelowAgeThreshold { observed_age_days: age as i64 })
                == (age < OLD_SNAPSHOT_AGE_DAYS as int)
    } else {
        r == CoreOutcome::InvalidObservation {
            created_at_epoch_day: c,
            window_end_epoch_day: w,
        }
    }
}

pub open spec fn threshold_exact_ebs(c: i64, w: i64) -> bool {
    let age = w as int - c as int;
    let r = classify_unreferenced_ebs_spec(
        Observed::Known(c),
        Observed::Known(w),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(false),
        Observed::Known(ProtectionState::Unprotected),
    );
    if age >= 0 && age <= i64::MAX as int {
        (r == CoreOutcome::Waste { age_days: age as i64 }) == (age >= OLD_SNAPSHOT_AGE_DAYS as int)
            && (r == CoreOutcome::BelowAgeThreshold { observed_age_days: age as i64 })
                == (age < OLD_SNAPSHOT_AGE_DAYS as int)
    } else {
        r == CoreOutcome::InvalidObservation {
            created_at_epoch_day: c,
            window_end_epoch_day: w,
        }
    }
}

pub proof fn threshold_symbolic_either_side()
    ensures
        threshold_exact_created(0, 91) && threshold_exact_created(1, 91)
            && threshold_exact_created(100, 90),
        threshold_exact_ebs(0, 91) && threshold_exact_ebs(1, 91) && threshold_exact_ebs(100, 90),
{
    assert(threshold_exact_created(0, 91));
    assert(threshold_exact_created(1, 91));
    assert(threshold_exact_created(100, 90));
    assert(threshold_exact_ebs(0, 91));
    assert(threshold_exact_ebs(1, 91));
    assert(threshold_exact_ebs(100, 90));
}

}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    OldManualDbSnapshot,
    UnreferencedEbsSnapshot,
}

#[cfg(not(inventory_verus))]
labels! { CheckId(self)
    OldManualDbSnapshot => "backup.old_manual_db_snapshot",
    UnreferencedEbsSnapshot => "backup.unreferenced_ebs_snapshot",
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    RdsDbSnapshot,
    EbsSnapshot,
}

#[cfg(not(inventory_verus))]
#[cfg_attr(kani, derive(kani::Arbitrary))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionState {
    Unprotected,
    LegalHold,
    VaultLock,
    RetainedPolicy,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observed<T> {
    Known(T),
    Missing,
    Partial,
}

#[cfg(not(inventory_verus))]
pub use self::flux_core::OLD_SNAPSHOT_AGE_DAYS;

#[cfg(not(inventory_verus))]
pub const EBS_SCOPE_SOURCE: &str = "ec2:DescribeSnapshots/DescribeVolumes/DescribeImages";

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupPolicy {
    pub id: CheckId,
    pub eligible_kind: ResourceKind,
    pub source: &'static str,
    pub quantity_unit: &'static str,
    pub evidenced_signal: &'static str,
    pub threshold_days: i64,
    pub lookback_days: i64,
    pub exclusions: &'static str,
    pub remediation: Remediation,
}

#[cfg(not(inventory_verus))]
pub const BACKUP_POLICIES: [BackupPolicy; 2] = [
    BackupPolicy {
        id: CheckId::OldManualDbSnapshot,
        eligible_kind: ResourceKind::RdsDbSnapshot,
        source: "rds:DescribeDBSnapshots",
        quantity_unit: "bytes (storage quantity only; no billing claim)",
        evidenced_signal: "manual=true; age from SnapshotCreateTime to observation-window end",
        threshold_days: OLD_SNAPSHOT_AGE_DAYS,
        lookback_days: OLD_SNAPSHOT_AGE_DAYS,
        exclusions: "automated snapshots; legal hold; vault lock; retained policy",
        remediation: Remediation::OwnerReviewExpiryAndRetention,
    },
    BackupPolicy {
        id: CheckId::UnreferencedEbsSnapshot,
        eligible_kind: ResourceKind::EbsSnapshot,
        source: EBS_SCOPE_SOURCE,
        quantity_unit: "bytes (snapshot size; no billing claim)",
        evidenced_signal: "complete same-account scope; no AMI or volume references; age from StartTime",
        threshold_days: OLD_SNAPSHOT_AGE_DAYS,
        lookback_days: OLD_SNAPSHOT_AGE_DAYS,
        exclusions: "incomplete dependency scope; any AMI reference; any volume reference",
        remediation: Remediation::OwnerReviewReferenceClosure,
    },
];

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wbackup01Evidence {
    pub kind: ResourceKind,
    pub snapshot_id: String,
    pub evidence_source: &'static str,
    pub evidence_reference: EvidenceReference,
    pub evidence_period: u64,
    pub observed_at_ms: u64,
    pub created_at_epoch_day: Observed<i64>,
    pub window_end_epoch_day: Observed<i64>,
    pub manual: Observed<bool>,
    pub protection: Observed<ProtectionState>,
    pub size_bytes: Observed<i128>,
    pub scope_complete: Observed<bool>,
    pub ami_referenced: Observed<bool>,
    pub volume_referenced: Observed<bool>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvidenceFacts {
    pub created_at_epoch_day: Observed<i64>,
    pub window_end_epoch_day: Observed<i64>,
    pub manual: Observed<bool>,
    pub protection: Observed<ProtectionState>,
    pub size_bytes: Observed<i128>,
    pub scope_complete: Observed<bool>,
    pub ami_referenced: Observed<bool>,
    pub volume_referenced: Observed<bool>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DuplicateDecision {
    KeepExisting,
    MarkConflicting,
}

#[cfg(not(inventory_verus))]
impl Wbackup01Evidence {
    fn facts(&self) -> EvidenceFacts {
        EvidenceFacts {
            created_at_epoch_day: self.created_at_epoch_day,
            window_end_epoch_day: self.window_end_epoch_day,
            manual: self.manual,
            protection: self.protection,
            size_bytes: self.size_bytes,
            scope_complete: self.scope_complete,
            ami_referenced: self.ami_referenced,
            volume_referenced: self.volume_referenced,
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreOutcome {
    Waste {
        age_days: i64,
    },
    ExclusionProtected {
        state: ProtectionState,
    },
    BelowAgeThreshold {
        observed_age_days: i64,
    },
    NotManual,
    AmIReferenced,
    VolumeReferenced,
    MissingCreationTime,
    MissingWindowEnd,
    MissingManualFlag,
    MissingProtectionState,
    MissingScope,
    PartialScope,
    IncompleteScopeCoverage {
        window_end_epoch_day: i64,
    },
    MissingAmIReference,
    MissingVolumeReference,
    InvalidObservation {
        created_at_epoch_day: i64,
        window_end_epoch_day: i64,
    },
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingClass {
    Waste,
    Exclusion,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingReason {
    OldManualDbSnapshot,
    UnreferencedEbsSnapshot,
    ProtectedResource,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PredicateObserved {
    AgeDays(i64),
    AgeThresholdDays(i64),
    Manual,
    Automated,
    Unprotected,
    Protected(ProtectionState),
    AmIReferenced,
    VolumeReferenced,
    Unreferenced,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    PredicateFalse {
        observed: PredicateObserved,
        threshold_or_counterexample: PredicateObserved,
    },
    NotEligible,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissingField {
    SnapshotCreatedAt,
    ObservationWindowEnd,
    ManualFlag,
    ProtectionState,
    DependencyScope,
    AmIReferences,
    VolumeReferences,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingEvidence(MissingField),
    ConflictingEvidence,
    EvidenceSourceMismatch {
        expected_policy_source: &'static str,
        observed_source: &'static str,
    },
    ObservationIntervalMismatch {
        observed_at_epoch_day: i64,
        window_end_epoch_day: i64,
        evidence_period_days: u64,
    },
    IncompleteCoverage {
        source: &'static str,
        window_end_epoch_day: i64,
    },
    InvalidObservation {
        created_at_epoch_day: i64,
        window_end_epoch_day: i64,
    },
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    Finding {
        class: FindingClass,
        reason: FindingReason,
    },
    NoFinding(NoFindingReason),
    NotAssessed(NotAssessedReason),
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuoteSource {
    SyntheticFixture,
    Catalog,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoEconomicClaimReason {
    HygieneOnly,
    NoVerifiedOpportunity,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EconomicEffect {
    AvoidableSavings {
        key: &'static str,
        quantity: i128,
        unit: &'static str,
        quote_source: QuoteSource,
        baseline: i128,
        alternative: i128,
        delta: i128,
        currency: &'static str,
        period: &'static str,
    },
    IncurredCost {
        key: &'static str,
        quantity: i128,
        unit: &'static str,
        observed_charge: i128,
        currency: &'static str,
        period: &'static str,
    },
    EvidenceOnly {
        key: &'static str,
        primary_id: CheckId,
    },
    NoEconomicClaim(NoEconomicClaimReason),
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    OwnerReviewExpiryAndRetention,
    OwnerReviewReferenceClosure,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceSummary {
    pub snapshot_id: String,
    pub age_days: Option<i64>,
    pub size_bytes: Option<i128>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckResult {
    pub id: CheckId,
    pub disposition: Disposition,
    pub evidence: EvidenceSummary,
    pub window_end_epoch_day: Observed<i64>,
    pub evidence_source: &'static str,
    pub evidence_reference: EvidenceReference,
    pub evidence_period: u64,
    pub observed_at_ms: u64,
    pub economic_effect: EconomicEffect,
    pub remediation: Option<Remediation>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PublicationEvidence {
    pub age_days: Option<i64>,
    pub size_bytes: Option<i128>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug)]
pub struct PublicationDecision {
    pub id: CheckId,
    pub disposition: Disposition,
    pub evidence: PublicationEvidence,
    pub economic_effect: EconomicEffect,
    pub remediation: Option<Remediation>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackAdmission {
    Admit,
    KeepExisting,
    MarkConflicting(usize),
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug)]
pub struct PreviousPublication {
    pub index: usize,
    pub facts: EvidenceFacts,
    pub already_conflicting: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_old_manual_spec(created, window_end, manual, protection)))]
#[must_use]
pub fn classify_old_manual(
    created: Observed<i64>,
    window_end: Observed<i64>,
    manual: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    match (created, window_end) {
        (Observed::Known(c), Observed::Known(w)) => {
            let age = flux_core::age_days(i128::from(c), i128::from(w));
            if !flux_core::age_is_admissible(age) {
                CoreOutcome::InvalidObservation {
                    created_at_epoch_day: c,
                    window_end_epoch_day: w,
                }
            } else {
                let Ok(age_days) = i64::try_from(age) else {
                    return CoreOutcome::InvalidObservation {
                        created_at_epoch_day: c,
                        window_end_epoch_day: w,
                    };
                };
                match manual {
                    Observed::Missing | Observed::Partial => CoreOutcome::MissingManualFlag,
                    Observed::Known(false) => CoreOutcome::NotManual,
                    Observed::Known(true) => {
                        if !flux_core::old_manual_age_meets_threshold(age_days) {
                            CoreOutcome::BelowAgeThreshold {
                                observed_age_days: age_days,
                            }
                        } else {
                            match protection {
                                Observed::Missing | Observed::Partial => {
                                    CoreOutcome::MissingProtectionState
                                }
                                Observed::Known(ProtectionState::Unprotected) => {
                                    CoreOutcome::Waste { age_days }
                                }
                                Observed::Known(p) => CoreOutcome::ExclusionProtected { state: p },
                            }
                        }
                    }
                }
            }
        }
        (Observed::Missing, _) | (Observed::Partial, _) => CoreOutcome::MissingCreationTime,
        (_, Observed::Missing) => CoreOutcome::MissingWindowEnd,
        (_, Observed::Partial) => CoreOutcome::MissingWindowEnd,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_unreferenced_ebs_spec(created, window_end, scope_complete, ami_referenced, volume_referenced, protection)))]
#[must_use]
pub fn classify_unreferenced_ebs(
    created: Observed<i64>,
    window_end: Observed<i64>,
    scope_complete: Observed<bool>,
    ami_referenced: Observed<bool>,
    volume_referenced: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    match (created, window_end) {
        (Observed::Known(c), Observed::Known(w)) => {
            let age = flux_core::age_days(i128::from(c), i128::from(w));
            if !flux_core::age_is_admissible(age) {
                CoreOutcome::InvalidObservation {
                    created_at_epoch_day: c,
                    window_end_epoch_day: w,
                }
            } else {
                let Ok(age_days) = i64::try_from(age) else {
                    return CoreOutcome::InvalidObservation {
                        created_at_epoch_day: c,
                        window_end_epoch_day: w,
                    };
                };
                if !flux_core::unreferenced_ebs_age_meets_threshold(age_days) {
                    CoreOutcome::BelowAgeThreshold {
                        observed_age_days: age_days,
                    }
                } else {
                    match scope_complete {
                        Observed::Missing => CoreOutcome::MissingScope,
                        Observed::Partial => CoreOutcome::PartialScope,
                        Observed::Known(false) => CoreOutcome::IncompleteScopeCoverage {
                            window_end_epoch_day: w,
                        },
                        Observed::Known(true) => match ami_referenced {
                            Observed::Missing | Observed::Partial => {
                                CoreOutcome::MissingAmIReference
                            }
                            Observed::Known(true) => CoreOutcome::AmIReferenced,
                            Observed::Known(false) => match volume_referenced {
                                Observed::Missing | Observed::Partial => {
                                    CoreOutcome::MissingVolumeReference
                                }
                                Observed::Known(true) => CoreOutcome::VolumeReferenced,
                                Observed::Known(false) => match protection {
                                    Observed::Missing | Observed::Partial => {
                                        CoreOutcome::MissingProtectionState
                                    }
                                    Observed::Known(state) => {
                                        let authorized = flux_core::cleanup_authorized(
                                            true,
                                            matches!(state, ProtectionState::Unprotected),
                                        );
                                        if authorized {
                                            CoreOutcome::Waste { age_days }
                                        } else {
                                            CoreOutcome::ExclusionProtected { state }
                                        }
                                    }
                                },
                            },
                        },
                    }
                }
            }
        }
        (Observed::Missing, _) | (Observed::Partial, _) => CoreOutcome::MissingCreationTime,
        (_, Observed::Missing) => CoreOutcome::MissingWindowEnd,
        (_, Observed::Partial) => CoreOutcome::MissingWindowEnd,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == decide_spec(check, facts)))]
#[must_use]
pub fn decide(check: CheckId, facts: EvidenceFacts) -> CoreOutcome {
    match check {
        CheckId::OldManualDbSnapshot => classify_old_manual(
            facts.created_at_epoch_day,
            facts.window_end_epoch_day,
            facts.manual,
            facts.protection,
        ),
        CheckId::UnreferencedEbsSnapshot => classify_unreferenced_ebs(
            facts.created_at_epoch_day,
            facts.window_end_epoch_day,
            facts.scope_complete,
            facts.ami_referenced,
            facts.volume_referenced,
            facts.protection,
        ),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == observed_i64_equal_spec(left, right)))]
fn observed_i64_equal(left: Observed<i64>, right: Observed<i64>) -> bool {
    match (left, right) {
        (Observed::Known(known_left), Observed::Known(known_right)) => known_left == known_right,
        (Observed::Missing, Observed::Missing) | (Observed::Partial, Observed::Partial) => true,
        (Observed::Known(_), Observed::Missing | Observed::Partial)
        | (Observed::Missing | Observed::Partial, Observed::Known(_))
        | (Observed::Missing, Observed::Partial)
        | (Observed::Partial, Observed::Missing) => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == observed_bool_equal_spec(left, right)))]
fn observed_bool_equal(left: Observed<bool>, right: Observed<bool>) -> bool {
    match (left, right) {
        (Observed::Known(known_left), Observed::Known(known_right)) => known_left == known_right,
        (Observed::Missing, Observed::Missing) | (Observed::Partial, Observed::Partial) => true,
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == observed_i128_equal_spec(left, right)))]
fn observed_i128_equal(left: Observed<i128>, right: Observed<i128>) -> bool {
    match (left, right) {
        (Observed::Known(known_left), Observed::Known(known_right)) => known_left == known_right,
        (Observed::Missing, Observed::Missing) | (Observed::Partial, Observed::Partial) => true,
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == observed_protection_equal_spec(left, right)))]
fn observed_protection_equal(
    left: Observed<ProtectionState>,
    right: Observed<ProtectionState>,
) -> bool {
    match (left, right) {
        (
            Observed::Known(ProtectionState::Unprotected),
            Observed::Known(ProtectionState::Unprotected),
        )
        | (
            Observed::Known(ProtectionState::LegalHold),
            Observed::Known(ProtectionState::LegalHold),
        )
        | (
            Observed::Known(ProtectionState::VaultLock),
            Observed::Known(ProtectionState::VaultLock),
        )
        | (
            Observed::Known(ProtectionState::RetainedPolicy),
            Observed::Known(ProtectionState::RetainedPolicy),
        )
        | (Observed::Missing, Observed::Missing)
        | (Observed::Partial, Observed::Partial) => true,
        (Observed::Known(_), Observed::Known(_))
        | (Observed::Known(_), Observed::Missing | Observed::Partial)
        | (Observed::Missing | Observed::Partial, Observed::Known(_))
        | (Observed::Missing, Observed::Partial)
        | (Observed::Partial, Observed::Missing) => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == evidence_facts_equal_spec(previous, current)))]
fn evidence_facts_equal(previous: EvidenceFacts, current: EvidenceFacts) -> bool {
    observed_i64_equal(previous.created_at_epoch_day, current.created_at_epoch_day)
        && observed_i64_equal(previous.window_end_epoch_day, current.window_end_epoch_day)
        && observed_bool_equal(previous.manual, current.manual)
        && observed_protection_equal(previous.protection, current.protection)
        && observed_i128_equal(previous.size_bytes, current.size_bytes)
        && observed_bool_equal(previous.scope_complete, current.scope_complete)
        && observed_bool_equal(previous.ami_referenced, current.ami_referenced)
        && observed_bool_equal(previous.volume_referenced, current.volume_referenced)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == duplicate_decision_spec(previous, current, already_conflicting)))]
#[must_use]
pub fn decide_duplicate(
    previous: EvidenceFacts,
    current: EvidenceFacts,
    already_conflicting: bool,
) -> DuplicateDecision {
    if already_conflicting || evidence_facts_equal(previous, current) {
        DuplicateDecision::KeepExisting
    } else {
        DuplicateDecision::MarkConflicting
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == publication_evidence_spec(facts)))]
pub(crate) fn publication_evidence_for(facts: EvidenceFacts) -> PublicationEvidence {
    let age_days = match (facts.created_at_epoch_day, facts.window_end_epoch_day) {
        (Observed::Known(created), Observed::Known(window_end)) => {
            let age = flux_core::age_days(i128::from(created), i128::from(window_end));
            if flux_core::age_is_admissible(age) {
                i64::try_from(age).ok()
            } else {
                None
            }
        }
        _ => None,
    };
    let size_bytes = match facts.size_bytes {
        Observed::Known(size) => Some(size),
        Observed::Missing | Observed::Partial => None,
    };
    PublicationEvidence {
        age_days,
        size_bytes,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == finding_reason_spec(check)))]
fn finding_reason_for(check: CheckId) -> FindingReason {
    match check {
        CheckId::OldManualDbSnapshot => FindingReason::OldManualDbSnapshot,
        CheckId::UnreferencedEbsSnapshot => FindingReason::UnreferencedEbsSnapshot,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == remediation_for_outcome_spec(check, outcome)))]
fn remediation_for(check: CheckId, outcome: CoreOutcome) -> Option<Remediation> {
    match outcome {
        CoreOutcome::Waste { .. } => match check {
            CheckId::OldManualDbSnapshot => Some(Remediation::OwnerReviewExpiryAndRetention),
            CheckId::UnreferencedEbsSnapshot => Some(Remediation::OwnerReviewReferenceClosure),
        },
        CoreOutcome::ExclusionProtected { .. }
        | CoreOutcome::BelowAgeThreshold { .. }
        | CoreOutcome::NotManual
        | CoreOutcome::AmIReferenced
        | CoreOutcome::VolumeReferenced
        | CoreOutcome::MissingCreationTime
        | CoreOutcome::MissingWindowEnd
        | CoreOutcome::MissingManualFlag
        | CoreOutcome::MissingProtectionState
        | CoreOutcome::MissingScope
        | CoreOutcome::PartialScope
        | CoreOutcome::IncompleteScopeCoverage { .. }
        | CoreOutcome::MissingAmIReference
        | CoreOutcome::MissingVolumeReference
        | CoreOutcome::InvalidObservation { .. } => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures effect_matches_outcome_spec(outcome, result)))]
fn effect_for(outcome: CoreOutcome) -> EconomicEffect {
    match outcome {
        CoreOutcome::Waste { .. } => {
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
        }
        CoreOutcome::ExclusionProtected { .. }
        | CoreOutcome::BelowAgeThreshold { .. }
        | CoreOutcome::NotManual
        | CoreOutcome::AmIReferenced
        | CoreOutcome::VolumeReferenced
        | CoreOutcome::MissingCreationTime
        | CoreOutcome::MissingWindowEnd
        | CoreOutcome::MissingManualFlag
        | CoreOutcome::MissingProtectionState
        | CoreOutcome::MissingScope
        | CoreOutcome::PartialScope
        | CoreOutcome::IncompleteScopeCoverage { .. }
        | CoreOutcome::MissingAmIReference
        | CoreOutcome::MissingVolumeReference
        | CoreOutcome::InvalidObservation { .. } => {
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures disposition_matches_outcome_spec(check, outcome, result)))]
fn disposition_for(check: CheckId, outcome: CoreOutcome) -> Disposition {
    match outcome {
        CoreOutcome::Waste { .. } => Disposition::Finding {
            class: FindingClass::Waste,
            reason: finding_reason_for(check),
        },
        CoreOutcome::ExclusionProtected { .. } => Disposition::Finding {
            class: FindingClass::Exclusion,
            reason: FindingReason::ProtectedResource,
        },
        CoreOutcome::BelowAgeThreshold { observed_age_days } => {
            Disposition::NoFinding(NoFindingReason::PredicateFalse {
                observed: PredicateObserved::AgeDays(observed_age_days),
                threshold_or_counterexample: PredicateObserved::AgeThresholdDays(
                    OLD_SNAPSHOT_AGE_DAYS,
                ),
            })
        }
        CoreOutcome::NotManual => Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::Automated,
            threshold_or_counterexample: PredicateObserved::Manual,
        }),
        CoreOutcome::AmIReferenced => Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::AmIReferenced,
            threshold_or_counterexample: PredicateObserved::Unreferenced,
        }),
        CoreOutcome::VolumeReferenced => Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::VolumeReferenced,
            threshold_or_counterexample: PredicateObserved::Unreferenced,
        }),
        CoreOutcome::MissingCreationTime => Disposition::NotAssessed(
            NotAssessedReason::MissingEvidence(MissingField::SnapshotCreatedAt),
        ),
        CoreOutcome::MissingWindowEnd => Disposition::NotAssessed(
            NotAssessedReason::MissingEvidence(MissingField::ObservationWindowEnd),
        ),
        CoreOutcome::MissingManualFlag => {
            Disposition::NotAssessed(NotAssessedReason::MissingEvidence(MissingField::ManualFlag))
        }
        CoreOutcome::MissingProtectionState => Disposition::NotAssessed(
            NotAssessedReason::MissingEvidence(MissingField::ProtectionState),
        ),
        CoreOutcome::MissingScope | CoreOutcome::PartialScope => Disposition::NotAssessed(
            NotAssessedReason::MissingEvidence(MissingField::DependencyScope),
        ),
        CoreOutcome::IncompleteScopeCoverage {
            window_end_epoch_day,
        } => Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
            source: EBS_SCOPE_SOURCE,
            window_end_epoch_day,
        }),
        CoreOutcome::MissingAmIReference => Disposition::NotAssessed(
            NotAssessedReason::MissingEvidence(MissingField::AmIReferences),
        ),
        CoreOutcome::MissingVolumeReference => Disposition::NotAssessed(
            NotAssessedReason::MissingEvidence(MissingField::VolumeReferences),
        ),
        CoreOutcome::InvalidObservation {
            created_at_epoch_day,
            window_end_epoch_day,
        } => Disposition::NotAssessed(NotAssessedReason::InvalidObservation {
            created_at_epoch_day,
            window_end_epoch_day,
        }),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == eligibility_spec(check, kind)))]
pub(crate) fn eligibility_for(check: CheckId, kind: ResourceKind) -> bool {
    matches!(
        (check, kind),
        (CheckId::OldManualDbSnapshot, ResourceKind::RdsDbSnapshot)
            | (CheckId::UnreferencedEbsSnapshot, ResourceKind::EbsSnapshot)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == check_for_kind_spec(kind))
)]
pub(crate) fn check_for_kind(kind: ResourceKind) -> CheckId {
    match kind {
        ResourceKind::RdsDbSnapshot => CheckId::OldManualDbSnapshot,
        ResourceKind::EbsSnapshot => CheckId::UnreferencedEbsSnapshot,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.id == check,
    result.evidence == publication_evidence_spec(facts),
    publication_effect_matches_spec(check, eligibility_spec(check, kind), facts, result.economic_effect),
    result.remediation == publication_remediation_spec(check, eligibility_spec(check, kind), facts),
    publication_disposition_matches_spec(check, eligibility_spec(check, kind), facts, result.disposition),
))]
pub(crate) fn publication_for(
    check: CheckId,
    kind: ResourceKind,
    facts: EvidenceFacts,
) -> PublicationDecision {
    let eligible = eligibility_for(check, kind);
    let evidence = publication_evidence_for(facts);
    if !eligible {
        return PublicationDecision {
            id: check,
            disposition: Disposition::NoFinding(NoFindingReason::NotEligible),
            evidence,
            economic_effect: EconomicEffect::NoEconomicClaim(
                NoEconomicClaimReason::NoVerifiedOpportunity,
            ),
            remediation: None,
        };
    }
    let outcome = decide(check, facts);
    PublicationDecision {
        id: check,
        disposition: disposition_for(check, outcome),
        evidence,
        economic_effect: effect_for(outcome),
        remediation: remediation_for(check, outcome),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures conflict_publication_matches_spec(id, result)))]
pub(crate) fn conflicting_publication(id: CheckId) -> PublicationDecision {
    PublicationDecision {
        id,
        disposition: Disposition::NotAssessed(NotAssessedReason::ConflictingEvidence),
        evidence: PublicationEvidence {
            age_days: None,
            size_bytes: None,
        },
        economic_effect: EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoVerifiedOpportunity,
        ),
        remediation: None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == pack_admission_spec(previous, current)))]
pub(crate) fn decide_pack_admission(
    previous: Option<PreviousPublication>,
    current: EvidenceFacts,
) -> PackAdmission {
    match previous {
        None => PackAdmission::Admit,
        Some(present_previous) => {
            match decide_duplicate(
                present_previous.facts,
                current,
                present_previous.already_conflicting,
            ) {
                DuplicateDecision::KeepExisting => PackAdmission::KeepExisting,
                DuplicateDecision::MarkConflicting => {
                    PackAdmission::MarkConflicting(present_previous.index)
                }
            }
        }
    }
}

#[cfg(not(inventory_verus))]
fn into_check_result(ev: &Wbackup01Evidence, publication: PublicationDecision) -> CheckResult {
    CheckResult {
        id: publication.id,
        disposition: publication.disposition,
        evidence: EvidenceSummary {
            snapshot_id: ev.snapshot_id.clone(),
            age_days: publication.evidence.age_days,
            size_bytes: publication.evidence.size_bytes,
        },
        window_end_epoch_day: ev.window_end_epoch_day,
        evidence_source: ev.evidence_source,
        evidence_reference: ev.evidence_reference,
        evidence_period: ev.evidence_period,
        observed_at_ms: ev.observed_at_ms,
        economic_effect: publication.economic_effect,
        remediation: publication.remediation,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == policy_source_spec(check)))]
fn policy_source(check: CheckId) -> &'static str {
    match check {
        CheckId::OldManualDbSnapshot => "rds:DescribeDBSnapshots",
        CheckId::UnreferencedEbsSnapshot => "ec2:DescribeSnapshots/DescribeVolumes/DescribeImages",
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_source_matches_spec(check, source@)))]
fn source_matches(check: CheckId, source: &str) -> bool {
    flux_core::policy_source_matches(policy_source(check), source)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == observation_interval_matches_spec(window_end_epoch_day, observed_at_ms, evidence_period)))]
fn observation_interval_matches(
    window_end_epoch_day: Observed<i64>,
    observed_at_ms: u64,
    evidence_period: u64,
) -> bool {
    match window_end_epoch_day {
        Observed::Known(known_window_end_epoch_day) => {
            let Ok(observed_day) = i64::try_from(flux_core::observed_at_epoch_day(observed_at_ms))
            else {
                return false;
            };
            flux_core::interval_days_valid(
                i128::from(known_window_end_epoch_day),
                i128::from(observed_day),
                i128::from(evidence_period),
            )
        }
        Observed::Missing | Observed::Partial => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classification_gate_spec(check, kind, source@, window_end_epoch_day, observed_at_ms, evidence_period)))]
pub(crate) fn classification_gate(
    check: CheckId,
    kind: ResourceKind,
    source: &str,
    window_end_epoch_day: Observed<i64>,
    observed_at_ms: u64,
    evidence_period: u64,
) -> flux_core::AdmissionGate {
    flux_core::admission_gate(
        eligibility_for(check, kind),
        source_matches(check, source),
        observation_interval_matches(window_end_epoch_day, observed_at_ms, evidence_period),
    )
}

#[cfg(not(inventory_verus))]
fn observation_interval_mismatch(ev: &Wbackup01Evidence) -> Option<NotAssessedReason> {
    let window_end_epoch_day = match ev.window_end_epoch_day {
        Observed::Known(window_end) => window_end,
        Observed::Missing | Observed::Partial => return None,
    };
    let observed_at_epoch_day =
        i64::try_from(flux_core::observed_at_epoch_day(ev.observed_at_ms)).ok()?;
    Some(NotAssessedReason::ObservationIntervalMismatch {
        observed_at_epoch_day,
        window_end_epoch_day,
        evidence_period_days: ev.evidence_period,
    })
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn classify(check: CheckId, ev: &Wbackup01Evidence) -> CheckResult {
    let gate = classification_gate(
        check,
        ev.kind,
        ev.evidence_source,
        ev.window_end_epoch_day,
        ev.observed_at_ms,
        ev.evidence_period,
    );
    let publication = match gate {
        flux_core::AdmissionGate::EvidenceSourceMismatch => PublicationDecision {
            id: check,
            disposition: Disposition::NotAssessed(NotAssessedReason::EvidenceSourceMismatch {
                expected_policy_source: policy_source(check),
                observed_source: ev.evidence_source,
            }),
            evidence: PublicationEvidence {
                age_days: None,
                size_bytes: None,
            },
            economic_effect: EconomicEffect::NoEconomicClaim(
                NoEconomicClaimReason::NoVerifiedOpportunity,
            ),
            remediation: None,
        },
        flux_core::AdmissionGate::ObservationIntervalMismatch => {
            match observation_interval_mismatch(ev) {
                Some(reason) => PublicationDecision {
                    id: check,
                    disposition: Disposition::NotAssessed(reason),
                    evidence: PublicationEvidence {
                        age_days: None,
                        size_bytes: None,
                    },
                    economic_effect: EconomicEffect::NoEconomicClaim(
                        NoEconomicClaimReason::NoVerifiedOpportunity,
                    ),
                    remediation: None,
                },
                None => publication_for(check, ev.kind, ev.facts()),
            }
        }
        flux_core::AdmissionGate::Publish => publication_for(check, ev.kind, ev.facts()),
    };
    into_check_result(ev, publication)
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn evaluate_wbackup01(ev: &Wbackup01Evidence) -> CheckResult {
    classify(check_for_kind(ev.kind), ev)
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectionRejection {
    NotAWasteFinding,
    SubjectIdentityMismatch,
    EvidenceProvenanceMismatch,
    HistoricalFinding,
    CostAlreadyEstablished,
    InvalidTerms,
    AllocationFailed,
    PriceBindingNotProven,
}

#[cfg(not(inventory_verus))]
impl std::fmt::Display for ProjectionRejection {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAWasteFinding => formatter.write_str("not a waste finding"),
            Self::SubjectIdentityMismatch => {
                formatter.write_str("subject or rule identity mismatch")
            }
            Self::EvidenceProvenanceMismatch => {
                formatter.write_str("finding observation provenance mismatch")
            }
            Self::HistoricalFinding => formatter.write_str("finding is not in a current section"),
            Self::CostAlreadyEstablished => formatter.write_str("cost is already established"),
            Self::InvalidTerms => formatter.write_str("invalid savings terms"),
            Self::AllocationFailed => {
                formatter.write_str("unable to allocate recommendation batch")
            }
            Self::PriceBindingNotProven => formatter.write_str("price binding is not proven"),
        }
    }
}

#[cfg(not(inventory_verus))]
impl std::error::Error for ProjectionRejection {}

#[cfg(not(inventory_verus))]
fn savings_recommendation<'a>(
    finding_view: crate::evidence::view::FindingView<'a>,
    result: &CheckResult,
    amount: Option<&'a str>,
    currency: &'a str,
    period: BillingPeriod,
) -> Result<crate::report::csv::savings::SavingsRecommendationInput<'a>, ProjectionRejection> {
    let recommendation = crate::report::csv::savings::SavingsRecommendationInput::new(
        finding_view,
        amount,
        currency,
        period,
    )
    .map_err(|_| ProjectionRejection::InvalidTerms)?;
    check_pricing_join(finding_view, result, amount)?;
    Ok(recommendation)
}

#[cfg(not(inventory_verus))]
fn expected_resource_kind(id: CheckId) -> &'static str {
    match id {
        CheckId::OldManualDbSnapshot => "AWS::RDS::DBSnapshot",
        CheckId::UnreferencedEbsSnapshot => "AWS::EC2::Snapshot",
    }
}

#[cfg(not(inventory_verus))]
fn check_disposition_binding(
    finding_view: crate::evidence::view::FindingView<'_>,
    result: &CheckResult,
) -> Result<(), ProjectionRejection> {
    let finding = finding_view.finding();
    let is_current_waste = matches!(
        result.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            ..
        }
    );
    if !is_current_waste {
        return Err(ProjectionRejection::NotAWasteFinding);
    }
    if !observation_interval_matches(
        result.window_end_epoch_day,
        result.observed_at_ms,
        result.evidence_period,
    ) {
        return Err(ProjectionRejection::EvidenceProvenanceMismatch);
    }

    if finding.subject_key() != result.evidence.snapshot_id.as_bytes()
        || finding.rule_id() != result.id.as_str().as_bytes()
    {
        return Err(ProjectionRejection::SubjectIdentityMismatch);
    }
    if finding_view.resource().kind.as_str() != expected_resource_kind(result.id) {
        return Err(ProjectionRejection::SubjectIdentityMismatch);
    }
    let provenance = finding.selected_provenance();
    if provenance.source() != result.evidence_source.as_bytes()
        || provenance.evidence_reference() != result.evidence_reference
        || finding.period() != result.evidence_period
        || provenance.observation().observed_at_ms() != result.observed_at_ms
    {
        return Err(ProjectionRejection::EvidenceProvenanceMismatch);
    }
    Ok(())
}

#[cfg(not(inventory_verus))]
fn check_finding_proven_pricing_basis(
    finding: &crate::evidence::fact::Finding,
) -> Result<(), ProjectionRejection> {
    match finding.envelope().amount_basis() {
        AmountBasis::Gross { .. }
        | AmountBasis::Incremental { .. }
        | AmountBasis::Uncertain { .. } => Err(ProjectionRejection::CostAlreadyEstablished),
        AmountBasis::Absent | AmountBasis::KnownZero => Ok(()),
    }
}

#[cfg(not(inventory_verus))]
fn check_pricing_join(
    finding_view: crate::evidence::view::FindingView<'_>,
    result: &CheckResult,
    amount: Option<&str>,
) -> Result<(), ProjectionRejection> {
    check_disposition_binding(finding_view, result)?;
    check_finding_proven_pricing_basis(finding_view.finding())?;
    match amount {
        None => Ok(()),
        Some(_) => Err(ProjectionRejection::PriceBindingNotProven),
    }
}

#[cfg(not(inventory_verus))]
pub fn savings_recommendation_current_only<'data>(
    view: &crate::evidence::view::AssessmentView<'data>,
    result: &CheckResult,
    amount: Option<&'data str>,
    currency: &'data str,
    period: BillingPeriod,
) -> Result<crate::report::csv::savings::SavingsRecommendationInput<'data>, ProjectionRejection> {
    if matches!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::ConflictingEvidence)
    ) {
        return Err(ProjectionRejection::NotAWasteFinding);
    }
    let mut identity_matched = false;
    let mut expected_kind_matched = false;
    let mut provenance_matched = None;
    for finding_view in view
        .sections()
        .iter()
        .flat_map(|section| section.findings().iter().copied())
    {
        let finding = finding_view.finding();
        if finding.rule_id() != result.id.as_str().as_bytes()
            || finding.subject_key() != result.evidence.snapshot_id.as_bytes()
        {
            continue;
        }
        identity_matched = true;
        if finding_view.resource().kind.as_str() != expected_resource_kind(result.id) {
            continue;
        }
        expected_kind_matched = true;
        let provenance = finding.selected_provenance();
        if provenance.source() == result.evidence_source.as_bytes()
            && provenance.evidence_reference() == result.evidence_reference
            && finding.period() == result.evidence_period
            && provenance.observation().observed_at_ms() == result.observed_at_ms
            && observation_interval_matches(
                result.window_end_epoch_day,
                result.observed_at_ms,
                result.evidence_period,
            )
        {
            provenance_matched = Some(finding_view);
            break;
        }
    }
    let matched = match provenance_matched {
        Some(finding) => finding,
        None if identity_matched && !expected_kind_matched => {
            return Err(ProjectionRejection::SubjectIdentityMismatch);
        }
        None if identity_matched => {
            return Err(ProjectionRejection::EvidenceProvenanceMismatch);
        }
        None => return Err(ProjectionRejection::HistoricalFinding),
    };
    savings_recommendation(matched, result, amount, currency, period)
}

#[cfg(not(inventory_verus))]
pub fn recommendations_for_pack<'data>(
    view: &crate::evidence::view::AssessmentView<'data>,
    evidences: &[Wbackup01Evidence],
    amount: Option<&'data str>,
    currency: &'data str,
    period: BillingPeriod,
) -> Result<Vec<crate::report::csv::savings::SavingsRecommendationInput<'data>>, ProjectionRejection>
{
    let results = evaluate_pack(evidences);
    let mut recommendations = Vec::new();
    recommendations
        .try_reserve(results.len())
        .map_err(|_| ProjectionRejection::AllocationFailed)?;
    for result in &results {
        if matches!(
            result.disposition,
            Disposition::Finding {
                class: FindingClass::Waste,
                ..
            }
        ) {
            recommendations.push(savings_recommendation_current_only(
                view, result, amount, currency, period,
            )?);
        }
    }
    Ok(recommendations)
}

#[cfg(not(inventory_verus))]
pub fn evaluate_pack(evidences: &[Wbackup01Evidence]) -> Vec<CheckResult> {
    use std::collections::{BTreeMap, btree_map::Entry};
    fn identity(ev: &Wbackup01Evidence) -> (&'static str, &str) {
        (check_for_kind(ev.kind).as_str(), ev.snapshot_id.as_str())
    }
    if crate::waste::bindings::short_distinct(evidences, &identity) {
        return evidences.iter().map(evaluate_wbackup01).collect();
    }
    const INLINE: usize = 16;
    let mut positions = BTreeMap::new();
    let mut inline: [Option<&Wbackup01Evidence>; INLINE] = [None; INLINE];
    let mut results = Vec::with_capacity(evidences.len().min(INLINE));
    for current in evidences {
        let key = identity(current);
        let prior = if evidences.len() <= INLINE {
            let found = inline
                .iter()
                .copied()
                .map_while(std::convert::identity)
                .enumerate()
                .find(|(_, row)| identity(row) == key);
            if found.is_none()
                && let Some(slot) = inline.get_mut(results.len())
            {
                *slot = Some(current);
            }
            found
        } else {
            match positions.entry(key) {
                Entry::Vacant(slot) => {
                    slot.insert((results.len(), current));
                    None
                }
                Entry::Occupied(slot) => Some(*slot.get()),
            }
        };
        let Some((index, earlier)) = prior else {
            results.push(evaluate_wbackup01(current));
            continue;
        };
        if let Some(existing) = results.get_mut(index) {
            let previous = PreviousPublication {
                index,
                facts: earlier.facts(),
                already_conflicting: matches!(
                    existing.disposition,
                    Disposition::NotAssessed(NotAssessedReason::ConflictingEvidence)
                ),
            };
            let provenance_conflict = !previous.already_conflicting
                && (earlier.evidence_source != current.evidence_source
                    || earlier.evidence_reference != current.evidence_reference
                    || earlier.evidence_period != current.evidence_period
                    || earlier.observed_at_ms != current.observed_at_ms);
            if provenance_conflict
                || matches!(
                    decide_pack_admission(Some(previous), current.facts()),
                    PackAdmission::MarkConflicting(_)
                )
            {
                *existing = into_check_result(current, conflicting_publication(existing.id));
            }
        }
    }
    results
}

#[cfg(kani)]
mod kani_proofs;
