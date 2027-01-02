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
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wcloudwatch04/flux_core.rs"]
mod flux_core;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn check_resource_kind_spec(check: CheckId) -> ResourceKind {
        match check {
            CheckId::DormantDashboard => ResourceKind::Dashboard,
            CheckId::UnusedMetricStream => ResourceKind::MetricStream,
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn default_policy_spec() -> CloudWatchPolicy {
        CloudWatchPolicy {
            dashboard_lookback_days: 90i128,
            stream_lookback_days: 7i128,
            stream_flag_threshold: 100_000_000i128,
        }
    }

}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CheckId {
    DormantDashboard,
    UnusedMetricStream,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl CheckId {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == check_resource_kind_spec(self)))]
    #[must_use]
    pub const fn resource_kind(self) -> ResourceKind {
        match self {
            CheckId::DormantDashboard => ResourceKind::Dashboard,
            CheckId::UnusedMetricStream => ResourceKind::MetricStream,
        }
    }

    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn rule(self) -> &'static CloudWatchRule {
        match self {
            CheckId::DormantDashboard => &DASHBOARD_RULE,
            CheckId::UnusedMetricStream => &METRIC_STREAM_RULE,
        }
    }

    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        self.rule().id
    }
}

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

#[cfg(inventory_verus)]
verus! {
    const DASHBOARD_LOOKBACK_DAYS: i128 = 90;
    const STREAM_LOOKBACK_DAYS: i128 = 7;
    const STREAM_THRESHOLD_USD_MICROS: i128 = 100_000_000;
}

#[cfg(not(inventory_verus))]
const DASHBOARD_LOOKBACK_DAYS: i128 = 90;
#[cfg(not(inventory_verus))]
const STREAM_LOOKBACK_DAYS: i128 = 7;
#[cfg(not(inventory_verus))]
const STREAM_THRESHOLD_USD_MICROS: i128 = 100_000_000;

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
    let mut first_seen = crate::waste::live_consumer::FirstSeen::try_new(
        candidates.len(),
        SavingsProjectionError::Allocation,
    )?;
    for candidate in candidates {
        if let Some(previous) = first_seen.prior(
            (candidate.check.as_str(), candidate.finding.resource()),
            candidate,
        ) {
            reject_conflicting_projection(previous, candidate)?;
            continue;
        }
        if matches!(
            candidate.classification,
            Classification::NotEligible | Classification::BelowThreshold { .. }
        ) {
            continue;
        }
        push_projection(&mut recommendations, candidate)?;
    }
    Ok(recommendations)
}

fn reject_conflicting_projection<'a>(
    previous: &ClassifiedSavings<'a>,
    candidate: &ClassifiedSavings<'a>,
) -> Result<(), SavingsProjectionError> {
    if previous.finding.finding() == candidate.finding.finding()
        && previous.classification == candidate.classification
        && previous.amount == candidate.amount
        && previous.currency == candidate.currency
        && previous.period == candidate.period
    {
        return Ok(());
    }
    Err(SavingsProjectionError::ConflictingDuplicate)
}

