//! wcloudwatch04 — CloudWatch dormant-dashboard and unused-metric-stream checks.
//!
//! Pure and deterministic. Dashboard age comes from `cloudwatch:ListDashboards`
//! `LastModified`; stream delivery age and monthly record counts require separate
//! measured evidence, since `ListMetricStreams` / `GetMetricStream` do not prove
//! delivery. Rates are regional USD micros per 1,000 records. Dashboards have no
//! per-dashboard billing and are hygiene-only. Streams are priced only from
//! proven quantities and a resolved rate; missing evidence is not zero. Both
//! signals use strict lookbacks: equality is still active. Stream prices resolve
//! against an exact AWS offer at the observation instant; unverified
//! caller-supplied scalar prices are not accepted as USD.

#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#[cfg(not(inventory_verus))]
use crate::evidence::fact::{
    AmountBasis, Eligibility, Envelope, EvidenceContext, EvidenceReference, FactError, Finding,
    ReasonCode, ResourceScope,
};
#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView};
#[cfg(not(inventory_verus))]
use crate::prices::p01::{Currency, PriceDate};
#[cfg(not(inventory_verus))]
use crate::prices::p02::{IndexedRate, PriceIndex, PriceInstant, SkuOffer};
#[cfg(not(inventory_verus))]
use crate::prices::quote::{ItemRateQuery, RateCandidate, resolve_item_rate};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::ResourceKey;
#[cfg(not(inventory_verus))]
use inventory_fleet_core::Partition;
#[cfg(not(inventory_verus))]
use sha2::{Digest, Sha256};
#[cfg(not(inventory_verus))]
use std::fmt::Write as _;
#[cfg(inventory_verus)]
use vstd::prelude::*;

mod flux_core;

// Verus proof functions exercise only the executable production classifier
// below. Offer resolution, resource/time binding, and public assessment are
// excluded from this verifier build and require independent Rust consumer tests.

/// Stable check IDs — one per CloudWatch waste signal.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CheckId {
    /// Dashboard whose last proven update is strictly older than the
    /// configured lookback. Hygiene only: no billing component.
    DormantDashboard,
    /// Metric stream with no proven delivery strictly older than the
    /// configured lookback and proven monthly records and a date-, region-,
    /// currency-, unit-, SKU-, and dimension-bound AWS offer.
    UnusedMetricStream,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn resource_kind(self) -> ResourceKind {
        match self {
            CheckId::DormantDashboard => ResourceKind::Dashboard,
            CheckId::UnusedMetricStream => ResourceKind::MetricStream,
        }
    }

    #[cfg(not(inventory_verus))]
    pub const fn rule(self) -> &'static CloudWatchRule {
        match self {
            CheckId::DormantDashboard => &DASHBOARD_RULE,
            CheckId::UnusedMetricStream => &METRIC_STREAM_RULE,
        }
    }

    #[cfg(not(inventory_verus))]
    pub const fn as_str(&self) -> &'static str {
        self.rule().id
    }
}

const DASHBOARD_LOOKBACK_DAYS: i128 = 90;
const STREAM_LOOKBACK_DAYS: i128 = 7;
const STREAM_THRESHOLD_USD_MICROS: i128 = 100_000_000;

/// Immutable source, policy and remediation metadata for a stable check ID.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchRule {
    pub id: &'static str,
    pub resource_kind: ResourceKind,
    pub source: &'static str,
    pub signal: &'static str,
    pub unit: &'static str,
    pub lookback_days: i128,
    pub monthly_threshold_usd_micros: Option<i128>,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
const DASHBOARD_RULE: CloudWatchRule = CloudWatchRule {
    id: "wcloudwatch04.dormant_dashboard",
    resource_kind: ResourceKind::Dashboard,
    source: "cloudwatch:ListDashboards.LastModified",
    signal: "last dashboard update",
    unit: "whole days",
    lookback_days: DASHBOARD_LOOKBACK_DAYS,
    monthly_threshold_usd_micros: None,
    exclusions: "protected or retained; missing update/protection evidence",
    remediation: "review and remove unused dashboard; hygiene only, no billing claim",
};

#[cfg(not(inventory_verus))]
const METRIC_STREAM_RULE: CloudWatchRule = CloudWatchRule {
    id: "wcloudwatch04.unused_metric_stream",
    resource_kind: ResourceKind::MetricStream,
    source: "CloudWatch delivery observations plus date-, region-, SKU-, dimension-, unit-, and USD-bound AWS offer evidence",
    signal: "last delivery and monthly metric update quantity",
    unit: "whole days; metric updates/month; USD micros per 1,000 updates",
    lookback_days: STREAM_LOOKBACK_DAYS,
    monthly_threshold_usd_micros: Some(STREAM_THRESHOLD_USD_MICROS),
    exclusions: "protected or retained; active within lookback; missing dependency, quantity, observation, or rate",
    remediation: "review and remove unused metric stream after dependency validation",
};

#[cfg(not(inventory_verus))]
pub const CLOUDWATCH_RULES: [CloudWatchRule; 2] = [DASHBOARD_RULE, METRIC_STREAM_RULE];

/// Bind a CloudWatch classification to the existing savings projection API.
/// A priced row is admitted only for this check's exact finding, USD currency,
/// and an amount equal to the finding's proven USD micros.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug)]
pub struct ClassifiedSavings<'a> {
    pub check: CheckId,
    pub finding: FindingView<'a>,
    pub classification: Classification,
    pub amount: Option<&'a str>,
    pub currency: &'a str,
    pub period: BillingPeriod,
}

