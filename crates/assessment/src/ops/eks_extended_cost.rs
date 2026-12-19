use crate::ops::calendar::CalendarDate;
use crate::ops::eks_exposure::{
    EksExposure, EksExposureAssessment, assess_eks_exposure_with_dates,
};
use crate::ops::eks_lifecycle::{EksMilestone, EksVersion};
use crate::prices::p01::{
    Currency, DecimalScaled, Money, PriceDate, PriceError, Unit, UsageQuantity, price_quantity,
};
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::rate::{RateQuery, ResolvedRate, resolve_rate};
use inventory_core::inventory::{
    EpochMillis, Region, ResourceKey, ResourceKeyHash, ScopeKey, ScopeOutcome,
};
use thiserror::Error;

mod decision;
pub use decision::CostConclusion;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum CostInputError {
    #[error("billing period must have a positive duration")]
    InvalidBillingPeriod,
    #[error("EKS extended-support interval is invalid")]
    InvalidSupportPeriod,
    #[error("the rate query must use an hourly rate")]
    RateUnitMismatch,
    #[error("regional EKS rate lookup failed or did not match the requested evidence")]
    RateResolution,
    #[error("billing interval cannot be represented as a decimal number of hours")]
    InexactHours,
    #[error("extended-support cost arithmetic overflowed or was inexact")]
    Arithmetic(#[from] PriceError),
    #[error("EKS support interval is outside the supported nonnegative UTC range")]
    SupportDateOutOfRange,
    #[error("EKS cost evidence is not bound to a valid cluster identity and lifecycle scope")]
    InvalidClusterIdentity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EksClusterIdentity {
    key: ResourceKey,
    version: EksVersion,
}

impl EksClusterIdentity {
    pub fn new(key: ResourceKey, version: EksVersion) -> Result<Self, CostInputError> {
        if key.kind.as_str() != "AWS::EKS::Cluster" {
            return Err(CostInputError::InvalidClusterIdentity);
        }
        Ok(Self { key, version })
    }

    pub const fn key(&self) -> &ResourceKey {
        &self.key
    }
    pub const fn version(&self) -> EksVersion {
        self.version
    }
    pub fn key_hash(&self) -> ResourceKeyHash {
        self.key.digest()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoverageProvenance<'a> {
    scope: &'a ScopeKey,
    cluster_hash: ResourceKeyHash,
    outcome: ScopeOutcome,
    source: &'a [u8],
}

impl<'a> CoverageProvenance<'a> {
    pub fn new(
        scope: &'a ScopeKey,
        cluster: &EksClusterIdentity,
        outcome: ScopeOutcome,
        source: &'a [u8],
    ) -> Self {
        Self {
            scope,
            cluster_hash: cluster.key.digest(),
            outcome,
            source,
        }
    }

    pub const fn scope(self) -> &'a ScopeKey {
        self.scope
    }
    pub const fn cluster_hash(self) -> ResourceKeyHash {
        self.cluster_hash
    }
    pub const fn outcome(self) -> ScopeOutcome {
        self.outcome
    }
    pub const fn source(self) -> &'a [u8] {
        self.source
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BillingPeriod {
    start: EpochMillis,
    end: EpochMillis,
}

impl BillingPeriod {
    pub fn new(start: EpochMillis, end: EpochMillis) -> Result<Self, CostInputError> {
        if start.value() >= end.value() {
            return Err(CostInputError::InvalidBillingPeriod);
        }
        Ok(Self { start, end })
    }

    pub const fn start(self) -> EpochMillis {
        self.start
    }
    pub const fn end(self) -> EpochMillis {
        self.end
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateProvenance<'a> {
    region: &'a Region,
    sku: &'a str,
    term_type: &'a str,
    dimension_code: &'a str,
    dimensions: &'a [(&'a str, &'a str)],
    tier: u64,
    currency: Currency,
    evaluated_at: PriceInstant,
    effective_start: PriceInstant,
    effective_end: Option<PriceInstant>,
    rate_date: PriceDate,
    source_sha256: [u8; 32],
}

impl<'a> RateProvenance<'a> {
    pub const fn region(&self) -> &'a Region {
        self.region
    }
    pub const fn sku(&self) -> &'a str {
        self.sku
    }
    pub const fn term_type(&self) -> &'a str {
        self.term_type
    }
    pub const fn dimension_code(&self) -> &'a str {
        self.dimension_code
    }
    pub const fn dimensions(&self) -> &'a [(&'a str, &'a str)] {
        self.dimensions
    }
    pub const fn tier(&self) -> u64 {
        self.tier
    }
    pub const fn currency(&self) -> Currency {
        self.currency
    }
    pub const fn evaluated_at(&self) -> PriceInstant {
        self.evaluated_at
    }
    pub const fn effective_start(&self) -> PriceInstant {
        self.effective_start
    }
    pub const fn effective_end(&self) -> Option<PriceInstant> {
        self.effective_end
    }
    pub const fn rate_date(&self) -> PriceDate {
        self.rate_date
    }
    pub const fn source_sha256(&self) -> &[u8; 32] {
        &self.source_sha256
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CostEstimate<'a> {
    conclusion: CostConclusion,
    amount: Option<Money>,
    billable_millis: Option<i64>,
    rate_provenance: Option<RateProvenance<'a>>,
    coverage: CoverageProvenance<'a>,
}

