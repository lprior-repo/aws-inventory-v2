//! ws308 — S3 early-deletion storage fees, as historical cost components.
//!
//! A hygiene signal is not a billing event: assessment requires a scoped,
//! evidenced deletion, a complete dependency view, and a resolved GB-month
//! rate. This module emits costs, never savings or cleanup guidance.

#[path = "ws308/core.rs"]
mod core;
pub use core::{
    CheckId, Decision, DecisionReason, DeleteEvidence, DeleteObservation, Eligibility, StorageKind,
    classify,
};

#[cfg(not(inventory_verus))]
use crate::prices::p01::{
    Currency, DecimalScaled, PriceDate, PriceError, PricedAmount, Rate, Unit, UsageQuantity,
    price_quantity,
};

/// Minimum storage durations documented for the S3 storage classes that incur
/// early-deletion charges (AWS S3 user guide, minimum storage duration).
#[cfg(not(inventory_verus))]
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
#[cfg(not(inventory_verus))]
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

#[cfg(not(inventory_verus))]
impl CheckId {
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
}

#[cfg(not(inventory_verus))]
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
    StaleRate,
    InexactUsageQuantity,
    Price(PriceError),
}

/// A rate selected for the exact S3 storage class and deletion date.
/// Fields are private so callers cannot relabel arbitrary rates as S3 prices.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StorageRate {
    check_id: CheckId,
    period_day: i64,
    rate: Rate,
}

#[cfg(not(inventory_verus))]
/// Resolve an AWS S3 Storage offer rate effective on the observed deletion date.
/// Ambiguous, missing, wrongly-classified, or unrepresentable rates remain unpriced.
pub fn resolve_storage_rate(
    index: &crate::prices::p02::PriceIndex,
    id: CheckId,
    period_day: i64,
) -> Option<StorageRate> {
    let julian_day = period_day.checked_add(2_440_588)?;
    let julian_day = i32::try_from(julian_day).ok()?;
    let date = time::Date::from_julian_day(julian_day).ok()?;
    let price_date = PriceDate::new(
        u16::try_from(date.year()).ok()?,
        u8::from(date.month()),
        u8::try_from(date.day()).ok()?,
    )
    .ok()?;
    let expected = match id {
        CheckId::StandardIaEarlyDelete => "Infrequent Access",
        CheckId::OneZoneIaEarlyDelete => "One Zone - Infrequent Access",
        CheckId::GlacierInstantRetrievalEarlyDelete => "Glacier Instant Retrieval",
        CheckId::GlacierFlexibleRetrievalEarlyDelete => "Glacier Flexible Retrieval",
        CheckId::GlacierDeepArchiveEarlyDelete => "Glacier Deep Archive",
    };
    let mut selected = None;
    for offer in index.products() {
        let dimensions = offer.dimensions();
        if !dimensions
            .iter()
            .any(|(key, value)| key == "servicecode" && value == "AmazonS3")
            || offer.product_family() != Some("Storage")
        {
            continue;
        }
        let mut classes = dimensions.iter().filter(|(key, _)| key == "storageClass");
        let Some((_, class)) = classes.next() else {
            continue;
        };
        if classes.next().is_some() {
            return None;
        }
        if class != expected {
            continue;
        }
        let mut locations = dimensions.iter().filter(|(key, _)| key == "location");
        let Some((_, location)) = locations.next() else {
            return None;
        };
        if locations.next().is_some() {
            return None;
        }
        for (position, indexed) in offer.rate_positions_at(price_date) {
            let metadata = offer.rate_metadata(position)?;
            let term_attributes = metadata.term_attributes();
            let mut term_classes = term_attributes
                .iter()
                .filter(|(key, _)| key == "storageClass");
            let term_class = term_classes.next().map(|(_, value)| value);
            let mut term_locations = term_attributes.iter().filter(|(key, _)| key == "location");
            let term_location = term_locations.next().map(|(_, value)| value);
            if term_classes.next().is_some()
                || term_locations.next().is_some()
                || term_class.is_some_and(|value| value != class)
                || term_location.is_some_and(|value| value != location)
                || term_class.is_some() != term_location.is_some()
            {
                return None;
            }
            let Some(rate) = indexed.as_rate() else {
                continue;
            };
            if indexed.term_type() != "OnDemand" || rate.unit() != Unit::GBMonth {
                continue;
            }
            if selected.replace(rate).is_some() {
                return None;
            }
        }
    }
    Some(StorageRate {
        check_id: id,
        period_day,
        rate: selected?,
    })
}