#[cfg(not(inventory_verus))]
pub fn savings_recommendations<'a>(
    candidates: &[ClassifiedSavings<'a>],
) -> Result<Vec<SavingsRecommendationInput<'a>>, SavingsProjectionError> {
    let max = crate::report::csv::savings::MAX_SAVINGS_RECOMMENDATIONS;
    if candidates.len() > max {
        return Err(SavingsProjectionError::TooManyCandidates {
            actual: candidates.len(),
            max,
        });
    }
    let mut recommendations = Vec::new();
    for (candidate_index, candidate) in candidates.iter().enumerate() {
        let is_duplicate = duplicate_candidate(candidates, candidate_index, candidate)?;
        if is_duplicate
            || matches!(
                candidate.classification,
                Classification::NotEligible | Classification::BelowThreshold { .. }
            )
        {
            continue;
        }
        if recommendations.len() == recommendations.capacity() {
            recommendations
                .try_reserve(1)
                .map_err(|_| SavingsProjectionError::Allocation)?;
        }
        recommendations.push(savings_recommendation(
            candidate.check,
            candidate.finding,
            candidate.classification,
            candidate.amount,
            candidate.currency,
            candidate.period,
        )?);
    }
    Ok(recommendations)
}

#[cfg(not(inventory_verus))]
pub fn savings_recommendation<'a>(
    check: CheckId,
    finding: FindingView<'a>,
    classification: Classification,
    amount: Option<&'a str>,
    currency: &'a str,
    period: BillingPeriod,
) -> Result<SavingsRecommendationInput<'a>, SavingsProjectionError> {
    validate_recommendation(check, finding, classification, amount, currency, period)?;
    SavingsRecommendationInput::new(finding, amount, currency, period)
        .map_err(SavingsProjectionError::InvalidInput)
}

#[cfg(not(inventory_verus))]
fn duplicate_candidate(
    candidates: &[ClassifiedSavings<'_>],
    candidate_index: usize,
    candidate: &ClassifiedSavings<'_>,
) -> Result<bool, SavingsProjectionError> {
    for previous in candidates.iter().take(candidate_index) {
        if previous.check != candidate.check
            || previous.finding.resource() != candidate.finding.resource()
        {
            continue;
        }
        if previous.finding.finding() != candidate.finding.finding()
            || previous.classification != candidate.classification
            || previous.amount != candidate.amount
            || previous.currency != candidate.currency
            || previous.period != candidate.period
        {
            return Err(SavingsProjectionError::ConflictingDuplicate);
        }
        return Ok(true);
    }
    Ok(false)
}

#[cfg(not(inventory_verus))]
fn validate_recommendation(
    check: CheckId,
    finding: FindingView<'_>,
    classification: Classification,
    amount: Option<&str>,
    currency: &str,
    period: BillingPeriod,
) -> Result<(), SavingsProjectionError> {
    if finding.finding().rule_id() != check.as_str().as_bytes() {
        return Err(SavingsProjectionError::WrongCheckFinding);
    }
    if finding.resource().kind.as_str() != check.resource_kind().aws_kind()
        || finding.finding().subject_key() != finding.resource().id.as_str().as_bytes()
        || finding.finding().evidence_source().is_empty()
        || !scope_matches_classification(finding, classification)
    {
        return Err(SavingsProjectionError::EvidenceMismatch);
    }
    if currency != "USD" || period != BillingPeriod::Monthly {
        return Err(SavingsProjectionError::CurrencyMismatch);
    }
    if matches!(classification, Classification::NotEligible) {
        return Err(SavingsProjectionError::IneligibleFinding);
    }
    if matches!(classification, Classification::Priced { .. }) && !has_priced_evidence(finding) {
        return Err(SavingsProjectionError::EvidenceMismatch);
    }
    if matches!(classification, Classification::UnpricedHygiene)
        && !has_unpriced_hygiene_evidence(finding)
    {
        return Err(SavingsProjectionError::EvidenceMismatch);
    }
    validate_savings_amount(
        check,
        classification,
        finding.amount_basis(),
        amount,
        currency,
    )
}

#[cfg(not(inventory_verus))]
fn has_priced_evidence(finding: FindingView<'_>) -> bool {
    use crate::evidence::fact::{CoverageClass, ReasonCode};

    let envelope = finding.finding().envelope();
    envelope.coverage_class() == CoverageClass::Fresh
        && envelope.reason_code() == ReasonCode::None
        && matches!(
            envelope.amount_basis(),
            AmountBasis::Gross { .. } | AmountBasis::Incremental { .. }
        )
}

#[cfg(not(inventory_verus))]
fn has_unpriced_hygiene_evidence(finding: FindingView<'_>) -> bool {
    use crate::evidence::fact::{CoverageClass, ReasonCode};

    let envelope = finding.finding().envelope();
    matches!(
        (
            envelope.coverage_class(),
            envelope.reason_code(),
            envelope.amount_basis()
        ),
        (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        )
    )
}
#[cfg(not(inventory_verus))]
fn scope_matches_resource_account(finding: FindingView<'_>) -> bool {
    let context = finding.finding().selected_context();
    if context.eligibility() != Eligibility::Eligible {
        return false;
    }
    let ResourceScope::Known(scope) = context.scope() else {
        return false;
    };
    scope.as_bytes().strip_prefix(b"aws/") == Some(finding.resource().account.as_str().as_bytes())
}

#[cfg(not(inventory_verus))]
fn scope_matches_classification(finding: FindingView<'_>, classification: Classification) -> bool {
    if scope_matches_resource_account(finding) {
        return true;
    }
    let context = finding.finding().selected_context();
    matches!(
        classification,
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    ) && context.eligibility() == Eligibility::Unknown
        && context.scope() == ResourceScope::Unknown
}

#[cfg(not(inventory_verus))]
fn validate_savings_amount(
    check: CheckId,
    classification: Classification,
    basis: AmountBasis,
    amount: Option<&str>,
    currency: &str,
) -> Result<(), SavingsProjectionError> {
    match (check, classification, amount) {
        (CheckId::UnusedMetricStream, Classification::Priced { monthly_savings }, Some(text)) => {
            if currency != "USD" {
                return Err(SavingsProjectionError::CurrencyMismatch);
            }
            if monthly_savings <= 0 {
                return Err(SavingsProjectionError::AmountMismatch);
            }

            let expected = monthly_savings;
            if !amount_matches_micros(text, expected) {
                return Err(SavingsProjectionError::AmountMismatch);
            }
            match basis {
                AmountBasis::Gross { usd_micros } | AmountBasis::Incremental { usd_micros }
                    if u64::try_from(expected) == Ok(usd_micros) =>
                {
                    Ok(())
                }
                _ => Err(SavingsProjectionError::EvidenceMismatch),
            }
        }
        (CheckId::DormantDashboard, Classification::UnpricedHygiene, None)
        | (CheckId::DormantDashboard, Classification::NotAssessed(_), None)
        | (CheckId::UnusedMetricStream, Classification::NotAssessed(_), None) => Ok(()),
        _ => Err(SavingsProjectionError::UnexpectedAmount),
    }
}

#[cfg(not(inventory_verus))]
fn amount_matches_micros(text: &str, expected: i128) -> bool {
    if expected < 0 || text.starts_with('-') {
        return false;
    }
    let mut parts = text.split('.');
    let whole = match parts.next().and_then(|part| part.parse::<i128>().ok()) {
        Some(value) => value,
        None => return false,
    };
    let fraction = match parts.next() {
        Some(value) if value.len() <= 6 && value.bytes().all(|byte| byte.is_ascii_digit()) => {
            let mut padded = match value.parse::<i128>() {
                Ok(value) => value,
                Err(_) => return false,
            };
            for _ in value.len()..6 {
                padded = match padded.checked_mul(10) {
                    Some(value) => value,
                    None => return false,
                };
            }
            padded
        }
        Some(_) => return false,
        None => 0,
    };
    if parts.next().is_some() || whole < 0 {
        return false;
    }
    whole
        .checked_mul(1_000_000)
        .and_then(|value| value.checked_add(fraction))
        == Some(expected)
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    Dashboard,
    MetricStream,
}

impl ResourceKind {
    pub const fn aws_kind(self) -> &'static str {
        match self {
            ResourceKind::Dashboard => "AWS::CloudWatch::Dashboard",
            ResourceKind::MetricStream => "AWS::CloudWatch::MetricStream",
        }
    }
}