fn push_projection<'a>(
    recommendations: &mut Vec<SavingsRecommendationInput<'a>>,
    candidate: &ClassifiedSavings<'a>,
) -> Result<(), SavingsProjectionError> {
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
    Ok(())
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
        && !has_unknown_coverage_evidence(finding)
    {
        return Err(SavingsProjectionError::EvidenceMismatch);
    }
    if matches!(classification, Classification::NotAssessed(_))
        && !has_unknown_coverage_evidence(finding)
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
fn has_unknown_coverage_evidence(finding: FindingView<'_>) -> bool {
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
                AmountBasis::Absent
                | AmountBasis::KnownZero
                | AmountBasis::Gross { .. }
                | AmountBasis::Incremental { .. }
                | AmountBasis::Uncertain { .. } => Err(SavingsProjectionError::EvidenceMismatch),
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
    let fraction = match parse_fraction(parts.next()) {
        Some(value) => value,
        None => return false,
    };
    if parts.next().is_some() || whole < 0 {
        return false;
    }
    whole
        .checked_mul(1_000_000)
        .and_then(|value| value.checked_add(fraction))
        == Some(expected)
}

fn parse_fraction(value: Option<&str>) -> Option<i128> {
    let Some(value) = value else {
        return Some(0);
    };
    if value.len() > 6 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let mut padded = match value.parse::<i128>() {
        Ok(resolved_value) => resolved_value,
        Err(_) => return None,
    };
    for _ in value.len()..6 {
        padded = padded.checked_mul(10)?;
    }
    Some(padded)
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    Dashboard,
    MetricStream,
}

impl ResourceKind {
    #[must_use]
    pub const fn aws_kind(self) -> &'static str {
        match self {
            ResourceKind::Dashboard => "AWS::CloudWatch::Dashboard",
            ResourceKind::MetricStream => "AWS::CloudWatch::MetricStream",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchResourceEvidence {
    pub resource_kind: ResourceKind,
    pub last_update_days_ago: Option<i128>,
    pub last_delivery_days_ago: Option<i128>,
    pub monthly_metric_records: Option<i128>,
    pub cleanup_protected_or_retained: Option<bool>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchPolicy {
    pub dashboard_lookback_days: i128,
    pub stream_lookback_days: i128,
    pub stream_flag_threshold: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl CloudWatchPolicy {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == default_policy_spec()))]
    #[must_use]
    pub fn default_policy() -> Self {
        Self {
            dashboard_lookback_days: 90,
            stream_lookback_days: 7,
            stream_flag_threshold: 100_000_000,
        }
    }
}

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

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn stream_rates_model(rates: StreamRates) -> (Option<i128>, bool) {
        (rates.per_1000_records_month, rates.trusted_resolution)
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn publication_time_available_spec(
        same_utc_date: bool,
        publication_second_of_day: u32,
        observation_second_of_day: u32,
    ) -> bool {
        same_utc_date && publication_second_of_day <= observation_second_of_day
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl StreamRates {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures stream_rates_model(result) == (None, false)))]
    #[must_use]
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

    #[cfg(any(test, inventory_verus))]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures stream_rates_model(result) == (Some(per_1000_records_month), true)))]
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

    #[cfg(not(inventory_verus))]
    #[must_use]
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
            || !rate.is_untiered()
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
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    same_utc_date && publication_second_of_day <= observation_second_of_day ==> result,
    !same_utc_date || publication_second_of_day > observation_second_of_day ==> !result,
))]
#[must_use]
pub fn publication_time_available(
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
        ensures !publication_time_available_spec(
            same_utc_date,
            publication_second_of_day,
            observation_second_of_day,
        ),
    {
        assert(!publication_time_available_spec(
            same_utc_date,
            publication_second_of_day,
            observation_second_of_day,
        ));
    }
}

#[cfg(not(inventory_verus))]
fn exact_product_dimension(dimensions: &[(&str, &str)], key: &str, expected: &str) -> bool {
    let mut matching = dimensions.iter().filter(|(name, _)| *name == key);
    matching
        .next()
        .is_some_and(|(_, value)| *value == expected && matching.next().is_none())
}

#[cfg(not(inventory_verus))]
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
            || !candidate.is_untiered()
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

#[cfg(not(inventory_verus))]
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
    let year_numerator = day_of_era
        .checked_sub(day_of_era / 1_460)?
        .checked_add(day_of_era / 36_524)?
        .checked_sub(day_of_era / 146_096)?;
    let year_of_era = year_numerator.checked_div(365)?;
    let mut year = year_of_era.checked_add(era.checked_mul(400)?)?;
    let year_days = 365i128
        .checked_mul(year_of_era)?
        .checked_add(year_of_era / 4)?
        .checked_sub(year_of_era / 100)?;
    let day_of_year = day_of_era.checked_sub(year_days)?;
    let month_prime = 5i128
        .checked_mul(day_of_year)?
        .checked_add(2)?
        .checked_div(153)?;
    let month_days = 153i128
        .checked_mul(month_prime)?
        .checked_add(2)?
        .checked_div(5)?;
    let day = day_of_year.checked_sub(month_days)?.checked_add(1)?;
    let month = month_prime.checked_add(if month_prime < 10 { 3 } else { -9 })?;
    year = year.checked_add(i128::from(month <= 2))?;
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
    let next_year = date.year();
    let next_month = date.month();
    let next_day = date.day();
    let mut timestamp = [b'0'; 20];
    *timestamp.get_mut(4)? = b'-';
    *timestamp.get_mut(7)? = b'-';
    *timestamp.get_mut(10)? = b'T';
    *timestamp.get_mut(13)? = b':';
    *timestamp.get_mut(16)? = b':';
    *timestamp.get_mut(19)? = b'Z';
    for (index, digit) in [
        next_year / 1_000,
        (next_year / 100) % 10,
        (next_year / 10) % 10,
        next_year % 10,
    ]
    .into_iter()
    .enumerate()
    {
        *timestamp.get_mut(index)? = b'0'.checked_add(u8::try_from(digit).ok()?)?;
    }
    write_two_digits(&mut timestamp, 5, u64::from(next_month))?;
    write_two_digits(&mut timestamp, 8, u64::from(next_day))?;
    write_two_digits(&mut timestamp, 11, hour)?;
    write_two_digits(&mut timestamp, 14, minute)?;
    write_two_digits(&mut timestamp, 17, second)?;
    let resolved_timestamp = std::str::from_utf8(&timestamp).ok()?;
    let at = PriceInstant::parse(resolved_timestamp).ok()?;
    Some((date, at))
}