/// Priced early-deletion cost, kept separate from all savings representations.
#[cfg(not(inventory_verus))]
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

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Assessment<'a> {
    Cost(CostComponent<'a>),
    NoMatch,
    NotAssessed(NotAssessedReason),
}

#[cfg(not(inventory_verus))]
pub const MAX_DELETE_EVIDENCE: usize = 4_096;

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatchItem<'a> {
    pub check_id: Option<CheckId>,
    pub result: Assessment<'a>,
}

/// A policy-bound report outcome retaining the original subject and evidence reference.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReportItem<'a> {
    policy: &'static Policy,
    check_id: CheckId,
    subject: &'a str,
    evidence_reference: &'a str,
    assessment_period_day: Option<i64>,
    result: Assessment<'a>,
}

#[cfg(not(inventory_verus))]
impl<'a> ReportItem<'a> {
    pub const fn policy(&self) -> &'static Policy {
        self.policy
    }

    pub const fn check_id(&self) -> CheckId {
        self.check_id
    }

    pub const fn subject(&self) -> &'a str {
        self.subject
    }

    pub const fn evidence_reference(&self) -> &'a str {
        self.evidence_reference
    }

    pub const fn assessment_period_day(&self) -> Option<i64> {
        self.assessment_period_day
    }

    pub const fn result(&self) -> Assessment<'a> {
        self.result
    }

    pub const fn binds_result(&self) -> bool {
        match self.result {
            Assessment::Cost(cost) => {
                cost.check_id == self.check_id
                    && cost.subject == self.subject
                    && cost.evidence.evidence_reference == self.evidence_reference
                    && self.assessment_period_day == Some(cost.assessment_period_day)
                    && self.policy.id == self.check_id
            }
            Assessment::NoMatch | Assessment::NotAssessed(_) => self.policy.id == self.check_id,
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchError {
    TooManyEvidence,
    AllocationFailed,
}

/// Assess bounded observed deletions as a complete result set. Duplicate subject
/// plus policy-ID evidence invalidates that one result instead of double counting.
#[cfg(not(inventory_verus))]
pub fn assess_batch<'a>(
    evidence: &[DeleteEvidence<'a>],
    rates: [Option<StorageRate>; 5],
    currency: Currency,
) -> Result<Vec<BatchItem<'a>>, BatchError> {
    use std::collections::HashMap;

    if evidence.len() > MAX_DELETE_EVIDENCE {
        return Err(BatchError::TooManyEvidence);
    }
    let mut items: Vec<BatchItem<'a>> = Vec::new();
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

/// Assess observed deletions against actual indexed S3 rates and bind each
/// public result to its stable policy for report consumers.
#[cfg(not(inventory_verus))]
pub fn assess_report<'a>(
    evidence: &[DeleteEvidence<'a>],
    index: &crate::prices::p02::PriceIndex,
    period_day: i64,
    currency: Currency,
) -> Result<Vec<ReportItem<'a>>, BatchError> {
    let rates = CheckId::ALL.map(|id| resolve_storage_rate(index, id, period_day));
    let items = assess_batch(evidence, rates, currency)?;
    let mut report = Vec::new();
    report
        .try_reserve_exact(items.len())
        .map_err(|_| BatchError::AllocationFailed)?;
    use std::collections::HashSet;

    let mut seen = HashSet::<(&str, CheckId)>::new();
    seen.try_reserve(evidence.len())
        .map_err(|_| BatchError::AllocationFailed)?;
    let mut outcomes = items.into_iter();
    for observed in evidence {
        let Some(check_id) = observed.storage_kind.check_id() else {
            continue;
        };
        if !observed.subject.is_empty() && !seen.insert((observed.subject, check_id)) {
            continue;
        }
        if let Some(item) = outcomes.next() {
            report.push(ReportItem {
                policy: check_id.policy(),
                check_id,
                subject: observed.subject,
                evidence_reference: observed.evidence_reference,
                assessment_period_day: observed.deleted_at_day,
                result: item.result,
            });
        }
    }
    Ok(report)
}

#[cfg(not(inventory_verus))]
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
#[cfg(not(inventory_verus))]
pub fn assess<'a>(
    id: CheckId,
    evidence: DeleteEvidence<'a>,
    rate: Option<StorageRate>,
    currency: Currency,
) -> Assessment<'a> {
    let eligibility = match core::classify(id, evidence) {
        Decision::NoMatch => return Assessment::NoMatch,
        Decision::NotAssessed(reason) => {
            return Assessment::NotAssessed(match reason {
                DecisionReason::MissingDependencyScope => NotAssessedReason::MissingDependencyScope,
                DecisionReason::MissingDeleteObservation => {
                    NotAssessedReason::MissingDeleteObservation
                }
                DecisionReason::MissingSubject => NotAssessedReason::MissingSubject,
                DecisionReason::MissingEvidenceReference => {
                    NotAssessedReason::MissingEvidenceReference
                }
                DecisionReason::MissingObservation => NotAssessedReason::MissingObservation,
                DecisionReason::InvalidObservationInterval => {
                    NotAssessedReason::InvalidObservationInterval
                }
                DecisionReason::OutsideLookback => NotAssessedReason::OutsideLookback,
                DecisionReason::ProtectedOrRetained => NotAssessedReason::ProtectedOrRetained,
            });
        }
        Decision::Eligible(eligibility) => eligibility,
    };
    let deleted_at = eligibility.period_day;
    let days_short = eligibility.days_short;
    let Some(rate) = rate else {
        return Assessment::NotAssessed(NotAssessedReason::MissingRate);
    };
    if rate.check_id != id {
        return Assessment::NotAssessed(NotAssessedReason::RateMismatch);
    }
    if rate.period_day != deleted_at {
        return Assessment::NotAssessed(NotAssessedReason::StaleRate);
    }
    let rate = rate.rate;
    if rate.unit() != Unit::GBMonth || rate.amount().currency() != currency {
        return Assessment::NotAssessed(NotAssessedReason::RateMismatch);
    }
    let denominator = (1_u128 << 30) * 30;
    let Ok(days_short_u128) = u128::try_from(days_short) else {
        return Assessment::NotAssessed(NotAssessedReason::InexactUsageQuantity);
    };
    let numerator = u128::from(evidence.object_size_bytes)
        .checked_mul(days_short_u128)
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

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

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

    fn indexed_s3_prices() -> crate::prices::p02::PriceIndex {
        use crate::prices::p02::ingest_offer_file;
        use inventory_core::inventory::Region;
        use inventory_fleet_core::Partition;

        let classes = [
            ("STANDARD", "Infrequent Access"),
            ("ONEZONE", "One Zone - Infrequent Access"),
            ("INSTANT", "Glacier Instant Retrieval"),
            ("FLEXIBLE", "Glacier Flexible Retrieval"),
            ("DEEP", "Glacier Deep Archive"),
        ];
        let mut products = serde_json::Map::new();
        let mut sku_terms = serde_json::Map::new();
        for (suffix, class) in classes {
            let sku = format!("AmazonS3-{suffix}");
            let rate_code = format!("{sku}.OD.gb");
            let term_code = format!("{sku}.OD");
            products.insert(
                sku.clone(),
                serde_json::json!({
                    "sku": sku,
                    "productFamily": "Storage",
                    "attributes": {
                        "regionCode": "us-east-1",
                        "servicecode": "AmazonS3",
                        "location": "US East (N. Virginia)",
                        "storageClass": class
                    }
                }),
            );
            sku_terms.insert(
                sku.clone(),
                serde_json::json!({
                    (term_code): {
                        "sku": sku,
                        "offerTermCode": "OD",
                        "effectiveDate": "1970-01-01",
                        "termAttributes": {
                            "storageClass": class,
                            "location": "US East (N. Virginia)"
                        },
                        "priceDimensions": {
                            (rate_code): {
                                "rateCode": rate_code,
                                "description": "Storage",
                                "unit": "GB-Mo",
                                "beginRange": "0",
                                "endRange": "Inf",
                                "appliesTo": [],
                                "pricePerUnit": {"USD": "0.00000001"}
                            }
                        }
                    }
                }),
            );
        }
        let source = serde_json::to_vec(&serde_json::json!({
            "formatVersion": "v1.0",
            "publicationDate": "1970-02-01T00:00:00Z",
            "products": products,
            "terms": {"OnDemand": sku_terms}
        }))
        .expect("fixed price fixture serializes");
        ingest_offer_file(
            Partition::Aws,
            Region::parse("us-east-1").expect("fixed fixture region is valid"),
            &source,
        )
        .expect("fixed price fixture indexes")
    }

        use crate::prices::p02::ingest_offer_file;
        use inventory_core::inventory::Region;
        use inventory_fleet_core::Partition;

        let classes = [
            ("STANDARD", "Infrequent Access"),
            ("ONEZONE", "One Zone - Infrequent Access"),
            ("INSTANT", "Glacier Instant Retrieval"),
            ("FLEXIBLE", "Glacier Flexible Retrieval"),
            ("DEEP", "Glacier Deep Archive"),
        ];
        let mut products = serde_json::Map::new();
        let mut sku_terms = serde_json::Map::new();
        for (suffix, class) in classes {
            let sku = format!("AmazonS3-{suffix}");
            let rate_code = format!("{sku}.OD.gb");
            let term_code = format!("{sku}.OD");
            products.insert(
                sku.clone(),
                serde_json::json!({
                    "sku": sku,
                    "productFamily": "Storage",
                    "attributes": {
                        "regionCode": "us-east-1",
                        "servicecode": "AmazonS3",
                        "location": "US East (N. Virginia)",
                        "storageClass": class
                    }
                }),
            );
            sku_terms.insert(
                sku.clone(),
                serde_json::json!({
                    (term_code): {
                        "sku": sku,
                        "offerTermCode": "OD",
                        "effectiveDate": "1970-01-01",
                        "termAttributes": {
                            "storageClass": class,
                            "location": "US East (N. Virginia)"
                        },
                        "priceDimensions": {
                            (rate_code): {
                                "rateCode": rate_code,
                                "description": "Storage",
                                "unit": "GB-Mo",
                                "beginRange": "0",
                                "endRange": "Inf",
                                "appliesTo": [],
                                "pricePerUnit": {"USD": "0.00000001"}
                            }
                        }
                    }
                }),
            );
        }
        let source = serde_json::to_vec(&serde_json::json!({
            "formatVersion": "v1.0",
            "publicationDate": "1970-02-01T00:00:00Z",
            "products": products,
            "terms": {"OnDemand": sku_terms}
        }))
        .expect("fixed price fixture serializes");
        ingest_offer_file(
            Partition::Aws,
            Region::parse("us-east-1").expect("fixed fixture region is valid"),
            &source,
        )
        .expect("fixed price fixture indexes")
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
                classify(id, evidence(kind)),
                Decision::Eligible(Eligibility { check_id, subject: "bucket-a/key-1/version-7",
                    evidence_reference: "s3-event-17", period_day: 20, days_short: expected })
                    if check_id == id && expected == id.minimum_days() - 10
            ));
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

    #[test]
    fn stale_period_rate_is_rejected_even_when_check_id_matches() {
        let valid = evidence(StorageKind::StandardIa);
        let stale = StorageRate {
            check_id: CheckId::StandardIaEarlyDelete,
            period_day: 19,
            rate: rate(),
        };
        assert_eq!(
            assess(
                CheckId::StandardIaEarlyDelete,
                valid,
                Some(stale),
                currency()
            ),
            Assessment::NotAssessed(NotAssessedReason::StaleRate)
        );
    }

    #[test]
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

    proptest! {
        #![proptest_config(ProptestConfig {
            cases: 24,
            rng_seed: proptest::test_runner::RngSeed::Fixed(0x5_308_0008),
            ..ProptestConfig::default()
        })]

        #[test]
        fn assessment_prices_exact_bounded_quantities_for_every_policy(
            size_gib in 1_u64..=8,
            shortfall_thirds in 1_i64..=10,
        ) {
            let price_index = price_index();
            for id in CheckId::ALL {
                let kind = match id {
                    CheckId::StandardIaEarlyDelete => StorageKind::StandardIa,
                    CheckId::OneZoneIaEarlyDelete => StorageKind::OneZoneIa,
                    CheckId::GlacierInstantRetrievalEarlyDelete => {
                        StorageKind::GlacierInstantRetrieval
                    }
                    CheckId::GlacierFlexibleRetrievalEarlyDelete => {
                        StorageKind::GlacierFlexibleRetrieval
                    }
                    CheckId::GlacierDeepArchiveEarlyDelete => StorageKind::GlacierDeepArchive,
                };
                let threshold = id.minimum_days();
                let days_short = shortfall_thirds * 3;
                let deleted_at = 20 + threshold - days_short;
                let mut item = evidence(kind);
                item.object_size_bytes = size_gib * (1_u64 << 30);
                item.stored_from_day = Some(20);
                item.deleted_at_day = Some(deleted_at);
                let indexed_rate = resolve_storage_rate(&price_index, id, deleted_at);
                prop_assert!(indexed_rate.is_some(), "fixed indexed S3 rate resolves for {id:?}");
                let mut rates = [None; 5];
                rates[policy_index(id)] = indexed_rate;
                let batch = assess_batch(&[item], rates, currency())
                    .expect("one bounded evidence item fits the public batch limit");
                let report = assess_report(&[item], &price_index, deleted_at, currency())
                    .expect("one bounded evidence item fits the public report limit");
                prop_assert_eq!(report.len(), 1);
                prop_assert_eq!(report[0].policy().id, id);
                prop_assert!(report[0].binds_result());
                prop_assert_eq!(report[0].subject(), item.subject);
                prop_assert_eq!(report[0].evidence_reference(), item.evidence_reference);
                prop_assert!(matches!(report[0].result(), Assessment::Cost(cost)
                    if cost.check_id == id && cost.subject == item.subject));
                prop_assert_eq!(batch.len(), 1);
                prop_assert_eq!(batch[0].check_id, Some(id));
                let Assessment::Cost(cost) = batch[0].result else {
                    prop_assert!(
                        false,
                        "eligible bounded input was not priced for {id:?}: {:?}",
                        batch[0].result
                    );
                    continue;
                };
                let expected_quantity_scaled =
                    i128::from(size_gib) * i128::from(days_short) * 1_000_000_000 / 3;
                let expected_amount_scaled =
                    i128::from(size_gib) * i128::from(days_short) * 10 / 3;
                prop_assert_eq!(cost.check_id, id);
                prop_assert_eq!(cost.days_short, u32::try_from(days_short).unwrap());
                prop_assert_eq!(
                    cost.quantity.amount().scaled_units(),
                    expected_quantity_scaled
                );
                prop_assert_eq!(
                    cost.amount.amount().scaled_units(),
                    expected_amount_scaled
                );
                prop_assert_eq!(cost.amount.amount().currency(), currency());
                prop_assert_eq!(cost.evidence.storage_kind, kind);
                prop_assert_eq!(cost.evidence.object_size_bytes, size_gib * (1_u64 << 30));
            }
        }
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