/// Proven per-resource evidence. Absent means unknown, never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchResourceEvidence {
    pub resource_kind: ResourceKind,
    /// Whole days since the last proven dashboard update; `None` means the
    /// observation interval is unavailable.
    pub last_update_days_ago: Option<i128>,
    /// Whole days since the last proven metric stream delivery; `None` means
    /// the observation interval is unavailable.
    pub last_delivery_days_ago: Option<i128>,
    /// Proven monthly metric updates the stream carries, in whole updates.
    pub monthly_metric_records: Option<i128>,
    /// Proven protection/retention blocks cleanup. `None` means the dependency
    /// gate is unknown and therefore blocks assessment.
    pub cleanup_protected_or_retained: Option<bool>,
}

/// Policy knobs: strict lookback windows per check and the monthly USD-micros
/// cost gate for the priced stream check.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchPolicy {
    pub dashboard_lookback_days: i128,
    pub stream_lookback_days: i128,
    pub stream_flag_threshold: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl CloudWatchPolicy {
    /// Conservative starting policy: 90-day dashboard lookback, 7-day stream
    /// delivery lookback, and a USD 100,000,000-micros monthly cost gate.
    pub const fn default_policy() -> Self {
        Self {
            dashboard_lookback_days: DASHBOARD_LOOKBACK_DAYS,
            stream_lookback_days: STREAM_LOOKBACK_DAYS,
            stream_flag_threshold: STREAM_THRESHOLD_USD_MICROS,
        }
    }
}

