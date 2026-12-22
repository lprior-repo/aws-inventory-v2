#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int, minimum: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CheckId {
    #[cfg_attr(flux, flux::variant(CheckId[0, 30]))]
    StandardIaEarlyDelete,
    #[cfg_attr(flux, flux::variant(CheckId[1, 30]))]
    OneZoneIaEarlyDelete,
    #[cfg_attr(flux, flux::variant(CheckId[2, 90]))]
    GlacierInstantRetrievalEarlyDelete,
    #[cfg_attr(flux, flux::variant(CheckId[3, 90]))]
    GlacierFlexibleRetrievalEarlyDelete,
    #[cfg_attr(flux, flux::variant(CheckId[4, 180]))]
    GlacierDeepArchiveEarlyDelete,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const ALL: [Self; 5] = [
        Self::StandardIaEarlyDelete,
        Self::OneZoneIaEarlyDelete,
        Self::GlacierInstantRetrievalEarlyDelete,
        Self::GlacierFlexibleRetrievalEarlyDelete,
        Self::GlacierDeepArchiveEarlyDelete,
    ];

    #[cfg_attr(flux, flux::sig(fn(self: CheckId[@kind, @minimum]) -> i64{v: v == minimum}))]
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
#[cfg_attr(flux, flux::refined_by(storage_code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageKind {
    #[cfg_attr(flux, flux::variant(StorageKind[0]))]
    StandardIa,
    #[cfg_attr(flux, flux::variant(StorageKind[1]))]
    OneZoneIa,
    #[cfg_attr(flux, flux::variant(StorageKind[2]))]
    GlacierInstantRetrieval,
    #[cfg_attr(flux, flux::variant(StorageKind[3]))]
    GlacierFlexibleRetrieval,
    #[cfg_attr(flux, flux::variant(StorageKind[4]))]
    GlacierDeepArchive,
    #[cfg_attr(flux, flux::variant(StorageKind[5]))]
    Other,
}

#[cfg(not(inventory_verus))]
impl StorageKind {
    #[cfg_attr(flux, flux::sig(fn(self: StorageKind[@storage_code]) -> Option<CheckId>))]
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