impl<'a> CostEstimate<'a> {
    pub const fn conclusion(&self) -> CostConclusion {
        self.conclusion
    }
    pub const fn amount(&self) -> Option<Money> {
        self.amount
    }
    pub const fn billable_millis(&self) -> Option<i64> {
        self.billable_millis
    }
    pub const fn rate_date(&self) -> Option<PriceDate> {
        match self.rate_provenance {
            Some(rate) => Some(rate.rate_date()),
            None => None,
        }
    }
    pub const fn rate_source_digest(&self) -> Option<[u8; 32]> {
        match self.rate_provenance {
            Some(rate) => Some(*rate.source_sha256()),
            None => None,
        }
    }
    pub const fn rate_provenance(&self) -> Option<RateProvenance<'a>> {
        self.rate_provenance
    }
    pub const fn coverage(&self) -> ScopeOutcome {
        self.coverage.outcome()
    }
    pub const fn coverage_provenance(&self) -> CoverageProvenance<'a> {
        self.coverage
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExtendedCostEvidence<'a> {
    pub region: &'a Region,
    pub cluster: &'a EksClusterIdentity,
    pub exposure: EksExposure,
    pub period: BillingPeriod,
    pub coverage: CoverageProvenance<'a>,
    pub rate_query: RateQuery<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EksExtendedSupportCostInput<'a> {
    pub cluster: &'a EksClusterIdentity,
    pub release_date: Option<CalendarDate>,
    pub milestones: &'a [EksMilestone],
    pub assessment_date: CalendarDate,
    pub period: BillingPeriod,
    pub coverage: CoverageProvenance<'a>,
    pub rate_query: RateQuery<'a>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EksExtendedSupportAssessment<'a> {
    pub lifecycle: Option<EksExposureAssessment>,
    pub cost: CostEstimate<'a>,
}

#[cfg_attr(flux, flux::sig(fn(start: i64, end: i64) -> bool[start >= 0 && end > start]))]
fn valid_support_period(start: i64, end: i64) -> bool {
    start >= 0 && end > start
}

#[derive(Clone, Copy)]
struct Overlap {
    start: i64,
    end: i64,
}

fn overlap(
    period: BillingPeriod,
    support_start: EpochMillis,
    support_end: EpochMillis,
) -> Result<Option<Overlap>, CostInputError> {
    if !valid_support_period(support_start.value(), support_end.value()) {
        return Err(CostInputError::InvalidSupportPeriod);
    }
    let interval = decision::intersect(
        period.start.value(),
        period.end.value(),
        support_start.value(),
        support_end.value(),
    );
    if interval.is_some_and(|value| value.start < 0 || value.end <= value.start) {
        return Err(CostInputError::InvalidSupportPeriod);
    }
    Ok(interval.map(|value| Overlap {
        start: value.start,
        end: value.end,
    }))
}

fn hours_quantity(millis: i64) -> Result<UsageQuantity, CostInputError> {
    let units = decision::scaled_hours(millis).ok_or(CostInputError::InexactHours)?;
    let scaled = DecimalScaled::from_scaled(units);
    Ok(UsageQuantity::new(Unit::Hours, scaled)?)
}

fn unknown<'a>(coverage: CoverageProvenance<'a>) -> CostEstimate<'a> {
    CostEstimate {
        conclusion: CostConclusion::Unknown,
        amount: None,
        billable_millis: None,
        rate_provenance: None,
        coverage,
    }
}

fn no_charge<'a>(coverage: CoverageProvenance<'a>) -> CostEstimate<'a> {
    CostEstimate {
        conclusion: CostConclusion::NoCharge,
        amount: None,
        billable_millis: Some(0),
        rate_provenance: None,
        coverage,
    }
}

fn assessment_fallback<'a>(
    admitted: bool,
    support_overlaps: bool,
    rate_usable: bool,
    coverage: CoverageProvenance<'a>,
) -> CostEstimate<'a> {
    match decision::assessment_decision(admitted, support_overlaps, rate_usable) {
        CostConclusion::NoCharge => no_charge(coverage),
        CostConclusion::Estimated | CostConclusion::Unknown => unknown(coverage),
    }
}