/// Metric-stream price in USD micros per thousand records, resolved only from
/// a matching AWS offer; resource, date, currency, unit, and offer bindings are
/// rechecked at the report boundary. Missing or mismatched offer evidence
/// remains unresolved instead of being interpreted as USD.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamRates {
    per_1000_records_month: Option<i128>,
    trusted_resolution: bool,
    #[cfg(not(inventory_verus))]
    resource_binding: Option<[u8; 32]>,
    #[cfg(not(inventory_verus))]
    rate_date: Option<PriceDate>,
    #[cfg(not(inventory_verus))]
    offer_binding: Option<[u8; 32]>,
    #[cfg(not(inventory_verus))]
    rate_instant: Option<PriceInstant>,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl StreamRates {
    /// No trusted offer was resolved. This is not a zero price.
    pub const fn unresolved() -> Self {
        Self {
            per_1000_records_month: None,
            trusted_resolution: false,
            #[cfg(not(inventory_verus))]
            resource_binding: None,
            #[cfg(not(inventory_verus))]
            rate_date: None,
            #[cfg(not(inventory_verus))]
            offer_binding: None,
            #[cfg(not(inventory_verus))]
            rate_instant: None,
        }
    }

    /// Synthetic rate for classifier tests and Verus classifier witnesses only;
    /// it is deliberately not bound to a resource or observation.
    #[cfg(any(test, inventory_verus))]
    pub(super) const fn resolved_for_test(per_1000_records_month: i128) -> Self {
        Self {
            per_1000_records_month: Some(per_1000_records_month),
            trusted_resolution: true,
            #[cfg(not(inventory_verus))]
            resource_binding: None,
            #[cfg(not(inventory_verus))]
            rate_date: None,
            #[cfg(not(inventory_verus))]
            offer_binding: None,
            #[cfg(not(inventory_verus))]
            rate_instant: None,
        }
    }

    /// Resolve one exact OnDemand MetricUpdate price for this resource, day,
    /// AWS region, USD currency, and CloudWatch product dimensions. `sku` is
    /// only a lookup selector: admissibility comes from the indexed product
    /// attributes, matching service/region, rate dimension, unit, source, and
    /// resource/time bindings. The price-list amount is converted from USD per
    /// update (ten-decimal scale) to USD micros per thousand updates.
    #[cfg(not(inventory_verus))]
    pub fn resolve(
        index: &PriceIndex,
        resource: &ResourceKey,
        sku: &str,
        dimension_code: &str,
        dimensions: &[(&str, &str)],
        observed_at_ms: u64,
    ) -> Self {
        let Some((date, at)) = observed_price_instant(observed_at_ms) else {
            return Self::unresolved();
        };
        let Ok(currency) = Currency::parse("USD") else {
            return Self::unresolved();
        };
        let Ok(publication_at) = PriceInstant::parse(index.publication_timestamp()) else {
            return Self::unresolved();
        };
        if index.partition() != Partition::Aws
            || resource.kind.as_str() != "AWS::CloudWatch::MetricStream"
            || index.source_date() != date
            || index.region() != &resource.region
            || !publication_time_available(
                publication_at.date() == date,
                publication_at.second_of_day(),
                at.second_of_day(),
            )
        {
            return Self::unresolved();
        }
        // Resolve the caller's symbol only when it names a product with the
        // required catalog dimensions. The symbol itself grants no authority.
        let Some(indexed_offer) = index.sku(sku, dimensions) else {
            return Self::unresolved();
        };
        if indexed_offer.product_family() != Some("Metrics")
            || !exact_product_dimension(dimensions, "regionCode", resource.region.as_str())
            || !exact_product_dimension(dimensions, "servicecode", "AmazonCloudWatch")
        {
            return Self::unresolved();
        }
        let candidates = [RateCandidate {
            sku,
            dimension_code,
        }];
        let query = ItemRateQuery {
            partition: index.partition(),
            region: &resource.region,
            service_code: "AmazonCloudWatch",
            dimensions,
            candidates: &candidates,
            term_attributes: &[],
            applicable_to: &[],
            term_type: "OnDemand",
            currency,
            at,
            tier: 0,
        };
        let Ok(resolved) = resolve_item_rate(index, query) else {
            return Self::unresolved();
        };
        let offer = resolved.offer();
        let rate = resolved.rate();
        if !std::ptr::eq(offer, indexed_offer)
            || rate.dimension_code() != dimension_code
            || rate.unit() != "MetricUpdate"
            || rate.amount().currency() != currency
            || !rate.begin_range().bytes().all(|byte| byte == b'0')
            || rate.end_range() != "Inf"
        {
            return Self::unresolved();
        }
        let scaled = rate.amount().scaled_units();
        if !flux_core::offer_amount_is_admissible(scaled) {
            return Self::unresolved();
        }
        let Some(per_1000_records_month) = scaled.checked_div(10) else {
            return Self::unresolved();
        };
        if per_1000_records_month != flux_core::monthly_rate_from_offer_amount(scaled)
            || per_1000_records_month.checked_mul(10) != Some(scaled)
        {
            return Self::unresolved();
        }
        let Some(offer_binding) = offer_binding(index, offer, rate, at) else {
            return Self::unresolved();
        };
        let Some(resource_binding) = resource_binding(resource) else {
            return Self::unresolved();
        };
        Self {
            per_1000_records_month: Some(per_1000_records_month),
            trusted_resolution: true,
            resource_binding: Some(resource_binding),
            rate_date: Some(date),
            offer_binding: Some(offer_binding),
            rate_instant: Some(at),
        }
    }

    #[cfg(not(inventory_verus))]
    fn is_bound_to(self, resource: &ResourceKey, observed_at_ms: u64) -> bool {
        let Some((date, at)) = observed_price_instant(observed_at_ms) else {
            return false;
        };
        self.trusted_resolution
            && self.per_1000_records_month.is_some()
            && self.resource_binding == resource_binding(resource)
            && self.rate_date == Some(date)
            && self.offer_binding.is_some()
            && self.rate_instant == Some(at)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) fn publication_time_available(
    same_utc_date: bool,
    publication_second_of_day: u32,
    observation_second_of_day: u32,
) -> bool {
    same_utc_date && publication_second_of_day <= observation_second_of_day
}

#[cfg(inventory_verus)]
verus! {
    pub proof fn publication_time_available_is_strictly_future_rejecting(
        same_utc_date: bool,
        publication_second_of_day: u32,
        observation_second_of_day: u32,
    )
        requires same_utc_date,
            publication_second_of_day > observation_second_of_day,
        ensures !publication_time_available(
            same_utc_date,
            publication_second_of_day,
            observation_second_of_day,
        ),
    {
        assert(publication_time_available(
            same_utc_date,
            publication_second_of_day,
            observation_second_of_day,
        ) == false);
    }
}

#[cfg(not(inventory_verus))]
fn exact_product_dimension(dimensions: &[(&str, &str)], key: &str, expected: &str) -> bool {
    let mut matching = dimensions.iter().filter(|(name, _)| *name == key);
    matching
        .next()
        .is_some_and(|(_, value)| *value == expected && matching.next().is_none())
}

fn offer_binding(
    index: &PriceIndex,
    offer: &SkuOffer,
    rate: &IndexedRate,
    at: PriceInstant,
) -> Option<[u8; 32]> {
    let mut matched = None;
    for (position, candidate) in offer.rates().iter().enumerate() {
        if !candidate.effective_interval().contains_instant(at)
            || candidate.term_type() != "OnDemand"
            || candidate.dimension_code() != rate.dimension_code()
            || candidate.amount().currency() != Currency::USD
            || candidate.unit() != "MetricUpdate"
            || !candidate.begin_range().bytes().all(|byte| byte == b'0')
            || candidate.end_range() != "Inf"
        {
            continue;
        }
        let metadata = offer.rate_metadata(position)?;
        if !metadata.term_attributes().is_empty() || !metadata.applies_to().is_empty() {
            return None;
        }
        if matched.is_some() {
            return None;
        }
        matched = Some(candidate);
    }
    let matched_rate = matched?;
    if !std::ptr::eq(matched_rate, rate) {
        return None;
    }
    let mut digest = Sha256::new();
    digest.update(index.source_sha256());
    let date = index.source_date();
    for value in [
        index.publication_timestamp().as_bytes(),
        date.year().to_be_bytes().as_slice(),
        date.month().to_be_bytes().as_slice(),
        date.day().to_be_bytes().as_slice(),
        index.region().as_str().as_bytes(),
        offer.sku().as_bytes(),
        offer.product_family()?.as_bytes(),
        rate.dimension_code().as_bytes(),
        rate.offer_term_code().as_bytes(),
        rate.unit().as_bytes(),
        rate.begin_range().as_bytes(),
        rate.end_range().as_bytes(),
        rate.amount().currency().code().as_slice(),
        rate.amount().scaled_units().to_be_bytes().as_slice(),
        b"aws".as_slice(),
        b"AmazonCloudWatch".as_slice(),
    ] {
        digest.update(u64::try_from(value.len()).ok()?.to_be_bytes());
        digest.update(value);
    }
    for (name, value) in offer.dimensions() {
        digest.update(u64::try_from(name.len()).ok()?.to_be_bytes());
        digest.update(name.as_bytes());
        digest.update(u64::try_from(value.len()).ok()?.to_be_bytes());
        digest.update(value.as_bytes());
    }
    Some(digest.finalize().into())
}

fn resource_binding(resource: &ResourceKey) -> Option<[u8; 32]> {
    let mut digest = Sha256::new();
    for value in [
        resource.account.as_str().as_bytes(),
        resource.region.as_str().as_bytes(),
        resource.kind.as_str().as_bytes(),
        resource.id.as_str().as_bytes(),
    ] {
        digest.update(u64::try_from(value.len()).ok()?.to_be_bytes());
        digest.update(value);
    }
    Some(digest.finalize().into())
}

#[cfg(not(inventory_verus))]
fn observed_price_instant(observed_at_ms: u64) -> Option<(PriceDate, PriceInstant)> {
    let days = i128::from(observed_at_ms / 86_400_000);
    let millis_within_day = observed_at_ms % 86_400_000;
    let shifted = days.checked_add(719_468)?;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.checked_sub(era.checked_mul(146_097)?)?;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era.checked_add(era.checked_mul(400)?)?;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i128::from(month <= 2);
    let date = PriceDate::new(
        u16::try_from(year).ok()?,
        u8::try_from(month).ok()?,
        u8::try_from(day).ok()?,
    )
    .ok()?;
    if date.year() > 9_999 {
        return None;
    }
    let hour = millis_within_day / 3_600_000;
    let minute = (millis_within_day % 3_600_000) / 60_000;
    let second = (millis_within_day % 60_000) / 1_000;
    let year = date.year();
    let month = date.month();
    let day = date.day();
    let mut timestamp = [b'0'; 20];
    *timestamp.get_mut(4)? = b'-';
    *timestamp.get_mut(7)? = b'-';
    *timestamp.get_mut(10)? = b'T';
    *timestamp.get_mut(13)? = b':';
    *timestamp.get_mut(16)? = b':';
    *timestamp.get_mut(19)? = b'Z';
    for (index, digit) in [year / 1_000, (year / 100) % 10, (year / 10) % 10, year % 10]
        .into_iter()
        .enumerate()
    {
        *timestamp.get_mut(index)? = b'0'.checked_add(u8::try_from(digit).ok()?)?;
    }
    write_two_digits(&mut timestamp, 5, u64::from(month))?;
    write_two_digits(&mut timestamp, 8, u64::from(day))?;
    write_two_digits(&mut timestamp, 11, hour)?;
    write_two_digits(&mut timestamp, 14, minute)?;
    write_two_digits(&mut timestamp, 17, second)?;
    let timestamp = std::str::from_utf8(&timestamp).ok()?;
    let at = PriceInstant::parse(timestamp).ok()?;
    Some((date, at))
}

#[cfg(not(inventory_verus))]
fn write_two_digits(timestamp: &mut [u8; 20], start: usize, value: u64) -> Option<()> {
    *timestamp.get_mut(start)? = b'0'.checked_add(u8::try_from(value / 10).ok()?)?;
    *timestamp.get_mut(start.checked_add(1)?)? =
        b'0'.checked_add(u8::try_from(value % 10).ok()?)?;
    Some(())
}

/// Errors while binding a classified CloudWatch result to the existing
/// report recommendation API.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SavingsProjectionError {
    #[error("too many CloudWatch savings candidates: {actual}, max {max}")]
    TooManyCandidates { actual: usize, max: usize },
    #[error("unable to allocate CloudWatch savings recommendations")]
    Allocation,
    #[error("invalid savings recommendation input: {0}")]
    InvalidInput(#[from] SavingsInputError),
    #[error("classified savings amount does not match supplied amount")]
    AmountMismatch,
    #[error("classified savings amount does not match the finding's USD evidence")]
    EvidenceMismatch,
    #[error("priced CloudWatch savings require USD evidence and currency")]
    CurrencyMismatch,
    #[error("finding is not bound to the requested CloudWatch check")]
    WrongCheckFinding,
    #[error("duplicate CloudWatch subject has conflicting recommendation evidence")]
    ConflictingDuplicate,
    #[error("classification and recommendation amount disagree")]
    UnexpectedAmount,
    #[error("ineligible finding cannot produce a recommendation")]
    IneligibleFinding,
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// The proven observation interval or record quantity is negative.
    InvalidQuantity,
    /// The resolved per-1,000-records rate is negative.
    InvalidRate,
    /// The per-1,000-records rate was not resolved.
    MissingRate,
    /// The required observation interval is unavailable.
    MissingObservation,
    /// The required monthly metric update quantity is unavailable.
    MissingRecordQuantity,
    /// The required protection or retention dependency is unavailable.
    MissingProtectionStatus,
    /// The account/dependency scope needed to bind the finding is unavailable.
    MissingDependencyScope,
    /// The configured lookback or threshold is invalid.
    InvalidPolicy,
    /// A required multiply would overflow i128.
    ArithmeticOverflow,
}

/// The outcome for one (check, resource) pair.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly cost recovered by deleting the unused stream.
    Priced { monthly_savings: i128 },
    /// Cost computed but strictly below the flag threshold.
    BelowThreshold { monthly_cost: i128 },
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// The resource does not exhibit this check's signal or kind.
    NotEligible,
    /// Hygiene flag with an explicit unpriced reason: the flagged resource
    /// carries no billing component, so cleanup guidance replaces pricing.
    UnpricedHygiene,
}

