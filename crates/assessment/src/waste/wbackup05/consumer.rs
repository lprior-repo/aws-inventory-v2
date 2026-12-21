//! Current-only assessment and savings projection for Backup evidence.
//!
//! Price rates are resolved from the validated local price index with an
//! explicit deployed SKU/dimension binding. Missing, mismatched, or ambiguous
//! prices remain unpriced; this boundary never supplies a fallback price.
use crate::evidence::view::{AssessmentView, FindingView};
use crate::prices::p01::{Currency, PriceDate};
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::quote::{ItemRateQuery, RateCandidate, resolve_item_rate};
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_CSV_OUTPUT_BYTES, MAX_SAVINGS_RECOMMENDATIONS, SAVINGS_CSV_HEADER,
    encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;

use super::{
    Assessment, BackupEvidence, CheckId, Classification, EvidenceUnavailable, ObservationInterval,
    PriceUnit, ScopedMonthlyRate, assess, priced_classification, priced_recommendation,
};

/// p01 prices use ten fractional digits per major currency unit; USD's two
/// minor-unit digits leave eight scale digits to remove.
const USD_PRICE_SCALE_PER_MINOR: i128 = 100_000_000;

fn usd_minor_units_from_scaled_price(scaled_usd: i128) -> Option<i128> {
    (scaled_usd >= 0 && scaled_usd % USD_PRICE_SCALE_PER_MINOR == 0)
        .then(|| scaled_usd / USD_PRICE_SCALE_PER_MINOR)
}

#[cfg(test)]
mod tests {
    use super::usd_minor_units_from_scaled_price;

