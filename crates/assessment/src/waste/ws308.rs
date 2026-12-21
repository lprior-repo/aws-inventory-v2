//! ws308 — S3 early-deletion storage fees, as historical cost components.
//!
//! A hygiene signal is not a billing event: assessment requires a scoped,
//! evidenced deletion, a complete dependency view, and a resolved GB-month
//! rate. This module emits costs, never savings or cleanup guidance.

#[cfg(inventory_verus)]
mod verus;
#[cfg(inventory_verus)]
pub(crate) use verus::CoreResult;

use crate::prices::p01::{
    Currency, DecimalScaled, PriceDate, PriceError, PricedAmount, Rate, Unit, UsageQuantity,
    price_quantity,
};

/// Minimum storage durations documented for the S3 storage classes that incur
/// early-deletion charges (AWS S3 user guide, minimum storage duration).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CheckId {
    StandardIaEarlyDelete,
    OneZoneIaEarlyDelete,
    GlacierInstantRetrievalEarlyDelete,
    GlacierFlexibleRetrievalEarlyDelete,
    GlacierDeepArchiveEarlyDelete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub id: CheckId,
    pub eligible_kind: StorageKind,
    pub aws_source: &'static str,
    pub usage_unit: Unit,
    pub threshold_days: i64,
    pub lookback_days: i64,
    pub exclusions: &'static str,
    pub signal: &'static str,
    pub remediation: &'static str,
}

/// Stable policy table. The billing signal is an observed successful deletion
/// before the storage-class minimum duration, not a lifecycle/hygiene flag.
pub const POLICIES: [Policy; 5] = [
    Policy {
        id: CheckId::StandardIaEarlyDelete,
        eligible_kind: StorageKind::StandardIa,
        aws_source: "S3 Standard-IA",
        usage_unit: Unit::GBMonth,
        threshold_days: 30,
        lookback_days: 366,
        exclusions: "non-S3 objects; no observed delete; incomplete dependency scope",
        remediation: "no deletion guidance; review retention policy and evidence",
        signal: "observed successful delete before storage-class minimum duration",
    },
    Policy {
        id: CheckId::OneZoneIaEarlyDelete,
        eligible_kind: StorageKind::OneZoneIa,
        aws_source: "S3 One Zone-IA",
        usage_unit: Unit::GBMonth,
        threshold_days: 30,
        lookback_days: 366,
        exclusions: "non-S3 objects; no observed delete; incomplete dependency scope",
        remediation: "no deletion guidance; review retention policy and evidence",
        signal: "observed successful delete before storage-class minimum duration",
    },
    Policy {
        id: CheckId::GlacierInstantRetrievalEarlyDelete,
        eligible_kind: StorageKind::GlacierInstantRetrieval,
        aws_source: "S3 Glacier Instant Retrieval",
        usage_unit: Unit::GBMonth,
        threshold_days: 90,
        lookback_days: 366,
        exclusions: "non-S3 objects; no observed delete; incomplete dependency scope",
        remediation: "no deletion guidance; review retention policy and evidence",
        signal: "observed successful delete before storage-class minimum duration",
    },
    Policy {
        id: CheckId::GlacierFlexibleRetrievalEarlyDelete,
        eligible_kind: StorageKind::GlacierFlexibleRetrieval,
        aws_source: "S3 Glacier Flexible Retrieval",
        usage_unit: Unit::GBMonth,
        threshold_days: 90,
        lookback_days: 366,
        exclusions: "non-S3 objects; no observed delete; incomplete dependency scope",
        remediation: "no deletion guidance; review retention policy and evidence",
        signal: "observed successful delete before storage-class minimum duration",
    },
    Policy {
        id: CheckId::GlacierDeepArchiveEarlyDelete,
        eligible_kind: StorageKind::GlacierDeepArchive,
        aws_source: "S3 Glacier Deep Archive",
        usage_unit: Unit::GBMonth,
        threshold_days: 180,
        lookback_days: 366,
        exclusions: "non-S3 objects; no observed delete; incomplete dependency scope",
        remediation: "no deletion guidance; review retention policy and evidence",
        signal: "observed successful delete before storage-class minimum duration",
    },
];