/// Deployed CloudWatch evidence and its observation/scope binding. The scope
/// must be the resource account's `aws/<account>` scope; absence is unknown.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug)]
pub struct CloudWatchAssessmentInput<'a> {
    pub check: CheckId,
    pub resource: &'a ResourceKey,
    pub evidence: CloudWatchResourceEvidence,
    pub policy: CloudWatchPolicy,
    pub rates: StreamRates,
    pub evidence_source: &'a [u8],
    pub evidence_reference: EvidenceReference,
    pub dependency_scope: Option<&'a [u8]>,
    pub observed_at_ms: u64,
    pub observation_period: u64,
}

/// Production result joining an AWS evidence observation to a real `Finding`.
/// The amount is derived from the classification, never supplied by a caller.
#[cfg(not(inventory_verus))]
#[derive(Debug)]
pub struct CloudWatchAssessment {
    check: CheckId,
    resource: ResourceKey,
    finding: Finding,
    classification: Classification,
    amount: Option<String>,
}

#[cfg(not(inventory_verus))]
#[derive(Debug, thiserror::Error)]
pub enum CloudWatchAssessmentError {
    #[error("CloudWatch resource key and evidence kind disagree")]
    ResourceKindMismatch,
    #[error("invalid CloudWatch finding evidence: {0}")]
    InvalidEvidence(#[from] FactError),
    #[error("priced CloudWatch amount cannot be represented as USD evidence")]
    AmountOutOfRange,
    #[error("unable to allocate CloudWatch amount evidence")]
    Allocation,
    #[error("unable to encode CloudWatch amount evidence")]
    AmountEncoding,
    #[error("CloudWatch assessment finding is absent from the supplied view")]
    FindingNotInView,
}

#[cfg(not(inventory_verus))]
impl CloudWatchAssessment {
    pub fn finding(&self) -> &Finding {
        &self.finding
    }