    #[test]
    fn p01_scaled_usd_resolves_only_exact_minor_units() {
        assert_eq!(usd_minor_units_from_scaled_price(2_500_000_000), Some(25));
        assert_eq!(usd_minor_units_from_scaled_price(2_500_000_001), None);
        assert_eq!(usd_minor_units_from_scaled_price(-2_500_000_000), None);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupPriceLookup<'a> {
    pub sku: &'a str,
    pub dimension_code: &'a str,
}

#[derive(Debug, thiserror::Error)]
pub enum BackupConsumerError {
    #[error("finding does not match the deployed Backup identity, scope, or policy")]
    FindingBinding,
    #[error("duplicate Backup policy and recovery-point identity in batch")]
    DuplicateBinding,
    #[error("a priced Backup finding could not be projected through the current report")]
    ProjectionBinding,
    #[error("Backup pricing or report output exceeds configured bounds")]
    BoundExceeded,
    #[error(transparent)]
    Recommendation(#[from] super::RecommendationError),
    #[error(transparent)]
    Projection(#[from] crate::report::csv::savings::SavingsProjectionError),
}

#[derive(Debug)]
pub struct BackupBatchResult {
    /// One current assessment per input policy/resource, including unpriced outcomes.
    pub assessments: Vec<Assessment>,
    /// Only evidenced, priced findings are published; all other results remain explicit above.
    pub savings_csv: String,
}

fn offer_matches_storage_class(
    dimensions: &[(&str, &str)],
    storage_class: super::BackupStorageClass,
) -> bool {
    let expected = match storage_class {
        super::BackupStorageClass::Warm => "Warm",
        super::BackupStorageClass::Cold => "Cold",
    };
    dimensions
        .iter()
        .any(|(key, value)| *key == "storagetype" && *value == expected)
        && dimensions
            .iter()
            .any(|(key, value)| *key == "operation" && *value == "Storage")
}

fn date_millis(date: PriceDate) -> Option<i64> {
    let date = time::Date::from_calendar_date(
        i32::from(date.year()),
        time::Month::try_from(date.month()).ok()?,
        date.day(),
    )
    .ok()?;
    let millis = date.midnight().unix_timestamp_nanos() / 1_000_000;
    i64::try_from(millis).ok()
}

fn resolve_monthly_rate<'a>(
    index: &'a PriceIndex,
    lookup: BackupPriceLookup<'_>,
    finding: FindingView<'_>,
    evidence: BackupEvidence<'_>,
) -> Option<ScopedMonthlyRate<'a>> {
    let scope = evidence.dependency_scope?;
    let interval = evidence.observation_interval?;
    if scope.is_empty()
        || lookup.sku.is_empty()
        || lookup.dimension_code.is_empty()
        || index.region() != &finding.resource().region
    {
        return None;
    }
    let dimensions = [
        ("regionCode", finding.resource().region.as_str()),
        ("servicecode", "AWSBackup"),
        ("operation", "Storage"),
        (
            "storagetype",
            match evidence.storage_class? {
                super::BackupStorageClass::Warm => "Warm",
                super::BackupStorageClass::Cold => "Cold",
            },
        ),
    ];
    let candidates = [RateCandidate {
        sku: lookup.sku,
        dimension_code: lookup.dimension_code,
    }];
    let query = ItemRateQuery {
        partition: index.partition(),
        region: &finding.resource().region,
        service_code: "AWSBackup",
        dimensions: &dimensions,
        candidates: &candidates,
        term_attributes: &[],
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::USD,
        at: PriceInstant::midnight(index.source_date()),
        tier: 0,
    };
    let resolved = resolve_item_rate(index, query).ok()?;
    let rate = resolved.rate();
    if !offer_matches_storage_class(resolved.offer().dimensions(), evidence.storage_class?)
        || resolved.candidate().dimension_code != rate.dimension_code()
        || rate.unit() != "GB-Mo"
        || rate.amount().currency() != Currency::USD
    {
        return None;
    }
    let amount = usd_minor_units_from_scaled_price(rate.amount().scaled_units())?;
    let start = date_millis(rate.effective_interval().starts_on())?;
    if interval.started_at_ms < start {
        return None;
    }
    let end = match rate.effective_interval().ends_before() {
        Some(date) => date_millis(date)?.checked_sub(1)?,
        None => i64::MAX,
    };
    if interval.observed_at_ms > end {
        return None;
    }
    Some(ScopedMonthlyRate {
        minor_units_per_gib_month: amount,
        unit: PriceUnit::GibibyteMonth,
        fractional_digits: 2,
        currency: "USD",
        dependency_scope: scope,
        effective_from_ms: start,
        effective_through_ms: end,
        source: index.publication_timestamp(),
    })
}

fn finding_matches(check: CheckId, evidence: BackupEvidence<'_>, finding: FindingView<'_>) -> bool {
    let subject_id = finding
        .finding()
        .subject_key()
        .strip_prefix(b"backup://rp/");
    subject_id.is_some_and(|id| {
        !id.is_empty()
            && finding.resource().id.as_str().as_bytes() == id
            && finding.resource().kind.as_str() == "AWS::Backup::RecoveryPoint"
            && evidence
                .recovery_point_id
                .is_none_or(|evidence_id| evidence_id.is_empty() || id == evidence_id.as_bytes())
    }) && evidence.kind == Some(check.eligible_kind())
        && !finding.finding().evidence_source().is_empty()
        && finding.finding().rule_id() == check.as_str().as_bytes()
        && evidence
            .recovery_point_id
            .is_none_or(|id| id.is_empty() || subject_id == Some(id.as_bytes()))
        && evidence.dependency_scope.is_none_or(|scope| {
            scope.is_empty() || finding.finding().evidence_source() == scope.as_bytes()
        })
}

#[cfg(test)]
mod tests {
    use super::offer_matches_storage_class;
    use crate::waste::wbackup05::BackupStorageClass;