#[cfg(not(inventory_verus))]
fn write_two_digits(timestamp: &mut [u8; 20], start: usize, value: u64) -> Option<()> {
    *timestamp.get_mut(start)? = b'0'.checked_add(u8::try_from(value / 10).ok()?)?;
    *timestamp.get_mut(start.checked_add(1)?)? =
        b'0'.checked_add(u8::try_from(value % 10).ok()?)?;
    Some(())
}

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

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingRate,
    MissingObservation,
    MissingRecordQuantity,
    MissingProtectionStatus,
    MissingDependencyScope,
    InvalidPolicy,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { monthly_cost: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
    UnpricedHygiene,
}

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
    read_fields! {
        borrow finding: &Finding;
        borrow resource: &ResourceKey;
        value classification: Classification;
    }

    #[must_use]
    pub fn amount(&self) -> Option<&str> {
        self.amount.as_deref()
    }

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
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context,
        coverage_class: coverage,
        reason_code: reason,
        observed_at_ms: input.observed_at_ms,
        confidence_permille: 1000,
        amount_basis: basis,
    })?;
    let finding = Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: input.check.as_str().as_bytes(),
        rule_version: b"2",
        subject_key: input.resource.id.as_str().as_bytes(),
        evidence_source: input.evidence_source,
        evidence_reference: input.evidence_reference,
        period: input.observation_period,
        envelope,
    })?;
    let amount = match classification {
        Classification::Priced { monthly_savings } => Some(format_micros(monthly_savings)?),
        Classification::BelowThreshold { .. }
        | Classification::NotAssessed(_)
        | Classification::NotEligible
        | Classification::UnpricedHygiene => None,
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
        Classification::UnpricedHygiene if scope_known => Ok((
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        )),
        Classification::Priced { .. }
        | Classification::BelowThreshold { .. }
        | Classification::NotAssessed(_)
        | Classification::NotEligible
        | Classification::UnpricedHygiene => Ok((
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
    crate::waste::decimal::write_micros(&mut amount, micros, crate::waste::decimal::Style::Compact)
        .map_err(|_| CloudWatchAssessmentError::AmountEncoding)?;
    Ok(amount)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    check == CheckId::DormantDashboard && ev.resource_kind != ResourceKind::Dashboard ==> result == Classification::NotEligible,
    check == CheckId::UnusedMetricStream && ev.resource_kind != ResourceKind::MetricStream ==> result == Classification::NotEligible,
    check == CheckId::DormantDashboard && ev.resource_kind == ResourceKind::Dashboard && ev.cleanup_protected_or_retained == Some(true) ==> result == Classification::NotEligible,
    check == CheckId::UnusedMetricStream && ev.resource_kind == ResourceKind::MetricStream && ev.cleanup_protected_or_retained == Some(true) ==> result == Classification::NotEligible,
    check == CheckId::DormantDashboard && ev.resource_kind == ResourceKind::Dashboard && ev.cleanup_protected_or_retained == None ==> result == Classification::NotAssessed(NotAssessedReason::MissingProtectionStatus),
    check == CheckId::UnusedMetricStream && ev.resource_kind == ResourceKind::MetricStream && ev.cleanup_protected_or_retained == None ==> result == Classification::NotAssessed(NotAssessedReason::MissingProtectionStatus),
    check == CheckId::DormantDashboard && ev.resource_kind == ResourceKind::Dashboard && ev.last_update_days_ago == Some(91i128) && ev.cleanup_protected_or_retained == Some(false) && policy.dashboard_lookback_days == 90i128 ==> result == Classification::UnpricedHygiene,
    check == CheckId::UnusedMetricStream && ev.resource_kind == ResourceKind::MetricStream && ev.last_delivery_days_ago == Some(8i128) && ev.monthly_metric_records == Some(1_000_000i128) && ev.cleanup_protected_or_retained == Some(false) && policy.stream_lookback_days == 7i128 && policy.stream_flag_threshold == 100_000_000i128 && !stream_rates_model(rates).1 ==> result == Classification::NotAssessed(NotAssessedReason::MissingRate),
    check == CheckId::UnusedMetricStream && ev.resource_kind == ResourceKind::MetricStream && ev.last_delivery_days_ago == Some(8i128) && ev.monthly_metric_records == None && ev.cleanup_protected_or_retained == Some(false) && policy.stream_lookback_days == 7i128 && policy.stream_flag_threshold == 100_000_000i128 ==> result == Classification::NotAssessed(NotAssessedReason::MissingRecordQuantity),
    check == CheckId::UnusedMetricStream && ev.resource_kind == ResourceKind::MetricStream && ev.last_delivery_days_ago == Some(8i128) && ev.monthly_metric_records == Some(34_000i128) && ev.cleanup_protected_or_retained == Some(false) && policy.stream_lookback_days == 7i128 && policy.stream_flag_threshold == 102_000_000i128 && stream_rates_model(rates).1 && stream_rates_model(rates).0 == Some(3_000_000i128) ==> result == (Classification::Priced { monthly_savings: 102_000_000i128 }),
    check == CheckId::UnusedMetricStream && ev.resource_kind == ResourceKind::MetricStream && ev.last_delivery_days_ago == Some(7i128) && ev.monthly_metric_records.is_some() && ev.cleanup_protected_or_retained == Some(false) && policy.stream_lookback_days == 7i128 && policy.stream_flag_threshold == 100_000_000i128 ==> result == Classification::NotEligible,
))]
#[must_use]
pub fn classify(
    check: CheckId,
    ev: CloudWatchResourceEvidence,
    policy: CloudWatchPolicy,
    rates: StreamRates,
) -> Classification {
    match (check, ev.resource_kind) {
        (CheckId::DormantDashboard, ResourceKind::Dashboard) => {
            if ev.cleanup_protected_or_retained == Some(true) {
                return Classification::NotEligible;
            }
            if ev.cleanup_protected_or_retained.is_none() {
                return Classification::NotAssessed(NotAssessedReason::MissingProtectionStatus);
            }
            classify_dormant_dashboard(ev, policy)
        }
        (CheckId::UnusedMetricStream, ResourceKind::MetricStream) => {
            if ev.cleanup_protected_or_retained == Some(true) {
                return Classification::NotEligible;
            }
            if ev.cleanup_protected_or_retained.is_none() {
                return Classification::NotAssessed(NotAssessedReason::MissingProtectionStatus);
            }
            classify_unused_stream(ev, policy, rates)
        }
        _ => Classification::NotEligible,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    ev.resource_kind == ResourceKind::Dashboard && ev.last_update_days_ago == Some(91i128) && ev.cleanup_protected_or_retained == Some(false) && policy.dashboard_lookback_days == 90i128 ==> result == Classification::UnpricedHygiene,
))]
fn classify_dormant_dashboard(
    ev: CloudWatchResourceEvidence,
    policy: CloudWatchPolicy,
) -> Classification {
    let days = match ev.last_update_days_ago {
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(days) => days,
    };
    if !flux_core::age_input_is_admissible(true, days, policy.dashboard_lookback_days) {
        let reason = if days < 0 {
            NotAssessedReason::InvalidQuantity
        } else {
            NotAssessedReason::InvalidPolicy
        };
        return Classification::NotAssessed(reason);
    }
    if !flux_core::dashboard_is_dormant(days, policy.dashboard_lookback_days) {
        return Classification::NotEligible;
    }
    Classification::UnpricedHygiene
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    ev.resource_kind == ResourceKind::MetricStream && ev.last_delivery_days_ago == Some(8i128) && ev.monthly_metric_records == Some(34_000i128) && ev.cleanup_protected_or_retained == Some(false) && policy.stream_lookback_days == 7i128 && policy.stream_flag_threshold == 102_000_000i128 && stream_rates_model(rates).1 && stream_rates_model(rates).0 == Some(3_000_000i128) ==> result == (Classification::Priced { monthly_savings: 102_000_000i128 }),
    ev.resource_kind == ResourceKind::MetricStream && ev.last_delivery_days_ago == Some(8i128) && ev.monthly_metric_records == Some(1_000_000i128) && ev.cleanup_protected_or_retained == Some(false) && policy.stream_lookback_days == 7i128 && policy.stream_flag_threshold == 100_000_000i128 && !stream_rates_model(rates).1 ==> result == Classification::NotAssessed(NotAssessedReason::MissingRate),
    ev.resource_kind == ResourceKind::MetricStream && ev.last_delivery_days_ago == Some(8i128) && ev.monthly_metric_records == None && ev.cleanup_protected_or_retained == Some(false) && policy.stream_lookback_days == 7i128 && policy.stream_flag_threshold == 100_000_000i128 ==> result == Classification::NotAssessed(NotAssessedReason::MissingRecordQuantity),
    ev.resource_kind == ResourceKind::MetricStream && ev.last_delivery_days_ago == Some(7i128) && policy.stream_lookback_days == 7i128 && policy.stream_flag_threshold == 100_000_000i128 ==> result == Classification::NotEligible,
))]
fn classify_unused_stream(
    ev: CloudWatchResourceEvidence,
    policy: CloudWatchPolicy,
    rates: StreamRates,
) -> Classification {
    let days = match ev.last_delivery_days_ago {
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(days) => days,
    };
    if !flux_core::age_input_is_admissible(true, days, policy.stream_lookback_days) {
        let reason = if days < 0 {
            NotAssessedReason::InvalidQuantity
        } else {
            NotAssessedReason::InvalidPolicy
        };
        return Classification::NotAssessed(reason);
    }
    if !flux_core::policy_threshold_is_admissible(policy.stream_flag_threshold) {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    if !flux_core::stream_is_dormant(days, policy.stream_lookback_days) {
        return Classification::NotEligible;
    }
    let records = match ev.monthly_metric_records {
        None => return Classification::NotAssessed(NotAssessedReason::MissingRecordQuantity),
        Some(records) if !flux_core::record_quantity_is_admissible(true, records) => {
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    records < 0 ==> result == Err(NotAssessedReason::InvalidQuantity),
    records >= 0 && rate == None ==> result == Err(NotAssessedReason::MissingRate),
    records >= 0 && rate == Some(-1i128) ==> result == Err(NotAssessedReason::InvalidRate),
    records == 0i128 && rate == Some(3_000_000i128) ==> result == Ok(0i128),
    records == 1i128 && rate == Some(3_000_000i128) ==> result == Ok(3_000_000i128),
    records == 1000i128 && rate == Some(3_000_000i128) ==> result == Ok(3_000_000i128),
    records == 1001i128 && rate == Some(3_000_000i128) ==> result == Ok(6_000_000i128),
    records == 34_000i128 && rate == Some(3_000_000i128) ==> result == Ok(102_000_000i128),
    records == 1_000_000i128 && rate == Some(3_000_000i128) ==> result == Ok(3_000_000_000i128),
    records == i128::MAX && rate == Some(i128::MAX) ==> result == Err(NotAssessedReason::ArithmeticOverflow),
))]
pub(super) fn stream_monthly_cost(
    records: i128,
    rate: Option<i128>,
) -> Result<i128, NotAssessedReason> {
    if records < 0 {
        return Err(NotAssessedReason::InvalidQuantity);
    }
    let inner_rate = match rate {
        None => return Err(NotAssessedReason::MissingRate),
        Some(present_rate) if present_rate < 0 => return Err(NotAssessedReason::InvalidRate),
        Some(present_rate) => present_rate,
    };
    let thousands = flux_core::monthly_record_units(records);
    thousands
        .checked_mul(inner_rate)
        .ok_or(NotAssessedReason::ArithmeticOverflow)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (if cost > 0 && cost >= threshold
        { Classification::Priced { monthly_savings: cost } }
        else { Classification::BelowThreshold { monthly_cost: cost } }),
    !(cost > 0 && cost >= threshold) ==>
        result == (Classification::BelowThreshold { monthly_cost: cost }),
))]
#[must_use]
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