    pub fn resource(&self) -> &ResourceKey {
        &self.resource
    }

    pub fn classification(&self) -> Classification {
        self.classification
    }

    pub fn amount(&self) -> Option<&str> {
        self.amount.as_deref()
    }

    /// Bind this production assessment to its exact row in a real view.
    pub fn candidate<'a>(
        &'a self,
        view: &AssessmentView<'a>,
    ) -> Result<ClassifiedSavings<'a>, CloudWatchAssessmentError> {
        let finding = view
            .findings()
            .find(|finding| {
                finding.stable_id() == self.finding.stable_id()
                    && finding.resource() == &self.resource
                    && finding.finding() == &self.finding
            })
            .ok_or(CloudWatchAssessmentError::FindingNotInView)?;
        Ok(ClassifiedSavings {
            check: self.check,
            finding,
            classification: self.classification,
            amount: self.amount(),
            currency: "USD",
            period: BillingPeriod::Monthly,
        })
    }
}

#[cfg(not(inventory_verus))]
pub fn assess_cloudwatch_resource(
    input: CloudWatchAssessmentInput<'_>,
) -> Result<CloudWatchAssessment, CloudWatchAssessmentError> {
    if input.resource.kind.as_str() != input.evidence.resource_kind.aws_kind() {
        return Err(CloudWatchAssessmentError::ResourceKindMismatch);
    }
    let scope_known = input.dependency_scope.is_some_and(|scope| {
        scope.strip_prefix(b"aws/") == Some(input.resource.account.as_str().as_bytes())
    });
    let rates = if input.check == CheckId::UnusedMetricStream
        && !input
            .rates
            .is_bound_to(input.resource, input.observed_at_ms)
    {
        StreamRates::unresolved()
    } else {
        input.rates
    };
    let classification = if scope_known {
        classify(input.check, input.evidence, input.policy, rates)
    } else {
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    };
    let context = match input.dependency_scope {
        Some(scope) if scope_known => EvidenceContext::known(Eligibility::Eligible, scope)?,
        _ => EvidenceContext::unknown_scope(Eligibility::Unknown),
    };
    let (coverage, reason, basis) = assessment_envelope(classification, scope_known)?;
    let envelope = Envelope::new(context, coverage, reason, input.observed_at_ms, 1000, basis)?;
    let finding = Finding::new(
        input.check.as_str().as_bytes(),
        b"2",
        input.resource.id.as_str().as_bytes(),
        input.evidence_source,
        input.evidence_reference,
        input.observation_period,
        envelope,
    )?;
    let amount = match classification {
        Classification::Priced { monthly_savings } => Some(format_micros(monthly_savings)?),
        _ => None,
    };
    Ok(CloudWatchAssessment {
        check: input.check,
        resource: input.resource.clone(),
        finding,
        classification,
        amount,
    })
}

