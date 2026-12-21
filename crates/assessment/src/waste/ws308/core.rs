#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CheckId {
    StandardIaEarlyDelete,
    OneZoneIaEarlyDelete,
    GlacierInstantRetrievalEarlyDelete,
    GlacierFlexibleRetrievalEarlyDelete,
    GlacierDeepArchiveEarlyDelete,
}

impl CheckId {
    pub const ALL: [Self; 5] = [
        Self::StandardIaEarlyDelete,
        Self::OneZoneIaEarlyDelete,
        Self::GlacierInstantRetrievalEarlyDelete,
        Self::GlacierFlexibleRetrievalEarlyDelete,
        Self::GlacierDeepArchiveEarlyDelete,
    ];

    pub const fn minimum_days(self) -> i64 {
        match self {
            Self::StandardIaEarlyDelete | Self::OneZoneIaEarlyDelete => 30,
            Self::GlacierInstantRetrievalEarlyDelete
            | Self::GlacierFlexibleRetrievalEarlyDelete => 90,
            Self::GlacierDeepArchiveEarlyDelete => 180,
        }
    }

    pub const fn lookback_days(self) -> i64 {
        366
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageKind {
    StandardIa,
    OneZoneIa,
    GlacierInstantRetrieval,
    GlacierFlexibleRetrieval,
    GlacierDeepArchive,
    Other,
}

impl StorageKind {
    pub const fn check_id(self) -> Option<CheckId> {
        match self {
            Self::StandardIa => Some(CheckId::StandardIaEarlyDelete),
            Self::OneZoneIa => Some(CheckId::OneZoneIaEarlyDelete),
            Self::GlacierInstantRetrieval => Some(CheckId::GlacierInstantRetrievalEarlyDelete),
            Self::GlacierFlexibleRetrieval => Some(CheckId::GlacierFlexibleRetrievalEarlyDelete),
            Self::GlacierDeepArchive => Some(CheckId::GlacierDeepArchiveEarlyDelete),
            Self::Other => None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeleteObservation {
    Missing,
    Observed,
    NotObserved,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeleteEvidence<'a> {
    pub subject: &'a str,
    pub evidence_reference: &'a str,
    pub storage_kind: StorageKind,
    pub object_size_bytes: u64,
    pub stored_from_day: Option<i64>,
    pub deleted_at_day: Option<i64>,
    pub lookback_start_day: Option<i64>,
    pub dependency_scope_complete: bool,
    pub delete_observation: DeleteObservation,
    pub protected_or_retained: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Eligibility<'a> {
    pub check_id: CheckId,
    pub subject: &'a str,
    pub evidence_reference: &'a str,
    pub period_day: i64,
    pub days_short: i64,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision<'a> {
    NoMatch,
    NotAssessed(DecisionReason),
    Eligible(Eligibility<'a>),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecisionReason {
    MissingDependencyScope,
    MissingDeleteObservation,
    MissingSubject,
    MissingEvidenceReference,
    MissingObservation,
    InvalidObservationInterval,
    OutsideLookback,
    ProtectedOrRetained,
}

/// Shared executable policy gate: pricing follows only a subject-bound Eligible result.
#[cfg_attr(inventory_verus, verus_verify)]
pub fn classify<'a>(id: CheckId, evidence: DeleteEvidence<'a>) -> Decision<'a> {
    if evidence.storage_kind.check_id() != Some(id) {
        return Decision::NoMatch;
    }
    if !evidence.dependency_scope_complete {
        return Decision::NotAssessed(DecisionReason::MissingDependencyScope);
    }
    match evidence.delete_observation {
        DeleteObservation::Missing => {
            return Decision::NotAssessed(DecisionReason::MissingDeleteObservation);
        }
        DeleteObservation::NotObserved => return Decision::NoMatch,
        DeleteObservation::Observed => {}
    }
    if evidence.subject.is_empty() {
        return Decision::NotAssessed(DecisionReason::MissingSubject);
    }
    if evidence.evidence_reference.is_empty() {
        return Decision::NotAssessed(DecisionReason::MissingEvidenceReference);
    }
    let (Some(stored_from), Some(deleted_at), Some(lookback_start)) = (
        evidence.stored_from_day,
        evidence.deleted_at_day,
        evidence.lookback_start_day,
    ) else {
        return Decision::NotAssessed(DecisionReason::MissingObservation);
    };
    let Some(lookback_days) = deleted_at.checked_sub(lookback_start) else {
        return Decision::NotAssessed(DecisionReason::InvalidObservationInterval);
    };
    if lookback_days < 0 || lookback_days > id.lookback_days() {
        return Decision::NotAssessed(DecisionReason::OutsideLookback);
    }
    let Some(stored_days) = deleted_at.checked_sub(stored_from) else {
        return Decision::NotAssessed(DecisionReason::InvalidObservationInterval);
    };
    if stored_days < 0 {
        return Decision::NotAssessed(DecisionReason::InvalidObservationInterval);
    }
    if evidence.protected_or_retained {
        return Decision::NotAssessed(DecisionReason::ProtectedOrRetained);
    }
    if stored_days >= id.minimum_days() {
        return Decision::NoMatch;
    }
    Decision::Eligible(Eligibility {
        check_id: id,
        subject: evidence.subject,
        evidence_reference: evidence.evidence_reference,
        period_day: deleted_at,
        days_short: id.minimum_days() - stored_days,
    })
}
