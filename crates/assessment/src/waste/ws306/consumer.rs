use super::flux_core::{duplicate_replica_is_waste, expired_at_least_31_days};
use super::{CheckId, Classification, NotAssessedReason};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectVersionIdentity<'a> {
    pub bucket: &'a [u8],
    pub key: &'a [u8],
    pub version_id: &'a [u8],
}

impl ObjectVersionIdentity<'_> {
    fn is_complete(self) -> bool {
        !self.bucket.is_empty() && !self.key.is_empty() && !self.version_id.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DuplicateReplicaEvidence<'a> {
    pub first: Option<ObjectVersionIdentity<'a>>,
    pub second: Option<ObjectVersionIdentity<'a>>,
    pub first_recovery_domain: Option<&'a [u8]>,
    pub second_recovery_domain: Option<&'a [u8]>,
    pub owner_confirmed: Option<bool>,
    pub required_distinct_dr_region: Option<bool>,
    pub duplicate_gb_month: Option<u64>,
    pub inventory_complete: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsumerClosure {
    Incomplete,
    CompleteNoConsumers,
    CompleteWithConsumers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetentionStatus {
    Unknown,
    Active,
    Inactive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TemporaryExportEvidence<'a> {
    pub prefix: Option<&'a [u8]>,
    pub owner_confirmed: Option<bool>,
    pub expires_at_ms: Option<u64>,
    pub consumer_closure: ConsumerClosure,
    pub retention: RetentionStatus,
    pub observation_complete: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evidence<'a> {
    DuplicateReplica(DuplicateReplicaEvidence<'a>),
    TemporaryExport(TemporaryExportEvidence<'a>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EconomicEffect {
    Unpriced,
    HygieneOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub classification: Classification,
    pub economic_effect: EconomicEffect,
}

#[must_use]
pub fn assess(check: CheckId, evidence: Evidence<'_>, observed_at_ms: u64) -> Assessment {
    let (classification, economic_effect) = match (check, evidence) {
        (
            CheckId::DuplicateReplicaTierPremium,
            Evidence::DuplicateReplica(duplicate_replica_evidence),
        ) => assess_duplicate_replica(&duplicate_replica_evidence),
        (CheckId::TemporaryExportExpiry, Evidence::TemporaryExport(temporary_export_evidence)) => {
            assess_temporary_export(&temporary_export_evidence, observed_at_ms)
        }
        _ => (Classification::NotEligible, EconomicEffect::Unpriced),
    };
    Assessment {
        classification,
        economic_effect,
    }
}

fn assess_duplicate_replica(
    evidence: &DuplicateReplicaEvidence<'_>,
) -> (Classification, EconomicEffect) {
    if !evidence.inventory_complete {
        return not_assessed(
            NotAssessedReason::IncompleteEvidence,
            EconomicEffect::Unpriced,
        );
    }
    let (Some(first), Some(second)) = (evidence.first, evidence.second) else {
        return not_assessed(
            NotAssessedReason::MissingReplicaIdentity,
            EconomicEffect::Unpriced,
        );
    };
    if !first.is_complete() || !second.is_complete() {
        return not_assessed(
            NotAssessedReason::MissingReplicaIdentity,
            EconomicEffect::Unpriced,
        );
    }
    let (Some(first_domain), Some(second_domain)) = (
        evidence.first_recovery_domain,
        evidence.second_recovery_domain,
    ) else {
        return not_assessed(
            NotAssessedReason::MissingRecoveryDomain,
            EconomicEffect::Unpriced,
        );
    };
    if first_domain.is_empty() || second_domain.is_empty() {
        return not_assessed(
            NotAssessedReason::MissingRecoveryDomain,
            EconomicEffect::Unpriced,
        );
    }
    match evidence.owner_confirmed {
        Some(true) => {}
        Some(false) => return (Classification::NoFinding, EconomicEffect::Unpriced),
        None => {
            return not_assessed(
                NotAssessedReason::MissingOwnerConfirmation,
                EconomicEffect::Unpriced,
            );
        }
    }
    let Some(required_distinct_dr_region) = evidence.required_distinct_dr_region else {
        return not_assessed(
            NotAssessedReason::IncompleteEvidence,
            EconomicEffect::Unpriced,
        );
    };
    match duplicate_replica_is_waste(
        evidence.inventory_complete,
        Some(first == second),
        Some(first_domain == second_domain),
        evidence.owner_confirmed,
        Some(required_distinct_dr_region),
        evidence.duplicate_gb_month,
    ) {
        None if evidence.owner_confirmed.is_none() => not_assessed(
            NotAssessedReason::MissingOwnerConfirmation,
            EconomicEffect::Unpriced,
        ),
        None => not_assessed(
            NotAssessedReason::MissingDuplicateQuantity,
            EconomicEffect::Unpriced,
        ),
        Some(false) => (Classification::NoFinding, EconomicEffect::Unpriced),
        Some(true) => (Classification::Finding, EconomicEffect::Unpriced),
    }
}

fn assess_temporary_export(
    evidence: &TemporaryExportEvidence<'_>,
    observed_at_ms: u64,
) -> (Classification, EconomicEffect) {
    if !evidence.observation_complete {
        return not_assessed(
            NotAssessedReason::IncompleteEvidence,
            EconomicEffect::HygieneOnly,
        );
    }
    match evidence.owner_confirmed {
        Some(true) => {}
        Some(false) => return (Classification::NoFinding, EconomicEffect::HygieneOnly),
        None => {
            return not_assessed(
                NotAssessedReason::MissingOwnerConfirmation,
                EconomicEffect::HygieneOnly,
            );
        }
    }
    let Some(expires_at_ms) = evidence.expires_at_ms else {
        return not_assessed(
            NotAssessedReason::MissingExportExpiry,
            EconomicEffect::HygieneOnly,
        );
    };
    match evidence.consumer_closure {
        ConsumerClosure::Incomplete => {
            return not_assessed(
                NotAssessedReason::MissingConsumerClosure,
                EconomicEffect::HygieneOnly,
            );
        }
        ConsumerClosure::CompleteWithConsumers => {
            return (Classification::NoFinding, EconomicEffect::HygieneOnly);
        }
        ConsumerClosure::CompleteNoConsumers => {}
    }
    match evidence.retention {
        RetentionStatus::Unknown => {
            return not_assessed(
                NotAssessedReason::MissingRetentionStatus,
                EconomicEffect::HygieneOnly,
            );
        }
        RetentionStatus::Active => return (Classification::NoFinding, EconomicEffect::HygieneOnly),
        RetentionStatus::Inactive => {}
    }
    if expired_at_least_31_days(expires_at_ms, observed_at_ms) {
        (Classification::Finding, EconomicEffect::HygieneOnly)
    } else {
        (Classification::NoFinding, EconomicEffect::HygieneOnly)
    }
}

fn not_assessed(
    reason: NotAssessedReason,
    effect: EconomicEffect,
) -> (Classification, EconomicEffect) {
    (Classification::NotAssessed(reason), effect)
}