#[cfg(not(inventory_verus))]
fn assessment_envelope(
    classification: Classification,
    scope_known: bool,
) -> Result<
    (
        crate::evidence::fact::CoverageClass,
        ReasonCode,
        AmountBasis,
    ),
    CloudWatchAssessmentError,
> {
    use crate::evidence::fact::CoverageClass;

    match classification {
        Classification::Priced { monthly_savings } if scope_known => {
            let usd_micros = u64::try_from(monthly_savings)
                .map_err(|_| CloudWatchAssessmentError::AmountOutOfRange)?;
            Ok((
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Gross { usd_micros },
            ))
        }
        // Preserve measured cost; this classification never enters savings recommendations.
        Classification::BelowThreshold { monthly_cost } if scope_known => {
            let usd_micros = u64::try_from(monthly_cost)
                .map_err(|_| CloudWatchAssessmentError::AmountOutOfRange)?;
            Ok((
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Gross { usd_micros },
            ))
        }
        Classification::NotEligible if scope_known => Ok((
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::KnownZero,
        )),
        // Hygiene is assessed, but has no billing quantity. Absent is not zero.
        Classification::UnpricedHygiene if scope_known => Ok((
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        )),
        _ => Ok((
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        )),
    }
}

#[cfg(not(inventory_verus))]
fn format_micros(micros: i128) -> Result<String, CloudWatchAssessmentError> {
    if micros <= 0 {
        return Err(CloudWatchAssessmentError::AmountOutOfRange);
    }
    let mut amount = String::new();
    amount
        .try_reserve(64)
        .map_err(|_| CloudWatchAssessmentError::Allocation)?;
    let whole = micros / 1_000_000;
    let fraction = micros % 1_000_000;
    if fraction == 0 {
        write!(amount, "{whole}").map_err(|_| CloudWatchAssessmentError::AmountEncoding)?;
    } else {
        write!(amount, "{whole}.{fraction:06}")
            .map_err(|_| CloudWatchAssessmentError::AmountEncoding)?;
        let trimmed = amount.trim_end_matches('0').len();
        amount.truncate(trimmed);
    }
    Ok(amount)
}