    #[cfg_attr(flux, flux::sig(fn(self: StorageKind[@storage_code], id: CheckId[@check_code, @minimum]) -> bool{v: !v || storage_code == check_code}))]
    pub const fn matches_check(self, id: CheckId) -> bool {
        matches!(
            (self, id),
            (Self::StandardIa, CheckId::StandardIaEarlyDelete)
                | (Self::OneZoneIa, CheckId::OneZoneIaEarlyDelete)
                | (
                    Self::GlacierInstantRetrieval,
                    CheckId::GlacierInstantRetrievalEarlyDelete
                )
                | (
                    Self::GlacierFlexibleRetrieval,
                    CheckId::GlacierFlexibleRetrievalEarlyDelete
                )
                | (
                    Self::GlacierDeepArchive,
                    CheckId::GlacierDeepArchiveEarlyDelete
                )
        )
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeleteObservation {
    #[cfg_attr(flux, flux::variant(DeleteObservation[0]))]
    Missing,
    #[cfg_attr(flux, flux::variant(DeleteObservation[1]))]
    Observed,
    #[cfg_attr(flux, flux::variant(DeleteObservation[2]))]
    NotObserved,
}

#[cfg(not(inventory_verus))]
impl DeleteObservation {
    #[cfg_attr(flux, flux::sig(fn(self: DeleteObservation[@kind]) -> bool{v: v == (kind == 1)}))]
    pub const fn is_observed(self) -> bool {
        match self {
            Self::Observed => true,
            Self::Missing | Self::NotObserved => false,
        }
    }
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (value@ == expected@)))]
fn text_matches(value: &str, expected: &str) -> bool {
    value == expected
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeleteEvidence<'a> {
    pub subject: &'a str,
    pub evidence_reference: &'a str,
    pub region: &'a str,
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
#[cfg_attr(flux, flux::refined_by(check: int, minimum: int, period: int, shortfall: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Eligibility<'a> {
    #[cfg_attr(flux, flux::field(CheckId[check, minimum]))]
    pub check_id: CheckId,
    pub subject: &'a str,
    pub evidence_reference: &'a str,
    #[cfg_attr(flux, flux::field(i64[period]))]
    pub period_day: i64,
    #[cfg_attr(flux, flux::field(i64[shortfall]))]
    pub days_short: i64,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int, reason: int, check: int, minimum: int, period: int, shortfall: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision<'a> {
    #[cfg_attr(flux, flux::variant(Decision[0, 0, -1, -1, 0, 0]))]
    NoMatch,
    #[cfg_attr(flux, flux::variant((DecisionReason[@reason]) -> Decision[1, reason, -1, -1, 0, 0]))]
    NotAssessed(DecisionReason),
    #[cfg_attr(flux, flux::variant((Eligibility[@eligibility]) -> Decision[2, 0, eligibility.check, eligibility.minimum, eligibility.period, eligibility.shortfall]))]
    Eligible(Eligibility<'a>),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecisionReason {
    #[cfg_attr(flux, flux::variant(DecisionReason[0]))]
    MissingDependencyScope,
    #[cfg_attr(flux, flux::variant(DecisionReason[1]))]
    MissingDeleteObservation,
    #[cfg_attr(flux, flux::variant(DecisionReason[2]))]
    MissingSubject,
    #[cfg_attr(flux, flux::variant(DecisionReason[3]))]
    MissingEvidenceReference,
    #[cfg_attr(flux, flux::variant(DecisionReason[4]))]
    MissingObservation,
    #[cfg_attr(flux, flux::variant(DecisionReason[5]))]
    InvalidObservationInterval,
    #[cfg_attr(flux, flux::variant(DecisionReason[6]))]
    OutsideLookback,
    #[cfg_attr(flux, flux::variant(DecisionReason[7]))]
    ProtectedOrRetained,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn minimum_days_spec(id: CheckId) -> int {
        match id {
            CheckId::StandardIaEarlyDelete | CheckId::OneZoneIaEarlyDelete => 30,
            CheckId::GlacierInstantRetrievalEarlyDelete
            | CheckId::GlacierFlexibleRetrievalEarlyDelete => 90,
            CheckId::GlacierDeepArchiveEarlyDelete => 180,
        }
    }

    pub open spec fn storage_check_id_spec(kind: StorageKind) -> Option<CheckId> {
        match kind {
            StorageKind::StandardIa => Some(CheckId::StandardIaEarlyDelete),
            StorageKind::OneZoneIa => Some(CheckId::OneZoneIaEarlyDelete),
            StorageKind::GlacierInstantRetrieval => Some(CheckId::GlacierInstantRetrievalEarlyDelete),
            StorageKind::GlacierFlexibleRetrieval => Some(CheckId::GlacierFlexibleRetrievalEarlyDelete),
            StorageKind::GlacierDeepArchive => Some(CheckId::GlacierDeepArchiveEarlyDelete),
            StorageKind::Other => None,
        }
    }

    pub open spec fn storage_matches_spec(kind: StorageKind, id: CheckId) -> bool {
        storage_check_id_spec(kind) == Some(id)
    }

    pub open spec fn observation_present_spec(observation: DeleteObservation) -> bool {
        observation == DeleteObservation::Observed
    }

    pub open spec fn text_is_empty_spec(value: &str) -> bool {
        value@ == ""@
    }

    pub exec fn text_is_empty_exec(value: &str) -> (result: bool)
        ensures result == text_is_empty_spec(value)
    {
        text_matches(value, "")
    }

    pub open spec fn classify_spec<'a>(id: CheckId, evidence: DeleteEvidence<'a>) -> Decision<'a> {
        if !storage_matches_spec(evidence.storage_kind, id) {
            Decision::NoMatch
        } else if !evidence.dependency_scope_complete {
            Decision::NotAssessed(DecisionReason::MissingDependencyScope)
        } else if evidence.delete_observation == DeleteObservation::Missing {
            Decision::NotAssessed(DecisionReason::MissingDeleteObservation)
        } else if evidence.delete_observation == DeleteObservation::NotObserved {
            Decision::NoMatch
        } else if !observation_present_spec(evidence.delete_observation) {
            Decision::NotAssessed(DecisionReason::MissingDeleteObservation)
        } else if evidence.subject@ == ""@ {
            Decision::NotAssessed(DecisionReason::MissingSubject)
        } else if evidence.evidence_reference@ == ""@ {
            Decision::NotAssessed(DecisionReason::MissingEvidenceReference)
        } else {
            match (evidence.stored_from_day, evidence.deleted_at_day, evidence.lookback_start_day) {
                (Some(stored_from), Some(deleted_at), Some(lookback_start)) => {
                    let lookback_days = deleted_at as int - lookback_start as int;
                    if lookback_days < i64::MIN as int || lookback_days > i64::MAX as int {
                        Decision::NotAssessed(DecisionReason::InvalidObservationInterval)
                    } else if lookback_days < 0 || lookback_days > 366 {
                        Decision::NotAssessed(DecisionReason::OutsideLookback)
                    } else {
                        let stored_days = deleted_at as int - stored_from as int;
                        if stored_days < i64::MIN as int || stored_days > i64::MAX as int || stored_days < 0 {
                            Decision::NotAssessed(DecisionReason::InvalidObservationInterval)
                        } else if evidence.protected_or_retained {
                            Decision::NotAssessed(DecisionReason::ProtectedOrRetained)
                        } else if stored_days >= minimum_days_spec(id) {
                            Decision::NoMatch
                        } else {
                            Decision::Eligible(Eligibility {
                                check_id: id,
                                subject: evidence.subject,
                                evidence_reference: evidence.evidence_reference,
                                period_day: deleted_at,
                                days_short: (minimum_days_spec(id) - stored_days) as i64,
                            })
                        }
                    }
                }
                _ => Decision::NotAssessed(DecisionReason::MissingObservation),
            }
        }
    }

    pub open spec fn before_minimum_spec(minimum_days: i64, stored_days: i64) -> bool {
        stored_days < minimum_days
    }

    pub open spec fn shortfall_days_spec(minimum_days: i64, stored_days: i64) -> int {
        minimum_days - stored_days
    }

    impl CheckId {
        pub exec fn minimum_days(self) -> (result: i64)
            ensures result == minimum_days_spec(self)
        {
            match self {
                CheckId::StandardIaEarlyDelete | CheckId::OneZoneIaEarlyDelete => 30,
                CheckId::GlacierInstantRetrievalEarlyDelete
                | CheckId::GlacierFlexibleRetrievalEarlyDelete => 90,
                CheckId::GlacierDeepArchiveEarlyDelete => 180,
            }
        }

        pub exec fn lookback_days(self) -> (result: i64)
            ensures result == 366
        {
            366
        }
    }

    impl StorageKind {
        pub exec fn check_id(self) -> (result: Option<CheckId>)
            ensures result == storage_check_id_spec(self)
        {
            match self {
                StorageKind::StandardIa => Some(CheckId::StandardIaEarlyDelete),
                StorageKind::OneZoneIa => Some(CheckId::OneZoneIaEarlyDelete),
                StorageKind::GlacierInstantRetrieval => Some(CheckId::GlacierInstantRetrievalEarlyDelete),
                StorageKind::GlacierFlexibleRetrieval => Some(CheckId::GlacierFlexibleRetrievalEarlyDelete),
                StorageKind::GlacierDeepArchive => Some(CheckId::GlacierDeepArchiveEarlyDelete),
                StorageKind::Other => None,
            }
        }

        pub exec fn matches_check(self, id: CheckId) -> (result: bool)
            ensures result == storage_matches_spec(self, id)
        {
            match (self, id) {
                (StorageKind::StandardIa, CheckId::StandardIaEarlyDelete)
                | (StorageKind::OneZoneIa, CheckId::OneZoneIaEarlyDelete)
                | (StorageKind::GlacierInstantRetrieval, CheckId::GlacierInstantRetrievalEarlyDelete)
                | (StorageKind::GlacierFlexibleRetrieval, CheckId::GlacierFlexibleRetrievalEarlyDelete)
                | (StorageKind::GlacierDeepArchive, CheckId::GlacierDeepArchiveEarlyDelete) => true,
                _ => false,
            }
        }
    }

    impl DeleteObservation {
        pub exec fn is_observed(self) -> (result: bool)
            ensures result == observation_present_spec(self)
        {
            match self {
                DeleteObservation::Observed => true,
                DeleteObservation::Missing | DeleteObservation::NotObserved => false,
            }
        }
    }

    pub exec fn before_minimum(minimum_days: i64, stored_days: i64) -> (result: bool)
        ensures result == before_minimum_spec(minimum_days, stored_days)
    {
        stored_days < minimum_days
    }

    pub exec fn shortfall_days(minimum_days: i64, stored_days: i64) -> (result: i64)
        requires 0 <= stored_days && stored_days < minimum_days
        ensures result == shortfall_days_spec(minimum_days, stored_days)
    {
        minimum_days - stored_days
    }

    pub exec fn classify<'a>(id: CheckId, evidence: DeleteEvidence<'a>) -> (result: Decision<'a>)
        ensures result == classify_spec(id, evidence)
    {
        if !evidence.storage_kind.matches_check(id) {
            return Decision::NoMatch;
        }
        if !evidence.dependency_scope_complete {
            return Decision::NotAssessed(DecisionReason::MissingDependencyScope);
        }
        match evidence.delete_observation {
            DeleteObservation::Missing => return Decision::NotAssessed(DecisionReason::MissingDeleteObservation),
            DeleteObservation::NotObserved => return Decision::NoMatch,
            DeleteObservation::Observed => {}
        }
        if text_is_empty_exec(evidence.subject) {
            return Decision::NotAssessed(DecisionReason::MissingSubject);
        }
        if text_is_empty_exec(evidence.evidence_reference) {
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
        if !before_minimum(id.minimum_days(), stored_days) {
            return Decision::NoMatch;
        }
        Decision::Eligible(Eligibility {
            check_id: id,
            subject: evidence.subject,
            evidence_reference: evidence.evidence_reference,
            period_day: deleted_at,
            days_short: shortfall_days(id.minimum_days(), stored_days),
        })
    }
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(minimum_days: i64, stored_days: i64) -> bool{v: v == (stored_days < minimum_days)}))]
pub fn before_minimum(minimum_days: i64, stored_days: i64) -> bool {
    stored_days < minimum_days
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(minimum_days: i64, stored_days: i64{0 <= stored_days && stored_days < minimum_days}) -> i64[minimum_days - stored_days]))]
pub fn shortfall_days(minimum_days: i64, stored_days: i64) -> i64 {
    #[cfg(flux)]
    {
        minimum_days - stored_days
    }
    #[cfg(not(flux))]
    {
        minimum_days.saturating_sub(stored_days)
    }
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(id: CheckId, evidence: DeleteEvidence) -> Decision))]
pub fn classify<'a>(id: CheckId, evidence: DeleteEvidence<'a>) -> Decision<'a> {
    if !evidence.storage_kind.matches_check(id) {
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
    if !before_minimum(id.minimum_days(), stored_days) {
        return Decision::NoMatch;
    }
    Decision::Eligible(Eligibility {
        check_id: id,
        subject: evidence.subject,
        evidence_reference: evidence.evidence_reference,
        period_day: deleted_at,
        days_short: shortfall_days(id.minimum_days(), stored_days),
    })
}