impl CheckId {
    pub const ALL: [Self; 5] = [
        Self::StandardIaEarlyDelete,
        Self::OneZoneIaEarlyDelete,
        Self::GlacierInstantRetrievalEarlyDelete,
        Self::GlacierFlexibleRetrievalEarlyDelete,
        Self::GlacierDeepArchiveEarlyDelete,
    ];

    pub const fn policy(self) -> &'static Policy {
        match self {
            Self::StandardIaEarlyDelete => &POLICIES[0],
            Self::OneZoneIaEarlyDelete => &POLICIES[1],
            Self::GlacierInstantRetrievalEarlyDelete => &POLICIES[2],
            Self::GlacierFlexibleRetrievalEarlyDelete => &POLICIES[3],
            Self::GlacierDeepArchiveEarlyDelete => &POLICIES[4],
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::StandardIaEarlyDelete => "ws308.s3_standard_ia_early_delete",
            Self::OneZoneIaEarlyDelete => "ws308.s3_one_zone_ia_early_delete",
            Self::GlacierInstantRetrievalEarlyDelete => "ws308.s3_glacier_instant_early_delete",
            Self::GlacierFlexibleRetrievalEarlyDelete => "ws308.s3_glacier_flexible_early_delete",
            Self::GlacierDeepArchiveEarlyDelete => "ws308.s3_glacier_deep_archive_early_delete",
        }
    }

    pub const fn minimum_days(self) -> i64 {
        self.policy().threshold_days
    }
}