/// Classify one CloudWatch resource against one check. Explicit protection or
/// retention blocks cleanup guidance; missing eligibility fails closed.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    check == CheckId::UnusedMetricStream
        && ev.resource_kind == ResourceKind::MetricStream
        && ev.cleanup_protected_or_retained == Some(false)
        && ev.last_delivery_days_ago == Some(8)
        && ev.monthly_metric_records == Some(1_000_000)
        && !rates.trusted_resolution ==>
        result == Classification::NotAssessed(NotAssessedReason::MissingRate),
    check == CheckId::DormantDashboard
        && ev.resource_kind == ResourceKind::Dashboard
        && ev.cleanup_protected_or_retained == None ==>
        result == Classification::NotAssessed(NotAssessedReason::MissingProtectionStatus),
    check == CheckId::DormantDashboard
        && ev.resource_kind == ResourceKind::Dashboard
        && ev.cleanup_protected_or_retained == Some(true) ==>
        result == Classification::NotEligible,
    check == CheckId::UnusedMetricStream
        && ev.resource_kind == ResourceKind::MetricStream
        && ev.cleanup_protected_or_retained == None ==>
        result == Classification::NotAssessed(NotAssessedReason::MissingProtectionStatus),
    check == CheckId::UnusedMetricStream
        && ev.resource_kind == ResourceKind::MetricStream
        && ev.cleanup_protected_or_retained == Some(true) ==>
        result == Classification::NotEligible,
    check == CheckId::DormantDashboard
        && ev.resource_kind == ResourceKind::Dashboard
        && ev.cleanup_protected_or_retained == Some(false)
        && ev.last_update_days_ago == Some(91)
        && policy.dashboard_lookback_days == 90 ==>
        result == Classification::UnpricedHygiene,
    check == CheckId::UnusedMetricStream
        && ev.resource_kind == ResourceKind::MetricStream
        && ev.cleanup_protected_or_retained == Some(false)
        && ev.last_delivery_days_ago == Some(8)
        && ev.monthly_metric_records == Some(1_000_000)
        && rates.trusted_resolution
        && rates.per_1000_records_month == Some(3_000_000)
        && policy.stream_lookback_days == 7
        && policy.stream_flag_threshold == 100_000_000 ==>
        result == (Classification::Priced { monthly_savings: 3_000_000_000 }),
    check == CheckId::UnusedMetricStream
        && ev.resource_kind == ResourceKind::MetricStream
        && ev.cleanup_protected_or_retained == Some(false)
        && ev.last_delivery_days_ago == Some(8)
        && policy.stream_lookback_days == 7
        && policy.stream_flag_threshold == 100_000_000
        && ev.monthly_metric_records == None ==>
        result == Classification::NotAssessed(NotAssessedReason::MissingRecordQuantity),
))]
pub fn classify(
    check: CheckId,
    ev: CloudWatchResourceEvidence,
    policy: CloudWatchPolicy,
    rates: StreamRates,
) -> Classification {
    if ev.resource_kind != check.resource_kind() {
        return Classification::NotEligible;
    }
    match ev.cleanup_protected_or_retained {
        Some(true) => return Classification::NotEligible,
        None => return Classification::NotAssessed(NotAssessedReason::MissingProtectionStatus),
        Some(false) => {}
    }
    match check {
        CheckId::DormantDashboard => classify_dormant_dashboard(ev, policy),
        CheckId::UnusedMetricStream => classify_unused_stream(ev, policy, rates),
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
fn classify_dormant_dashboard(
    ev: CloudWatchResourceEvidence,
    policy: CloudWatchPolicy,
) -> Classification {
    let days = match ev.last_update_days_ago {
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(days) => days,
    };
    if !flux_core::admissible_observation_days(days) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if !flux_core::admissible_lookback(policy.dashboard_lookback_days) {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    if !flux_core::dashboard_is_dormant(days, policy.dashboard_lookback_days) {
        return Classification::NotEligible;
    }
    Classification::UnpricedHygiene
}

#[cfg_attr(inventory_verus, verus_verify)]
fn classify_unused_stream(
    ev: CloudWatchResourceEvidence,
    policy: CloudWatchPolicy,
    rates: StreamRates,
) -> Classification {
    let days = match ev.last_delivery_days_ago {
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(days) => days,
    };
    if !flux_core::admissible_observation_days(days) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if !flux_core::admissible_lookback(policy.stream_lookback_days)
        || !flux_core::policy_threshold_is_admissible(policy.stream_flag_threshold)
    {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    if !flux_core::stream_is_dormant(days, policy.stream_lookback_days) {
        return Classification::NotEligible;
    }
    let records = match ev.monthly_metric_records {
        None => return Classification::NotAssessed(NotAssessedReason::MissingRecordQuantity),
        Some(records) if records < 0 => {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        Some(records) => records,
    };
    if !rates.trusted_resolution {
        return Classification::NotAssessed(NotAssessedReason::MissingRate);
    }
    match stream_monthly_cost(records, rates.per_1000_records_month) {
        Err(reason) => Classification::NotAssessed(reason),
        Ok(cost) => threshold_classification(cost, policy.stream_flag_threshold),
    }
}

/// Monthly USD-micros cost of proven metric updates: whole thousands of updates,
/// rounded up for a partial thousand. Overflow and unresolved or negative
/// rates are reported, never guessed.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    records >= 0 && rate == Some(3_000_000i128)
        && ((records / 1000) * 1000 == records)
        && records / 1000 <= i128::MAX / 3_000_000 ==>
        result == Ok(((records / 1000) * 3_000_000) as i128),
    records >= 0 && rate == Some(3_000_000i128)
        && ((records / 1000) * 1000 < records)
        && records / 1000 < i128::MAX / 3_000_000 ==>
        result == Ok((((records / 1000) + 1) * 3_000_000) as i128),
    records < 0 ==>
        result == Err(NotAssessedReason::InvalidQuantity),
    records >= 0 && rate == None ==>
        result == Err(NotAssessedReason::MissingRate),
    records >= 0 && rate == Some(-1i128) ==>
        result == Err(NotAssessedReason::InvalidRate),
    records >= 0 && rate == Some(3_000_000i128)
        && ((records / 1000) * 1000 == records)
        && records / 1000 > i128::MAX / 3_000_000 ==>
        result == Err(NotAssessedReason::ArithmeticOverflow),
    records >= 0 && rate == Some(3_000_000i128)
        && ((records / 1000) * 1000 < records)
        && records / 1000 >= i128::MAX / 3_000_000 ==>
        result == Err(NotAssessedReason::ArithmeticOverflow),
))]
pub(super) fn stream_monthly_cost(
    records: i128,
    rate: Option<i128>,
) -> Result<i128, NotAssessedReason> {
    if records < 0 {
        return Err(NotAssessedReason::InvalidQuantity);
    }
    let rate = match rate {
        None => return Err(NotAssessedReason::MissingRate),
        Some(rate) if rate < 0 => return Err(NotAssessedReason::InvalidRate),
        Some(rate) => rate,
    };
    let thousands = flux_core::monthly_record_units(records);
    thousands
        .checked_mul(rate)
        .ok_or(NotAssessedReason::ArithmeticOverflow)
}

/// The single threshold decision: a strictly positive monthly cost at or above
/// the threshold flags; anything else (below threshold, zero or negative) does
/// not, so a non-positive threshold can never turn a zero or a loss into a
/// savings claim.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    cost > 0 && cost >= threshold ==>
        result == (Classification::Priced { monthly_savings: cost }),
    !(cost > 0 && cost >= threshold) ==>
        result == (Classification::BelowThreshold { monthly_cost: cost }),
))]
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    if flux_core::stream_threshold_met(cost, threshold) {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}

#[cfg(test)]
mod tests;