fn date_epoch_millis(date: CalendarDate) -> Option<EpochMillis> {
    let midnight = date.midnight().assume_utc();
    let millis = midnight.unix_timestamp_nanos().checked_div(1_000_000)?;
    EpochMillis::new(i64::try_from(millis).ok()?).ok()
}

fn extended_support_start(standard_end: CalendarDate) -> Result<EpochMillis, CostInputError> {
    let date = standard_end
        .next_day()
        .ok_or(CostInputError::SupportDateOutOfRange)?;
    date_epoch_millis(date).ok_or(CostInputError::SupportDateOutOfRange)
}

fn extended_support_end(inclusive_end: CalendarDate) -> Result<EpochMillis, CostInputError> {
    let exclusive_end = inclusive_end
        .next_day()
        .ok_or(CostInputError::SupportDateOutOfRange)?;
    date_epoch_millis(exclusive_end).ok_or(CostInputError::SupportDateOutOfRange)
}

fn instant_epoch_millis(instant: PriceInstant) -> Option<i64> {
    let date = instant.date();
    if instant.second_of_day() >= 86_400 {
        return None;
    }
    let midnight = time::Date::from_calendar_date(
        i32::from(date.year()),
        time::Month::try_from(date.month()).ok()?,
        date.day(),
    )
    .ok()?
    .midnight()
    .assume_utc()
    .unix_timestamp();
    let second = i64::from(instant.second_of_day());
    midnight
        .checked_mul(1_000)?
        .checked_add(second.checked_mul(1_000)?)
}

fn resolve_rate_for_extended_support<'a>(
    index: &'a PriceIndex,
    region: &Region,
    query: RateQuery<'_>,
) -> Result<ResolvedRate<'a>, CostInputError> {
    if query.region != region || index.region() != region {
        return Err(CostInputError::RateResolution);
    }
    let resolved = resolve_rate(index, query).map_err(|_| CostInputError::RateResolution)?;
    if resolved.rate().as_rate().is_none() {
        return Err(CostInputError::RateUnitMismatch);
    }
    if resolved.rate().amount().currency() != query.currency {
        return Err(CostInputError::RateUnitMismatch);
    }
    Ok(resolved)
}

fn estimate_known_extended<'a>(
    rate: ResolvedRate<'_>,
    query: RateQuery<'a>,
    overlap: Overlap,
    coverage: CoverageProvenance<'a>,
) -> Result<CostEstimate<'a>, CostInputError> {
    let millis = overlap
        .end
        .checked_sub(overlap.start)
        .ok_or(CostInputError::InvalidBillingPeriod)?;
    let quantity = hours_quantity(millis)?;
    let indexed = rate.rate();
    let scalar_rate = indexed.as_rate().ok_or(CostInputError::RateUnitMismatch)?;
    let effective = indexed.effective_interval();
    let amount = price_quantity(scalar_rate, quantity)?.amount();
    let provenance = RateProvenance {
        region: query.region,
        sku: query.sku,
        term_type: query.term_type,
        dimension_code: query.dimension_code,
        dimensions: query.dimensions,
        tier: query.tier,
        currency: query.currency,
        evaluated_at: query.at,
        effective_start: effective.starts_at(),
        effective_end: effective.ends_at(),
        rate_date: scalar_rate.rate_date(),
        source_sha256: *rate.source().source_sha256(),
    };
    Ok(CostEstimate {
        conclusion: CostConclusion::Estimated,
        amount: Some(amount),
        billable_millis: Some(millis),
        rate_provenance: Some(provenance),
        coverage,
    })
}

pub fn assess_eks_extended_support_cost<'a>(
    index: &PriceIndex,
    input: EksExtendedSupportCostInput<'a>,
) -> Result<EksExtendedSupportAssessment<'a>, CostInputError> {
    let lifecycle = assess_eks_exposure_with_dates(
        &input.cluster.version(),
        input.release_date,
        input.milestones,
        input.assessment_date,
    );
    let coverage = input.coverage;
    let cost = estimate_eks_extended_cost(
        index,
        ExtendedCostEvidence {
            region: &input.cluster.key().region,
            cluster: input.cluster,
            exposure: lifecycle.exposure,
            period: input.period,
            coverage,
            rate_query: input.rate_query,
        },
    )?;
    Ok(EksExtendedSupportAssessment {
        lifecycle: Some(lifecycle),
        cost,
    })
}

fn validate_cluster_scope(evidence: &ExtendedCostEvidence<'_>) -> Result<(), CostInputError> {
    let scope = evidence.coverage.scope();
    let cluster_key = evidence.cluster.key();
    if evidence.coverage.cluster_hash() != evidence.cluster.key_hash()
        || scope.account() != &cluster_key.account
        || scope.region() != &cluster_key.region
        || scope.region() != evidence.region
        || scope.service().as_str() != "eks"
        || scope.operation().as_str() != "DescribeCluster"
        || scope.parent() != Some(cluster_key)
        || evidence.region != &cluster_key.region
        || scope.branch().is_some()
        || scope.context().is_some()
    {
        return Err(CostInputError::InvalidClusterIdentity);
    }
    Ok(())
}

