use std::collections::BTreeMap;

use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, FindingLog, MAX_LOG_ENTRIES, ReasonCode,
};

#[path = "wcloudwatch01/flux_core.rs"]
pub mod flux_core;
pub use flux_core::{DailyIncomingObservation, Observed, STALE_LOOKBACK_DAYS};

pub const MAX_DAILY_OBSERVATIONS: usize = STALE_LOOKBACK_DAYS;
pub const MAX_EVIDENCE_ROWS: usize = MAX_LOG_ENTRIES / 2;
pub const BILLING_QUANTITY_SCALE: i128 = 1_000_000;
pub const LOG_GROUP_SOURCE: &str = "logs:DescribeLogGroups";
pub const LOG_STREAM_SOURCE: &str = "logs:DescribeLogStreams";
pub const DAILY_METRIC_SOURCE: &str = "cloudwatch:GetMetricData IncomingBytes";
pub const BILLING_SOURCE: &str = "cur:lineItem/UsageAmount";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CheckId {
    InfiniteLogRetention,
    StaleBilledLogStorage,
}

impl CheckId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InfiniteLogRetention => "cloudwatch.infinite_log_retention",
            Self::StaleBilledLogStorage => "cloudwatch.stale_billed_log_storage",
        }
    }

    pub const fn all() -> [Self; 2] {
        [Self::InfiniteLogRetention, Self::StaleBilledLogStorage]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Retention {
    NeverExpire,
    Days(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingClass {
    Waste,
    Exclusion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingReason {
    InfiniteLogRetention,
    StaleBilledLogStorage,
    ProtectedResource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PredicateObserved {
    FiniteRetentionDays(u32),
    StoredBytes(u64),
    BilledBytes(u64),
    IncomingBytes(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    PredicateFalse {
        observed: PredicateObserved,
        threshold_or_counterexample: PredicateObserved,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissingField {
    Retention,
    StoredBytes,
    RetentionExemption,
    SecurityOrAuditClassification,
    BilledBytes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingEvidence(MissingField),
    EvidenceSourceMismatch(&'static str),
    IncompleteCoverage {
        source: &'static str,
        window_days: usize,
    },
    ConflictingEvidence,
    InvalidQuantity,
    IncompatibleQuote,
    ArithmeticOverflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    Finding {
        class: FindingClass,
        reason: FindingReason,
    },
    NoFinding(NoFindingReason),
    NotAssessed(NotAssessedReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoEconomicClaimReason {
    HygieneOnly,
    NoVerifiedOpportunity,
    MissingPriceQuote,
    UnitMismatch,
    ScopeMismatch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuoteSource {
    SyntheticFixture,
    Catalog,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuoteService {
    CloudWatchLogs,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuoteUnit {
    GibMonth,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuotePartition {
    Aws,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PriceQuote {
    pub source: QuoteSource,
    pub partition: QuotePartition,
    pub service: QuoteService,
    pub region: String,
    pub unit: QuoteUnit,
    pub currency: String,
    pub price_microusd_per_gib_month: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogGroupEvidence {
    pub account: String,
    pub resource_id: String,
    pub region: String,
    pub evidence_reference: EvidenceReference,
    pub observed_at_ms: u64,
    pub billing_period: u64,
    pub log_group_source: &'static str,
    pub log_stream_source: &'static str,
    pub daily_metric_source: &'static str,
    pub billed_quantity_source: Observed<&'static str>,
    pub observation_window_end_day_utc: Observed<i64>,
    pub retention: Observed<Retention>,
    pub stored_bytes: Observed<u64>,
    pub billed_bytes: Observed<u64>,
    pub retention_exemption: Observed<bool>,
    pub security_or_audit: Observed<bool>,
    pub daily_incoming_bytes: Vec<DailyIncomingObservation>,
    pub billed_gib_month_micros: Observed<u64>,
    pub price_quote: Option<PriceQuote>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceSummary {
    pub account: String,
    pub resource_id: String,
    pub region: String,
    pub daily_observation_count: usize,
    pub daily_window_complete: bool,
    pub log_group_source: &'static str,
    pub log_stream_source: &'static str,
    pub daily_metric_source: &'static str,
    pub billed_quantity_source: Observed<&'static str>,
    pub observation_window_end_day_utc: Observed<i64>,
    pub retention: Observed<Retention>,
    pub stored_bytes: Observed<u64>,
    pub billed_bytes: Observed<u64>,
    pub retention_exemption: Observed<bool>,
    pub security_or_audit: Observed<bool>,
    pub daily_incoming_bytes: Vec<DailyIncomingObservation>,
    pub billed_gib_month_micros: Observed<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EconomicEffect {
    AvoidableSavings {
        key: String,
        quantity_gib_month_micros: u64,
        quantity_unit: &'static str,
        quote_source: QuoteSource,
        baseline_microusd: i128,
        alternative_microusd: i128,
        delta_microusd: i128,
        currency: &'static str,
        period: &'static str,
    },
    NoEconomicClaim(NoEconomicClaimReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    OwnerSelectCompliantFiniteRetention,
    OwnerReviewIngestionSourceAndRetention,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CheckResult {
    pub id: CheckId,
    pub disposition: Disposition,
    pub evidence: EvidenceSummary,
    pub economic_effect: EconomicEffect,
    pub remediation: Option<Remediation>,
    pub finding: Option<Finding>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckSpec {
    pub id: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub signal: &'static str,
    pub unit: &'static str,
    pub lookback_days: usize,
    pub exclusions: &'static str,
    pub remediation: Remediation,
}

pub const CHECK_TABLE: [CheckSpec; 2] = [
    CheckSpec {
        id: CheckId::InfiniteLogRetention,
        eligible_kind: "CloudWatch Logs log group",
        aws_source: LOG_GROUP_SOURCE,
        signal: "NeverExpire retention and billed bytes > 0",
        unit: "bytes",
        lookback_days: 0,
        exclusions: "security/audit logs and mandated retention",
        remediation: Remediation::OwnerSelectCompliantFiniteRetention,
    },
    CheckSpec {
        id: CheckId::StaleBilledLogStorage,
        eligible_kind: "CloudWatch Logs log group",
        aws_source: "logs:DescribeLogGroups/DescribeLogStreams,cloudwatch:GetMetricData",
        signal: "90 complete daily IncomingBytes observations equal zero and stored bytes > 0",
        unit: "bytes; billed GiB-month",
        lookback_days: STALE_LOOKBACK_DAYS,
        exclusions: "required archive or retention; active ingestion",
        remediation: Remediation::OwnerReviewIngestionSourceAndRetention,
    },
];

fn evidence_summary(evidence: &LogGroupEvidence) -> EvidenceSummary {
    EvidenceSummary {
        account: evidence.account.clone(),
        resource_id: evidence.resource_id.clone(),
        region: evidence.region.clone(),
        log_group_source: evidence.log_group_source,
        log_stream_source: evidence.log_stream_source,
        daily_metric_source: evidence.daily_metric_source,
        observation_window_end_day_utc: evidence.observation_window_end_day_utc,
        billed_quantity_source: evidence.billed_quantity_source,
        retention: evidence.retention,
        stored_bytes: evidence.stored_bytes,
        billed_bytes: evidence.billed_bytes,
        retention_exemption: evidence.retention_exemption,
        security_or_audit: evidence.security_or_audit,
        daily_incoming_bytes: evidence
            .daily_incoming_bytes
            .iter()
            .take(MAX_DAILY_OBSERVATIONS)
            .cloned()
            .collect(),
        daily_observation_count: evidence
            .daily_incoming_bytes
            .len()
            .min(MAX_DAILY_OBSERVATIONS),
        daily_window_complete: evidence.daily_incoming_bytes.len() == STALE_LOOKBACK_DAYS
            && evidence
                .daily_incoming_bytes
                .iter()
                .all(|observation| matches!(observation.incoming_bytes, Observed::Known(_)))
            && evidence.daily_incoming_bytes.windows(2).all(|pair| {
                pair.first()
                    .zip(pair.last())
                    .is_some_and(|(first, last)| first.day_utc.checked_add(1) == Some(last.day_utc))
            })
            && evidence.daily_incoming_bytes.last().map(|day| day.day_utc)
                == match evidence.observation_window_end_day_utc {
                    Observed::Known(day) => Some(day),
                    Observed::Missing | Observed::Partial => None,
                }
            && evidence.daily_incoming_bytes.first().and_then(|day| {
                i64::try_from(STALE_LOOKBACK_DAYS - 1)
                    .ok()
                    .and_then(|span| day.day_utc.checked_add(span))
            }) == match evidence.observation_window_end_day_utc {
                Observed::Known(day) => Some(day),
                Observed::Missing | Observed::Partial => None,
            },
        billed_gib_month_micros: evidence.billed_gib_month_micros,
    }
}

fn no_finding(
    id: CheckId,
    evidence: &LogGroupEvidence,
    observed: PredicateObserved,
    counterexample: PredicateObserved,
) -> CheckResult {
    CheckResult {
        id,
        disposition: Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed,
            threshold_or_counterexample: counterexample,
        }),
        evidence: evidence_summary(evidence),
        economic_effect: EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoVerifiedOpportunity,
        ),
        remediation: None,
        finding: None,
    }
}

fn not_assessed(
    id: CheckId,
    evidence: &LogGroupEvidence,
    reason: NotAssessedReason,
) -> CheckResult {
    CheckResult {
        id,
        disposition: Disposition::NotAssessed(reason),
        evidence: evidence_summary(evidence),
        economic_effect: EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoVerifiedOpportunity,
        ),
        remediation: None,
        finding: None,
    }
}

fn excluded(id: CheckId, evidence: &LogGroupEvidence) -> CheckResult {
    CheckResult {
        id,
        disposition: Disposition::Finding {
            class: FindingClass::Exclusion,
            reason: FindingReason::ProtectedResource,
        },
        evidence: evidence_summary(evidence),
        economic_effect: EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::NoVerifiedOpportunity,
        ),
        remediation: None,
        finding: None,
    }
}

fn waste_finding(
    id: CheckId,
    evidence: &LogGroupEvidence,
    reason: FindingReason,
    economic_effect: EconomicEffect,
    remediation: Remediation,
) -> CheckResult {
    CheckResult {
        id,
        disposition: Disposition::Finding {
            class: FindingClass::Waste,
            reason,
        },
        evidence: evidence_summary(evidence),
        economic_effect,
        remediation: Some(remediation),
        finding: None,
    }
}

fn matched_quote(evidence: &LogGroupEvidence) -> Option<&PriceQuote> {
    let quote = evidence.price_quote.as_ref()?;
    (quote.partition == QuotePartition::Aws
        && quote.service == QuoteService::CloudWatchLogs
        && quote.region == evidence.region
        && quote.unit == QuoteUnit::GibMonth
        && quote.currency == "USD")
        .then_some(quote)
}

pub fn evaluate_infinite_log_retention(evidence: &LogGroupEvidence) -> CheckResult {
    let id = CheckId::InfiniteLogRetention;
    if evidence.log_group_source != LOG_GROUP_SOURCE {
        return not_assessed(
            id,
            evidence,
            NotAssessedReason::EvidenceSourceMismatch(LOG_GROUP_SOURCE),
        );
    }
    let retention = match evidence.retention {
        Observed::Known(value) => value,
        Observed::Missing | Observed::Partial => {
            return not_assessed(
                id,
                evidence,
                NotAssessedReason::MissingEvidence(MissingField::Retention),
            );
        }
    };
    if let Retention::Days(days) = retention {
        return no_finding(
            id,
            evidence,
            PredicateObserved::FiniteRetentionDays(days),
            PredicateObserved::FiniteRetentionDays(365),
        );
    }
    if evidence.billed_quantity_source != Observed::Known(BILLING_SOURCE) {
        return not_assessed(
            id,
            evidence,
            NotAssessedReason::EvidenceSourceMismatch(BILLING_SOURCE),
        );
    }
    let billed_bytes = match evidence.billed_bytes {
        Observed::Known(value) => value,
        Observed::Missing | Observed::Partial => {
            return not_assessed(
                id,
                evidence,
                NotAssessedReason::MissingEvidence(MissingField::BilledBytes),
            );
        }
    };
    if !flux_core::has_positive_billed_bytes(billed_bytes) {
        return no_finding(
            id,
            evidence,
            PredicateObserved::BilledBytes(billed_bytes),
            PredicateObserved::BilledBytes(1),
        );
    }
    let security_or_audit = match evidence.security_or_audit {
        Observed::Known(value) => value,
        Observed::Missing | Observed::Partial => {
            return not_assessed(
                id,
                evidence,
                NotAssessedReason::MissingEvidence(MissingField::SecurityOrAuditClassification),
            );
        }
    };
    let retention_exemption = match evidence.retention_exemption {
        Observed::Known(value) => value,
        Observed::Missing | Observed::Partial => {
            return not_assessed(
                id,
                evidence,
                NotAssessedReason::MissingEvidence(MissingField::RetentionExemption),
            );
        }
    };
    if security_or_audit || retention_exemption {
        return excluded(id, evidence);
    }
    waste_finding(
        id,
        evidence,
        FindingReason::InfiniteLogRetention,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly),
        Remediation::OwnerSelectCompliantFiniteRetention,
    )
}

fn stale_storage_economic_effect(evidence: &LogGroupEvidence) -> EconomicEffect {
    if evidence.billed_quantity_source != Observed::Known(BILLING_SOURCE) {
        return EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity);
    }
    let quantity = match evidence.billed_gib_month_micros {
        Observed::Known(quantity) if quantity > 0 => quantity,
        Observed::Known(_) | Observed::Missing | Observed::Partial => {
            return EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity);
        }
    };
    if evidence.price_quote.is_none() {
        return EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote);
    }
    let Some(quote) = matched_quote(evidence) else {
        let reason = if evidence.price_quote.as_ref().is_some_and(|quote| {
            quote.region != evidence.region || quote.partition != QuotePartition::Aws
        }) {
            NoEconomicClaimReason::ScopeMismatch
        } else {
            NoEconomicClaimReason::UnitMismatch
        };
        return EconomicEffect::NoEconomicClaim(reason);
    };
    let Some(baseline) = i128::from(quantity)
        .checked_mul(i128::from(quote.price_microusd_per_gib_month))
        .map(|amount| amount / BILLING_QUANTITY_SCALE)
        .filter(|amount| *amount > 0)
    else {
        return EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity);
    };
    EconomicEffect::AvoidableSavings {
        key: format!("cloudwatch.log-storage:{}", evidence.resource_id),
        quantity_gib_month_micros: quantity,
        quantity_unit: "GiB-month",
        quote_source: quote.source,
        baseline_microusd: baseline,
        alternative_microusd: 0,
        delta_microusd: baseline,
        currency: "USD",
        period: "month",
    }
}

pub fn evaluate_stale_billed_log_storage(evidence: &LogGroupEvidence) -> CheckResult {
    let id = CheckId::StaleBilledLogStorage;
    if evidence.log_group_source != LOG_GROUP_SOURCE {
        return not_assessed(
            id,
            evidence,
            NotAssessedReason::EvidenceSourceMismatch(LOG_GROUP_SOURCE),
        );
    }
    if evidence.log_stream_source != LOG_STREAM_SOURCE {
        return not_assessed(
            id,
            evidence,
            NotAssessedReason::EvidenceSourceMismatch(LOG_STREAM_SOURCE),
        );
    }
    if evidence.daily_metric_source != DAILY_METRIC_SOURCE {
        return not_assessed(
            id,
            evidence,
            NotAssessedReason::EvidenceSourceMismatch(DAILY_METRIC_SOURCE),
        );
    }
    if evidence.daily_incoming_bytes.len() > MAX_DAILY_OBSERVATIONS {
        return not_assessed(
            id,
            evidence,
            NotAssessedReason::IncompleteCoverage {
                source: DAILY_METRIC_SOURCE,
                window_days: STALE_LOOKBACK_DAYS,
            },
        );
    }
    let window_end = match evidence.observation_window_end_day_utc {
        Observed::Known(day) => day,
        Observed::Missing | Observed::Partial => {
            return not_assessed(
                id,
                evidence,
                NotAssessedReason::IncompleteCoverage {
                    source: DAILY_METRIC_SOURCE,
                    window_days: STALE_LOOKBACK_DAYS,
                },
            );
        }
    };
    if evidence.daily_incoming_bytes.len() != STALE_LOOKBACK_DAYS
        || evidence.daily_incoming_bytes.last().map(|day| day.day_utc) != Some(window_end)
        || !evidence.daily_incoming_bytes.windows(2).all(|pair| {
            pair.first()
                .zip(pair.last())
                .is_some_and(|(first, last)| first.day_utc.checked_add(1) == Some(last.day_utc))
        })
        || evidence.daily_incoming_bytes.first().and_then(|day| {
            i64::try_from(STALE_LOOKBACK_DAYS - 1)
                .ok()
                .and_then(|span| day.day_utc.checked_add(span))
        }) != Some(window_end)
    {
        return not_assessed(
            id,
            evidence,
            NotAssessedReason::IncompleteCoverage {
                source: DAILY_METRIC_SOURCE,
                window_days: STALE_LOOKBACK_DAYS,
            },
        );
    }
    if evidence.daily_incoming_bytes.iter().any(|observation| {
        matches!(
            observation.incoming_bytes,
            Observed::Missing | Observed::Partial
        )
    }) {
        return not_assessed(
            id,
            evidence,
            NotAssessedReason::IncompleteCoverage {
                source: DAILY_METRIC_SOURCE,
                window_days: STALE_LOOKBACK_DAYS,
            },
        );
    }
    if let Some(value) = evidence
        .daily_incoming_bytes
        .iter()
        .find_map(|observation| match observation.incoming_bytes {
            Observed::Known(value) if value > 0 => Some(value),
            Observed::Known(_) | Observed::Missing | Observed::Partial => None,
        })
    {
        return no_finding(
            id,
            evidence,
            PredicateObserved::IncomingBytes(value),
            PredicateObserved::IncomingBytes(0),
        );
    }
    let daily_window_is_zero =
        flux_core::daily_observations_are_zero(&evidence.daily_incoming_bytes, window_end);
    let dates_contiguous = evidence.daily_incoming_bytes.windows(2).all(|pair| {
        pair.first()
            .zip(pair.last())
            .is_some_and(|(first, last)| first.day_utc.checked_add(1) == Some(last.day_utc))
    });
    if !flux_core::stale_window_matches_policy(
        evidence.daily_incoming_bytes.len(),
        dates_contiguous,
        evidence.daily_incoming_bytes.last().map(|day| day.day_utc) == Some(window_end),
        daily_window_is_zero,
    ) {
        return not_assessed(
            id,
            evidence,
            NotAssessedReason::IncompleteCoverage {
                source: DAILY_METRIC_SOURCE,
                window_days: STALE_LOOKBACK_DAYS,
            },
        );
    }
    let stored_bytes = match evidence.stored_bytes {
        Observed::Known(value) => value,
        Observed::Missing | Observed::Partial => {
            return not_assessed(
                id,
                evidence,
                NotAssessedReason::MissingEvidence(MissingField::StoredBytes),
            );
        }
    };
    if !flux_core::stale_storage_qualifies(stored_bytes, daily_window_is_zero) {
        return no_finding(
            id,
            evidence,
            PredicateObserved::StoredBytes(stored_bytes),
            PredicateObserved::StoredBytes(1),
        );
    }
    let retention_exemption = match evidence.retention_exemption {
        Observed::Known(value) => value,
        Observed::Missing | Observed::Partial => {
            return not_assessed(
                id,
                evidence,
                NotAssessedReason::MissingEvidence(MissingField::RetentionExemption),
            );
        }
    };
    let security_or_audit = match evidence.security_or_audit {
        Observed::Known(value) => value,
        Observed::Missing | Observed::Partial => {
            return not_assessed(
                id,
                evidence,
                NotAssessedReason::MissingEvidence(MissingField::SecurityOrAuditClassification),
            );
        }
    };
    if retention_exemption || security_or_audit {
        return excluded(id, evidence);
    }
    waste_finding(
        id,
        evidence,
        FindingReason::StaleBilledLogStorage,
        stale_storage_economic_effect(evidence),
        Remediation::OwnerReviewIngestionSourceAndRetention,
    )
}

pub fn evaluate_wcloudwatch01(evidence: &LogGroupEvidence) -> [CheckResult; 2] {
    [
        evaluate_infinite_log_retention(evidence),
        evaluate_stale_billed_log_storage(evidence),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PackError {
    #[error("assessment pack exceeds its row limit")]
    TooManyRows,
    #[error("assessment pack contains more than one account/region scope")]
    MixedScope,
    #[error("assessment evidence is missing account, region, or resource identity")]
    MissingIdentity,
    #[error("assessment evidence is missing its evidence reference")]
    MissingEvidenceReference,
    #[error("assessment evidence source does not match the check")]
    EvidenceSourceMismatch,
    #[error("assessment evidence has an invalid billing period")]
    InvalidBillingPeriod,
    #[error("economic amount does not fit the finding representation")]
    AmountOverflow,
    #[error(transparent)]
    Fact(#[from] FactError),
}

pub fn evaluate_pack(evidence: &[LogGroupEvidence]) -> Result<Vec<CheckResult>, PackError> {
    if evidence.len() > MAX_EVIDENCE_ROWS {
        return Err(PackError::TooManyRows);
    }
    let Some(first) = evidence.first() else {
        return Ok(Vec::new());
    };
    if evidence
        .iter()
        .any(|row| row.account.is_empty() || row.region.is_empty() || row.resource_id.is_empty())
    {
        return Err(PackError::MissingIdentity);
    }
    if evidence.iter().any(|row| row.billing_period == 0) {
        return Err(PackError::InvalidBillingPeriod);
    }
    if evidence.iter().any(|row| {
        row.evidence_reference
            .as_bytes()
            .iter()
            .all(|byte| *byte == 0)
    }) {
        return Err(PackError::MissingEvidenceReference);
    }
    if evidence
        .iter()
        .any(|row| row.account != first.account || row.region != first.region)
    {
        return Err(PackError::MixedScope);
    }
    let mut by_resource: BTreeMap<&str, &LogGroupEvidence> = BTreeMap::new();
    let mut conflicts = BTreeMap::new();
    for row in evidence {
        match by_resource.get(row.resource_id.as_str()) {
            Some(previous) if *previous != row => {
                conflicts.insert(row.resource_id.as_str(), ());
            }
            Some(_) => {}
            None => {
                by_resource.insert(row.resource_id.as_str(), row);
            }
        }
    }
    let result_capacity = by_resource
        .len()
        .checked_mul(CheckId::all().len())
        .ok_or(PackError::TooManyRows)?;
    let mut results = Vec::with_capacity(result_capacity);
    for (resource_id, row) in &by_resource {
        if conflicts.contains_key(resource_id) {
            for id in CheckId::all() {
                results.push(not_assessed(
                    id,
                    row,
                    NotAssessedReason::ConflictingEvidence,
                ));
            }
        } else {
            results.extend(evaluate_wcloudwatch01(row));
        }
    }
    let mut log = FindingLog::new();
    for result in &mut results {
        let finding = finding_for_result(result, evidence_for_result(&by_resource, result)?)?;
        log.record(&finding)?;
        result.finding = Some(
            log.entries()
                .iter()
                .find(|entry| {
                    entry.rule_id() == result.id.as_str().as_bytes()
                        && entry.subject_key() == result.evidence.resource_id.as_bytes()
                        && entry.period() == finding.period()
                })
                .copied()
                .ok_or(PackError::MissingIdentity)?,
        );
    }
    Ok(results)
}

fn evidence_for_result<'a>(
    rows: &BTreeMap<&'a str, &'a LogGroupEvidence>,
    result: &CheckResult,
) -> Result<&'a LogGroupEvidence, PackError> {
    rows.get(result.evidence.resource_id.as_str())
        .copied()
        .ok_or(PackError::MissingIdentity)
}

fn finding_for_result(
    result: &CheckResult,
    evidence: &LogGroupEvidence,
) -> Result<Finding, PackError> {
    let (coverage, reason, basis) = match result.disposition {
        Disposition::NotAssessed(NotAssessedReason::MissingEvidence(_)) => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        ),
        Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage { .. }) => (
            CoverageClass::Partial,
            ReasonCode::PartialCoverage,
            AmountBasis::Uncertain { usd_micros: 0 },
        ),
        Disposition::NotAssessed(_) => (
            CoverageClass::Unreadable,
            ReasonCode::SourceUnreadable,
            AmountBasis::Uncertain { usd_micros: 0 },
        ),
        Disposition::Finding { .. } => match result.economic_effect {
            EconomicEffect::AvoidableSavings {
                baseline_microusd, ..
            } => (
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Gross {
                    usd_micros: u64::try_from(baseline_microusd)
                        .map_err(|_| PackError::AmountOverflow)?,
                },
            ),
            EconomicEffect::NoEconomicClaim(_) => (
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Uncertain { usd_micros: 0 },
            ),
        },
        Disposition::NoFinding(_) => (
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::KnownZero,
        ),
    };
    let scope = format!("aws/{}", evidence.account);
    let context = EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?;
    let source = match result.id {
        CheckId::InfiniteLogRetention => evidence.log_group_source,
        CheckId::StaleBilledLogStorage => evidence.daily_metric_source,
    };
    if source.is_empty() {
        return Err(PackError::MissingIdentity);
    }
    let envelope = Envelope::new(
        context,
        coverage,
        reason,
        evidence.observed_at_ms,
        if coverage == CoverageClass::Unreadable {
            999
        } else {
            1_000
        },
        basis,
    )?;
    Finding::new(
        result.id.as_str().as_bytes(),
        b"1",
        evidence.resource_id.as_bytes(),
        source.as_bytes(),
        evidence.evidence_reference,
        evidence.billing_period,
        envelope,
    )
    .map_err(PackError::from)
}

#[cfg(test)]
mod tests;