/// AWS storage kind is explicit so an evidence record cannot be reused for a
/// different storage-class policy.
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
    const fn check_id(self) -> Option<CheckId> {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeleteObservation {
    Missing,
    Observed,
    NotObserved,
}

/// One observed S3 delete with exact subject identity and dependency coverage.
/// `*_day` values are UTC days on one consistently defined epoch-day scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeleteEvidence<'a> {
    pub subject: &'a str,
    /// Stable source event/evidence reference; never synthesized by assessment.
    pub evidence_reference: &'a str,
    pub storage_kind: StorageKind,
    pub object_size_bytes: u64,
    pub stored_from_day: Option<i64>,
    pub deleted_at_day: Option<i64>,
    /// Start of the requested assessment lookback, same epoch-day basis.
    pub lookback_start_day: Option<i64>,
    /// False if inventory/versioning/replication or other dependent scope is incomplete.
    pub dependency_scope_complete: bool,
    /// Distinguishes absent evidence from an observed absence of deletion.
    pub delete_observation: DeleteObservation,
    /// Object Lock, legal hold, or retention policy blocks discretionary cleanup.
    pub protected_or_retained: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ObservationIntervalError {
    Missing,
    Invalid,
    OutsideLookback,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ObservationInterval {
    pub deleted_at: i64,
    pub days_short: i64,
}

/// Derive the observation period and remaining minimum duration from evidence.
/// Both native assessment and the Verus exec witness use this same checked path.
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) fn observation_interval<'a>(
    id: CheckId,
    evidence: DeleteEvidence<'a>,
) -> Result<ObservationInterval, ObservationIntervalError> {
    let (Some(stored_from), Some(deleted_at), Some(lookback_start)) = (
        evidence.stored_from_day,
        evidence.deleted_at_day,
        evidence.lookback_start_day,
    ) else {
        return Err(ObservationIntervalError::Missing);
    };
    let Some(lookback_days) = deleted_at.checked_sub(lookback_start) else {
        return Err(ObservationIntervalError::Invalid);
    };
    if lookback_days < 0 || lookback_days > id.policy().lookback_days {
        return Err(ObservationIntervalError::OutsideLookback);
    }
    let Some(stored_days) = deleted_at.checked_sub(stored_from) else {
        return Err(ObservationIntervalError::Invalid);
    };
    if stored_days < 0 {
        return Err(ObservationIntervalError::Invalid);
    }
    let days_short = if stored_days >= id.minimum_days() {
        0
    } else {
        id.minimum_days() - stored_days
    };
    Ok(ObservationInterval {
        deleted_at,
        days_short,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingSubject,
    MissingEvidenceReference,
    MissingObservation,
    MissingDeleteObservation,
    InvalidObservationInterval,
    OutsideLookback,
    MissingDependencyScope,
    ProtectedOrRetained,
    DuplicateEvidence,
    MissingRate,
    RateMismatch,
    InexactUsageQuantity,
    Price(PriceError),
}

/// Priced early-deletion cost, kept separate from all savings representations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CostComponent<'a> {
    pub check_id: CheckId,
    pub subject: &'a str,
    pub evidence: DeleteEvidence<'a>,
    pub assessment_period_day: i64,
    pub days_short: u32,
    pub quantity: UsageQuantity,
    pub amount: PricedAmount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Assessment<'a> {
    Cost(CostComponent<'a>),
    NoMatch,
    NotAssessed(NotAssessedReason),
}

pub const MAX_DELETE_EVIDENCE: usize = 4_096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatchItem<'a> {
    pub check_id: Option<CheckId>,
    pub result: Assessment<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchError {
    TooManyEvidence,
    AllocationFailed,
}

/// Assess bounded observed deletions as a complete result set. Duplicate subject
/// plus policy-ID evidence invalidates that one result instead of double counting.
pub fn assess_batch<'a>(
    evidence: &[DeleteEvidence<'a>],
    rates: [Option<Rate>; 5],
    currency: Currency,
) -> Result<Vec<BatchItem<'a>>, BatchError> {
    use std::collections::HashMap;

    if evidence.len() > MAX_DELETE_EVIDENCE {
        return Err(BatchError::TooManyEvidence);
    }
    let mut items = Vec::new();
    items
        .try_reserve_exact(evidence.len())
        .map_err(|_| BatchError::AllocationFailed)?;
    let mut seen = HashMap::<(&str, CheckId), usize>::new();
    seen.try_reserve(evidence.len())
        .map_err(|_| BatchError::AllocationFailed)?;
    for observed in evidence {
        let Some(id) = observed.storage_kind.check_id() else {
            continue;
        };
        let key = (observed.subject, id);
        if !observed.subject.is_empty() {
            if let Some(position) = seen.get(&key).copied() {
                items[position].result =
                    Assessment::NotAssessed(NotAssessedReason::DuplicateEvidence);
                continue;
            }
        }
        let position = items.len();
        items.push(BatchItem {
            check_id: Some(id),
            result: assess(id, *observed, rates[policy_index(id)], currency),
        });
        if !observed.subject.is_empty() {
            seen.insert(key, position);
        }
    }
    Ok(items)
}

const fn policy_index(id: CheckId) -> usize {
    match id {
        CheckId::StandardIaEarlyDelete => 0,
        CheckId::OneZoneIaEarlyDelete => 1,
        CheckId::GlacierInstantRetrievalEarlyDelete => 2,
        CheckId::GlacierFlexibleRetrievalEarlyDelete => 3,
        CheckId::GlacierDeepArchiveEarlyDelete => 4,
    }
}

/// Assess exactly one stable policy ID. The cost is remaining minimum-duration
/// storage at the resolved GB-month rate; all missing/ambiguous evidence stays unknown.
pub fn assess<'a>(
    id: CheckId,
    evidence: DeleteEvidence<'a>,
    rate: Option<Rate>,
    currency: Currency,
) -> Assessment<'a> {
    if evidence.storage_kind.check_id() != Some(id) {
        return Assessment::NoMatch;
    }
    if !evidence.dependency_scope_complete {
        return Assessment::NotAssessed(NotAssessedReason::MissingDependencyScope);
    }
    match evidence.delete_observation {
        DeleteObservation::Missing => {
            return Assessment::NotAssessed(NotAssessedReason::MissingDeleteObservation);
        }
        DeleteObservation::NotObserved => return Assessment::NoMatch,
        DeleteObservation::Observed => {}
    }
    if evidence.subject.is_empty() {
        return Assessment::NotAssessed(NotAssessedReason::MissingSubject);
    }
    if evidence.evidence_reference.is_empty() {
        return Assessment::NotAssessed(NotAssessedReason::MissingEvidenceReference);
    }
    let interval = match observation_interval(id, evidence) {
        Ok(interval) => interval,
        Err(ObservationIntervalError::Missing) => {
            return Assessment::NotAssessed(NotAssessedReason::MissingObservation);
        }
        Err(ObservationIntervalError::Invalid) => {
            return Assessment::NotAssessed(NotAssessedReason::InvalidObservationInterval);
        }
        Err(ObservationIntervalError::OutsideLookback) => {
            return Assessment::NotAssessed(NotAssessedReason::OutsideLookback);
        }
    };
    let deleted_at = interval.deleted_at;
    let days_short = interval.days_short;
    if evidence.protected_or_retained {
        return Assessment::NotAssessed(NotAssessedReason::ProtectedOrRetained);
    }
    if days_short == 0 {
        return Assessment::NoMatch;
    }
    let Some(rate) = rate else {
        return Assessment::NotAssessed(NotAssessedReason::MissingRate);
    };
    if rate.unit() != Unit::GBMonth || rate.amount().currency() != currency {
        return Assessment::NotAssessed(NotAssessedReason::RateMismatch);
    }
    let denominator = (1_u128 << 30) * 30;
    let numerator = u128::from(evidence.object_size_bytes)
        .checked_mul(u128::from(days_short))
        .and_then(|value| value.checked_mul(10_u128.pow(10)));
    let Some(numerator) = numerator else {
        return Assessment::NotAssessed(NotAssessedReason::InexactUsageQuantity);
    };
    if numerator % denominator != 0 {
        return Assessment::NotAssessed(NotAssessedReason::InexactUsageQuantity);
    }
    let quantity_scaled = numerator / denominator;
    let Ok(quantity_scaled) = i128::try_from(quantity_scaled) else {
        return Assessment::NotAssessed(NotAssessedReason::InexactUsageQuantity);
    };
    let quantity =
        match UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(quantity_scaled)) {
            Ok(quantity) => quantity,
            Err(error) => return Assessment::NotAssessed(NotAssessedReason::Price(error)),
        };
    match price_quantity(rate, quantity) {
        Ok(amount) => Assessment::Cost(CostComponent {
            check_id: id,
            subject: evidence.subject,
            evidence,
            assessment_period_day: deleted_at,
            days_short: match u32::try_from(days_short) {
                Ok(days) => days,
                Err(_) => return Assessment::NotAssessed(NotAssessedReason::InexactUsageQuantity),
            },
            quantity,
            amount,
        }),
        Err(error) => Assessment::NotAssessed(NotAssessedReason::Price(error)),
    }
}