fn evidence_is_admitted(index: &PriceIndex, evidence: &ExtendedCostEvidence<'_>) -> bool {
    let scope = evidence.coverage.scope();
    let cluster_key = evidence.cluster.key();
    decision::estimate_admitted(
        evidence.coverage.outcome() == ScopeOutcome::Complete,
        !evidence.coverage.source().is_empty()
            && evidence.coverage.cluster_hash() == evidence.cluster.key_hash(),
        scope.service().as_str() == "eks" && scope.operation().as_str() == "DescribeCluster",
        scope.account() == &cluster_key.account
            && scope.region() == &cluster_key.region
            && scope.parent() == Some(cluster_key)
            && scope.branch().is_none()
            && scope.context().is_none(),
        evidence.region == evidence.rate_query.region,
        index.region() == evidence.region,
        evidence.period.start.value() < evidence.period.end.value(),
    )
}

enum SupportWindow {
    Chargeable(EpochMillis, EpochMillis),
    NoCharge,
    Unknown,
}

fn support_window(
    exposure: EksExposure,
    period: BillingPeriod,
) -> Result<SupportWindow, CostInputError> {
    match exposure {
        EksExposure::ExtendedSupport {
            standard_support_end,
            extended_support_end: inclusive_end,
        }
        | EksExposure::EndOfSupport {
            standard_support_end,
            extended_support_end: inclusive_end,
        } => {
            let start = extended_support_start(standard_support_end)?;
            let end = extended_support_end(inclusive_end)?;
            if end.value() <= start.value() {
                return Err(CostInputError::InvalidSupportPeriod);
            }
            Ok(SupportWindow::Chargeable(start, end))
        }
        EksExposure::StandardSupport {
            standard_support_end,
        } => {
            let start = extended_support_start(standard_support_end)?;
            Ok(if period.end.value() <= start.value() {
                SupportWindow::NoCharge
            } else {
                SupportWindow::Unknown
            })
        }
        EksExposure::Unknown(_) => Ok(SupportWindow::Unknown),
    }
}

fn estimate_resolved_overlap<'a>(
    index: &PriceIndex,
    evidence: ExtendedCostEvidence<'a>,
    overlap: Overlap,
) -> Result<CostEstimate<'a>, CostInputError> {
    let resolved =
        match resolve_rate_for_extended_support(index, evidence.region, evidence.rate_query) {
            Ok(resolved) => resolved,
            Err(_) => return Ok(assessment_fallback(true, true, false, evidence.coverage)),
        };
    let effective = resolved.rate().effective_interval();
    let effective_start = instant_epoch_millis(effective.starts_at());
    let effective_end = effective.ends_at().and_then(instant_epoch_millis);
    let evaluated_at = instant_epoch_millis(evidence.rate_query.at);
    let rate_usable = resolved.rate().as_rate().is_some()
        && resolved.rate().amount().currency() == evidence.rate_query.currency
        && effective_start.is_some_and(|start| start <= overlap.start)
        && effective_end.is_none_or(|end| end >= overlap.end)
        && evaluated_at.is_some_and(|at| at <= overlap.start)
        && matches!((evaluated_at, effective_start), (Some(at), Some(start)) if at >= start);
    let selected = decision::assessment_decision(true, true, rate_usable);
    match selected {
        CostConclusion::Estimated => {
            estimate_known_extended(resolved, evidence.rate_query, overlap, evidence.coverage)
        }
        CostConclusion::NoCharge => Ok(no_charge(evidence.coverage)),
        CostConclusion::Unknown => Ok(unknown(evidence.coverage)),
    }
}

pub fn estimate_eks_extended_cost<'a>(
    index: &PriceIndex,
    evidence: ExtendedCostEvidence<'a>,
) -> Result<CostEstimate<'a>, CostInputError> {
    validate_cluster_scope(&evidence)?;
    let admitted = evidence_is_admitted(index, &evidence);
    if !admitted {
        return Ok(assessment_fallback(false, true, true, evidence.coverage));
    }
    let (support_start, support_end) = match support_window(evidence.exposure, evidence.period)? {
        SupportWindow::Chargeable(start, end) => (start, end),
        SupportWindow::NoCharge => {
            return Ok(assessment_fallback(true, false, true, evidence.coverage));
        }
        SupportWindow::Unknown => {
            return Ok(assessment_fallback(true, true, false, evidence.coverage));
        }
    };
    let Some(overlap) = overlap(evidence.period, support_start, support_end)? else {
        return Ok(assessment_fallback(true, false, true, evidence.coverage));
    };
    estimate_resolved_overlap(index, evidence, overlap)
}