    #[test]
    fn selected_backup_offer_must_bind_exact_storage_tier_and_storage_operation() {
        assert!(offer_matches_storage_class(
            &[("storagetype", "Warm"), ("operation", "Storage")],
            BackupStorageClass::Warm,
        ));
        assert!(offer_matches_storage_class(
            &[("storagetype", "Cold"), ("operation", "Storage")],
            BackupStorageClass::Cold,
        ));
        assert!(!offer_matches_storage_class(
            &[("storagetype", "Cold"), ("operation", "Storage")],
            BackupStorageClass::Warm,
        ));
        assert!(!offer_matches_storage_class(
            &[
                ("storagetype", "AWSBackup-DataTransfer"),
                ("operation", "Storage")
            ],
            BackupStorageClass::Warm,
        ));
        assert!(!offer_matches_storage_class(
            &[("storagetype", "Warm"), ("operation", "DataTransfer")],
            BackupStorageClass::Warm,
        ));
    }
}

fn current_finding(view: &AssessmentView<'_>, requested: FindingView<'_>) -> bool {
    view.findings().any(|candidate| {
        candidate.stable_id() == requested.stable_id()
            && candidate.finding() == requested.finding()
            && candidate.resource() == requested.resource()
            && candidate.rank() == requested.rank()
    })
}

/// Assess and publish a bounded batch against one current view/report.
/// Missing prices keep their explicit `MissingPrice` assessment and no CSV row.
pub fn assess_current_batch<'data>(
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
    rows: &[(
        CheckId,
        FindingView<'data>,
        BackupEvidence<'data>,
        Option<(&PriceIndex, BackupPriceLookup<'_>)>,
        i128,
        i128,
    )],
) -> Result<BackupBatchResult, BackupConsumerError> {
    if rows.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(BackupConsumerError::BoundExceeded);
    }
    let mut seen: Vec<(CheckId, Vec<u8>)> = Vec::new();
    let mut assessments = Vec::new();
    let mut savings_csv = String::new();
    seen.try_reserve_exact(rows.len())
        .map_err(|_| BackupConsumerError::BoundExceeded)?;
    assessments
        .try_reserve_exact(rows.len())
        .map_err(|_| BackupConsumerError::BoundExceeded)?;
    savings_csv
        .try_reserve_exact(SAVINGS_CSV_HEADER.len())
        .map_err(|_| BackupConsumerError::BoundExceeded)?;
    savings_csv.push_str(SAVINGS_CSV_HEADER);

    for (check, finding, evidence, price, threshold, lookback_days) in rows {
        if !current_finding(view, *finding) || !finding_matches(*check, *evidence, *finding) {
            return Err(BackupConsumerError::FindingBinding);
        }
        let subject = finding.finding().subject_key();
        if seen.iter().any(|(seen_check, seen_subject)| {
            *seen_check == *check && seen_subject.as_slice() == subject
        }) {
            return Err(BackupConsumerError::DuplicateBinding);
        }
        seen.try_reserve(1)
            .map_err(|_| BackupConsumerError::BoundExceeded)?;
        seen.push((*check, subject.to_vec()));

        let mut current_evidence = *evidence;
        current_evidence.rate = price
            .and_then(|(index, lookup)| resolve_monthly_rate(index, lookup, *finding, *evidence));
        let assessment = assess(current_evidence, *threshold, *lookback_days);
        let outcome = assessment
            .findings
            .iter()
            .find(|result| result.check_id == check.as_str())
            .map(|result| result.outcome)
            .ok_or(BackupConsumerError::BoundExceeded)?;

        if priced_classification(outcome).is_some() {
            let rate = current_evidence
                .rate
                .ok_or(BackupConsumerError::BoundExceeded)?;
            let mut amount = String::new();
            let recommendation = priced_recommendation(
                *check,
                current_evidence,
                *threshold,
                *lookback_days,
                *finding,
                rate.currency,
                BillingPeriod::Monthly,
                &mut amount,
            )?
            .ok_or(BackupConsumerError::ProjectionBinding)?;
            let document = encode_savings_csv(view, safe_report, &[recommendation])?;
            let body = document
                .strip_prefix(SAVINGS_CSV_HEADER)
                .ok_or(BackupConsumerError::ProjectionBinding)?;
            let next_len = savings_csv
                .len()
                .checked_add(body.len())
                .filter(|len| *len <= MAX_SAVINGS_CSV_OUTPUT_BYTES)
                .ok_or(BackupConsumerError::BoundExceeded)?;
            savings_csv
                .try_reserve(next_len.saturating_sub(savings_csv.len()))
                .map_err(|_| BackupConsumerError::BoundExceeded)?;
            savings_csv.push_str(body);
        } else if matches!(
            outcome,
            Classification::NotAssessed(EvidenceUnavailable::MissingPrice)
        ) {
            // Absence remains in `assessments`; it is never converted to zero.
        }
        assessments.push(assessment);
    }
    Ok(BackupBatchResult {
        assessments,
        savings_csv,
    })
}