#[cfg(kani)]
mod kani_proofs;

#[cfg(inventory_verus)]
use crate::prices::p01::decision::checked_price_amount;

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) fn verus_assess(
    id: CheckId,
    evidence: DeleteEvidence<'static>,
    rate_available: bool,
    quantity_priceable: bool,
) -> verus::CoreResult {
    let kind_matches = evidence.storage_kind.check_id() == Some(id);
    let has_subject = !evidence.subject.is_empty();
    let has_evidence = !evidence.evidence_reference.is_empty();
    let (period, days_short, interval_valid, lookback_valid) =
        match observation_interval(id, evidence) {
            Ok(interval) => (interval.deleted_at, interval.days_short, true, true),
            Err(ObservationIntervalError::Missing) => {
                (evidence.deleted_at_day.unwrap_or(0), 0, false, false)
            }
            Err(ObservationIntervalError::Invalid) => {
                (evidence.deleted_at_day.unwrap_or(0), 0, false, true)
            }
            Err(ObservationIntervalError::OutsideLookback) => {
                (evidence.deleted_at_day.unwrap_or(0), 0, true, false)
            }
        };
    verus::assess_core(
        id,
        kind_matches,
        evidence.subject,
        evidence.evidence_reference,
        period,
        days_short,
        evidence.dependency_scope_complete,
        evidence.delete_observation,
        has_subject,
        has_evidence,
        interval_valid,
        lookback_valid,
        evidence.protected_or_retained,
        rate_available,
        quantity_priceable,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn currency() -> Currency {
        Currency::parse("USD").unwrap()
    }

    fn rate() -> Rate {
        Rate::new(
            crate::prices::p01::Money::new(100, currency()),
            Unit::GBMonth,
            PriceDate::new(2026, 1, 1).unwrap(),
        )
    }

    fn evidence(kind: StorageKind) -> DeleteEvidence<'static> {
        DeleteEvidence {
            subject: "bucket-a/key-1/version-7",
            evidence_reference: "s3-event-17",
            storage_kind: kind,
            object_size_bytes: 3_u64 << 30,
            stored_from_day: Some(10),
            deleted_at_day: Some(20),
            lookback_start_day: Some(0),
            dependency_scope_complete: true,
            delete_observation: DeleteObservation::Observed,
            protected_or_retained: false,
        }
    }

    #[test]
    fn each_policy_id_matches_only_its_own_deployed_kind() {
        for id in CheckId::ALL {
            let kind = match id {
                CheckId::StandardIaEarlyDelete => StorageKind::StandardIa,
                CheckId::OneZoneIaEarlyDelete => StorageKind::OneZoneIa,
                CheckId::GlacierInstantRetrievalEarlyDelete => StorageKind::GlacierInstantRetrieval,
                CheckId::GlacierFlexibleRetrievalEarlyDelete => {
                    StorageKind::GlacierFlexibleRetrieval
                }
                CheckId::GlacierDeepArchiveEarlyDelete => StorageKind::GlacierDeepArchive,
            };
            assert!(matches!(
                assess(id, evidence(kind), Some(rate()), currency()),
                Assessment::Cost(CostComponent {
                    check_id, subject: "bucket-a/key-1/version-7", assessment_period_day: 20,
                    evidence: DeleteEvidence { evidence_reference: "s3-event-17", .. }, ..
                }) if check_id == id
            ));
            for other in CheckId::ALL {
                if other != id {
                    assert_eq!(
                        assess(other, evidence(kind), Some(rate()), currency()),
                        Assessment::NoMatch
                    );
                }
            }
        }
    }

    #[test]
    fn each_table_policy_has_expected_minimum_and_reporting_metadata() {
        for policy in POLICIES {
            assert_eq!(policy.id.policy(), &policy);
            assert_eq!(policy.eligible_kind.check_id(), Some(policy.id));
            assert_eq!(policy.usage_unit, Unit::GBMonth);
            assert_eq!(policy.lookback_days, 366);
            assert!(!policy.remediation.contains("delete"));
        }
        assert_eq!(
            CheckId::ALL.map(CheckId::minimum_days),
            [30, 30, 90, 90, 180]
        );
    }

    fn threshold_one_shorter_than_minimum_period() {
        let mut item = evidence(StorageKind::StandardIa);
        item.deleted_at_day = Some(11);
        assert!(matches!(
            assess(
                CheckId::StandardIaEarlyDelete,
                item,
                Some(rate()),
                currency()
            ),
            Assessment::Cost(CostComponent { days_short: 29, .. })
        ));
    }

    #[test]
    fn boundary_is_exact_and_long_enough_storage_does_not_match() {
        let mut item = evidence(StorageKind::StandardIa);
        item.deleted_at_day = Some(40);
        assert_eq!(
            assess(
                CheckId::StandardIaEarlyDelete,
                item,
                Some(rate()),
                currency()
            ),
            Assessment::NoMatch
        );
        item.deleted_at_day = Some(39);
        assert!(matches!(
            assess(
                CheckId::StandardIaEarlyDelete,
                item,
                Some(rate()),
                currency()
            ),
            Assessment::Cost(CostComponent { days_short: 1, .. })
        ));
    }

    #[test]
    fn lookback_and_evidence_identity_are_required() {
        let id = CheckId::StandardIaEarlyDelete;
        let mut item = evidence(StorageKind::StandardIa);
        item.evidence_reference = "";
        assert_eq!(
            assess(id, item, Some(rate()), currency()),
            Assessment::NotAssessed(NotAssessedReason::MissingEvidenceReference)
        );
        item = evidence(StorageKind::StandardIa);
        item.lookback_start_day = None;
        assert_eq!(
            assess(id, item, Some(rate()), currency()),
            Assessment::NotAssessed(NotAssessedReason::MissingObservation)
        );
        item = evidence(StorageKind::StandardIa);
        item.lookback_start_day = Some(-400);
        assert_eq!(
            assess(id, item, Some(rate()), currency()),
            Assessment::NotAssessed(NotAssessedReason::OutsideLookback)
        );
    }

    #[test]
    fn missing_scope_observation_or_rate_is_unknown_not_a_cost() {
        let id = CheckId::StandardIaEarlyDelete;
        let mut item = evidence(StorageKind::StandardIa);
        item.dependency_scope_complete = false;
        assert_eq!(
            assess(id, item, Some(rate()), currency()),
            Assessment::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        item = evidence(StorageKind::StandardIa);
        item.stored_from_day = None;
        assert_eq!(
            assess(id, item, Some(rate()), currency()),
            Assessment::NotAssessed(NotAssessedReason::MissingObservation)
        );
        item = evidence(StorageKind::StandardIa);
        assert_eq!(
            assess(id, item, None, currency()),
            Assessment::NotAssessed(NotAssessedReason::MissingRate)
        );
    }

    #[test]
    fn protected_objects_do_not_receive_cleanup_guidance() {
        let mut item = evidence(StorageKind::StandardIa);
        item.protected_or_retained = true;
        assert_eq!(
            assess(
                CheckId::StandardIaEarlyDelete,
                item,
                Some(rate()),
                currency()
            ),
            Assessment::NotAssessed(NotAssessedReason::ProtectedOrRetained)
        );
    }

    #[test]
    fn duplicate_evidence_is_not_double_counted_and_result_is_subject_bound() {
        let item = evidence(StorageKind::StandardIa);
        let items = assess_batch(&[item, item], [Some(rate()); 5], currency()).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].check_id, Some(CheckId::StandardIaEarlyDelete));
        assert_eq!(
            items[0].result,
            Assessment::NotAssessed(NotAssessedReason::DuplicateEvidence)
        );
        let one = assess_batch(&[item], [Some(rate()); 5], currency()).unwrap();
        assert!(matches!(
            one[0].result,
            Assessment::Cost(CostComponent {
                subject: "bucket-a/key-1/version-7",
                ..
            })
        ));
    }

    #[test]
    fn active_counterexample_and_invalid_interval_do_not_match() {
        let mut item = evidence(StorageKind::StandardIa);
        item.delete_observation = DeleteObservation::NotObserved;
        assert_eq!(
            assess(
                CheckId::StandardIaEarlyDelete,
                item,
                Some(rate()),
                currency()
            ),
            Assessment::NoMatch
        );
        item.delete_observation = DeleteObservation::Missing;
        assert_eq!(
            assess(
                CheckId::StandardIaEarlyDelete,
                item,
                Some(rate()),
                currency()
            ),
            Assessment::NotAssessed(NotAssessedReason::MissingDeleteObservation)
        );
        item.delete_observation = DeleteObservation::Observed;
        item.stored_from_day = Some(30);
        assert_eq!(
            assess(
                CheckId::StandardIaEarlyDelete,
                item,
                Some(rate()),
                currency()
            ),
            Assessment::NotAssessed(NotAssessedReason::InvalidObservationInterval)
        );
    }
}
