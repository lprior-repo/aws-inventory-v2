use crate::prices::p01::{Currency, DecimalScaled, Money, PriceDate, PriceError};
use thiserror::Error;

mod decision;
pub use decision::{
    CoverageStatus, MAX_CE_AMOUNT_BYTES, MAX_CE_DIMENSIONS, MAX_CE_GROUPS_PER_PERIOD,
    MAX_CE_METRICS_PER_GROUP, MAX_CE_PERIODS, amount_bytes_within_limit,
    dimension_count_within_limit, group_count_within_limit, metric_count_within_limit,
    period_count_within_limit,
};
pub const MAX_CE_SOURCE_ID_BYTES: usize = 256;
pub const MAX_CE_DIMENSION_NAME_BYTES: usize = 64;
pub const MAX_CE_GROUP_VALUE_BYTES: usize = 256;
pub const MAX_CE_METRIC_NAME_BYTES: usize = 64;
pub const MAX_CE_CONTINUATION_BYTES: usize = 4096;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DimensionKind {
    Service,
    Region,
    Location,
    Scope,
    SubscriptionId,
    ResourceId,
    BillingEntity,
    BillingPeriod,
    InvoicingEntity,
    UsageType,
    Operation,
    AvailabilityZone,
    InstanceType,
    LinkedAccount,
    LinkedAccountName,
    RecordType,
    PurchaseType,
    OperatingSystem,
    Tenancy,
    Platform,
    DatabaseEngine,
    InstanceTypeFamily,
    LegalEntity,
    DeploymentOption,
    DatabaseEdition,
    CacheEngine,
    RightsizingType,
    SavingsPlanType,
    SavingsPlanArn,
    PaymentOption,
    ReservationId,
    Tag,
    CostCategory,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CeDimension<'a> {
    kind: DimensionKind,
    name: &'a str,
    key: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum CeDimensionError {
    #[error("Cost Explorer dimension name is empty or exceeds its byte limit")]
    InvalidName,
    #[error("Cost Explorer tag or cost-category dimension requires a key")]
    MissingKey,
    #[error("Cost Explorer tag or cost-category key is empty or exceeds its byte limit")]
    InvalidKey,
}

impl<'a> CeDimension<'a> {
    pub fn parse(name: &'a str) -> Result<Self, CeDimensionError> {
        if !valid_label(name, MAX_CE_DIMENSION_NAME_BYTES) {
            return Err(CeDimensionError::InvalidName);
        }
        let kind = match name {
            "SERVICE" => DimensionKind::Service,
            "REGION" => DimensionKind::Region,
            "LOCATION" => DimensionKind::Location,
            "SCOPE" => DimensionKind::Scope,
            "SUBSCRIPTION_ID" => DimensionKind::SubscriptionId,
            "RESOURCE_ID" => DimensionKind::ResourceId,
            "BILLING_ENTITY" => DimensionKind::BillingEntity,
            "BILLING_PERIOD" => DimensionKind::BillingPeriod,
            "INVOICING_ENTITY" => DimensionKind::InvoicingEntity,
            "USAGE_TYPE" => DimensionKind::UsageType,
            "OPERATION" => DimensionKind::Operation,
            "AZ" => DimensionKind::AvailabilityZone,
            "INSTANCE_TYPE" => DimensionKind::InstanceType,
            "LINKED_ACCOUNT" => DimensionKind::LinkedAccount,
            "LINKED_ACCOUNT_NAME" => DimensionKind::LinkedAccountName,
            "RECORD_TYPE" => DimensionKind::RecordType,
            "PURCHASE_TYPE" => DimensionKind::PurchaseType,
            "OPERATING_SYSTEM" => DimensionKind::OperatingSystem,
            "TENANCY" => DimensionKind::Tenancy,
            "PLATFORM" => DimensionKind::Platform,
            "DATABASE_ENGINE" => DimensionKind::DatabaseEngine,
            "INSTANCE_TYPE_FAMILY" => DimensionKind::InstanceTypeFamily,
            "LEGAL_ENTITY" => DimensionKind::LegalEntity,
            "DEPLOYMENT_OPTION" => DimensionKind::DeploymentOption,
            "DATABASE_EDITION" => DimensionKind::DatabaseEdition,
            "CACHE_ENGINE" => DimensionKind::CacheEngine,
            "RIGHTSIZING_TYPE" => DimensionKind::RightsizingType,
            "SAVINGS_PLAN_TYPE" => DimensionKind::SavingsPlanType,
            "SAVINGS_PLAN_ARN" => DimensionKind::SavingsPlanArn,
            "PAYMENT_OPTION" => DimensionKind::PaymentOption,
            "RESERVATION_ID" => DimensionKind::ReservationId,
            "TAG" | "COST_CATEGORY" => return Err(CeDimensionError::MissingKey),
            _ => DimensionKind::Other,
        };
        Ok(Self {
            kind,
            name,
            key: None,
        })
    }

    pub fn tag(key: &'a str) -> Result<Self, CeDimensionError> {
        Self::custom(DimensionKind::Tag, "TAG", key)
    }

    pub fn cost_category(key: &'a str) -> Result<Self, CeDimensionError> {
        Self::custom(DimensionKind::CostCategory, "COST_CATEGORY", key)
    }

    fn custom(kind: DimensionKind, name: &'a str, key: &'a str) -> Result<Self, CeDimensionError> {
        if !valid_label(key, MAX_CE_GROUP_VALUE_BYTES) {
            return Err(CeDimensionError::InvalidKey);
        }
        Ok(Self {
            kind,
            name,
            key: Some(key),
        })
    }

    pub const fn kind(self) -> DimensionKind {
        self.kind
    }

    pub const fn name(self) -> &'a str {
        self.name
    }

    pub const fn key(self) -> Option<&'a str> {
        self.key
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CeMetric {
    BlendedCost,
    UnblendedCost,
    AmortizedCost,
    NetAmortizedCost,
    NetUnblendedCost,
}

impl CeMetric {
    pub const fn name(self) -> &'static str {
        match self {
            Self::BlendedCost => "BlendedCost",
            Self::UnblendedCost => "UnblendedCost",
            Self::AmortizedCost => "AmortizedCost",
            Self::NetAmortizedCost => "NetAmortizedCost",
            Self::NetUnblendedCost => "NetUnblendedCost",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CeResponse<'a> {
    pub source_id: &'a str,
    pub results_by_time: &'a [CeResultByTime<'a>],
    pub next_page_token: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CeResultByTime<'a> {
    pub period: CeRawPeriod<'a>,
    pub groups: &'a [CeGroup<'a>],
    pub estimated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CeRawPeriod<'a> {
    pub start: Option<&'a str>,
    pub end: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CeGroup<'a> {
    pub keys: &'a [&'a str],
    pub metrics: &'a [CeMetricAmount<'a>],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CeMetricAmount<'a> {
    pub name: &'a str,
    pub amount: Option<&'a str>,
    pub unit: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CePeriod {
    start: PriceDate,
    end: PriceDate,
}

impl CePeriod {
    pub const fn start(self) -> PriceDate {
        self.start
    }

    pub const fn end(self) -> PriceDate {
        self.end
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CeProvenance<'a> {
    source_id: &'a str,
    period_index: usize,
    group_index: usize,
}

impl<'a> CeProvenance<'a> {
    pub const fn source_id(self) -> &'a str {
        self.source_id
    }

    pub const fn period_index(self) -> usize {
        self.period_index
    }

    pub const fn group_index(self) -> usize {
        self.group_index
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CeGroupKey<'a> {
    dimensions: &'a [CeDimension<'a>],
    values: &'a [&'a str],
}

impl<'a> CeGroupKey<'a> {
    pub const fn dimensions(&self) -> &'a [CeDimension<'a>] {
        self.dimensions
    }

    pub const fn values(&self) -> &'a [&'a str] {
        self.values
    }

    pub fn ordered(&self) -> impl Iterator<Item = (CeDimension<'a>, &'a str)> + '_ {
        self.dimensions
            .iter()
            .copied()
            .zip(self.values.iter().copied())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CostPoint<'a> {
    period: CePeriod,
    key: CeGroupKey<'a>,
    metric: CeMetric,
    amount: Money,
    estimated: bool,
    provenance: CeProvenance<'a>,
}

impl<'a> CostPoint<'a> {
    pub const fn period(self) -> CePeriod {
        self.period
    }

    pub const fn key(&self) -> CeGroupKey<'a> {
        self.key
    }

    pub const fn metric(self) -> CeMetric {
        self.metric
    }

    pub const fn amount(self) -> Money {
        self.amount
    }

    pub const fn estimated(self) -> bool {
        self.estimated
    }

    pub const fn provenance(self) -> CeProvenance<'a> {
        self.provenance
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CeCoverage {
    status: CoverageStatus,
    periods_observed: usize,
    groups_observed: usize,
    estimated_periods: usize,
}

impl CeCoverage {
    pub const fn status(self) -> CoverageStatus {
        self.status
    }

    pub const fn periods_observed(self) -> usize {
        self.periods_observed
    }

    pub const fn groups_observed(self) -> usize {
        self.groups_observed
    }

    pub const fn estimated_periods(self) -> usize {
        self.estimated_periods
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CeObservation<'a> {
    source_id: &'a str,
    points: Vec<CostPoint<'a>>,
    coverage: CeCoverage,
}

impl<'a> CeObservation<'a> {
    pub const fn source_id(&self) -> &'a str {
        self.source_id
    }

    pub fn points(&self) -> &[CostPoint<'a>] {
        &self.points
    }

    pub const fn coverage(&self) -> CeCoverage {
        self.coverage
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum CeError<'a> {
    #[error("Cost Explorer source identity is invalid")]
    InvalidSource,
    #[error("Cost Explorer group count exceeds the response output bound")]
    TooManyTotalGroups {
        source_id: &'a str,
        period_index: usize,
    },
    #[error("Cost Explorer response has too many periods")]
    TooManyPeriods { source_id: &'a str },
    #[error("Cost Explorer query has too many dimensions")]
    TooManyDimensions { source_id: &'a str },
    #[error("Cost Explorer query repeats a dimension")]
    DuplicateDimension { source_id: &'a str },
    #[error("Cost Explorer query contains an invalid dimension")]
    InvalidDimension { source_id: &'a str },
    #[error("Cost Explorer response has an invalid continuation token")]
    InvalidContinuationToken { source_id: &'a str },
    #[error("Cost Explorer continuation token exceeds its byte limit")]
    ContinuationTokenTooLong { source_id: &'a str },
    #[error("Cost Explorer period {period_index} is missing or has an invalid {field:?}")]
    InvalidPeriod {
        source_id: &'a str,
        period_index: usize,
        field: PeriodField,
    },
    #[error("Cost Explorer period {period_index} contains too many groups")]
    TooManyGroups {
        source_id: &'a str,
        period_index: usize,
    },
    #[error(
        "Cost Explorer group {group_index} in period {period_index} has invalid keys ({field:?})"
    )]
    InvalidGroup {
        source_id: &'a str,
        period_index: usize,
        group_index: usize,
        field: GroupField,
    },
    #[error(
        "Cost Explorer group {group_index} in period {period_index} duplicates an earlier group"
    )]
    DuplicateGroup {
        source_id: &'a str,
        period_index: usize,
        group_index: usize,
    },
    #[error("Cost Explorer group {group_index} in period {period_index} has too many metrics")]
    TooManyMetrics {
        source_id: &'a str,
        period_index: usize,
        group_index: usize,
    },
    #[error("Cost Explorer group {group_index} in period {period_index} has no selected metric")]
    MissingMetric {
        source_id: &'a str,
        period_index: usize,
        group_index: usize,
    },
    #[error(
        "Cost Explorer group {group_index} in period {period_index} has an invalid metric name"
    )]
    InvalidMetricName {
        source_id: &'a str,
        period_index: usize,
        group_index: usize,
    },
    #[error("Cost Explorer group {group_index} in period {period_index} has duplicate metrics")]
    DuplicateAnyMetric {
        source_id: &'a str,
        period_index: usize,
        group_index: usize,
    },
    #[error("Cost Explorer group {group_index} in period {period_index} has no amount")]
    MissingAmount {
        source_id: &'a str,
        period_index: usize,
        group_index: usize,
    },
    #[error("Cost Explorer group {group_index} in period {period_index} has no currency unit")]
    MissingUnit {
        source_id: &'a str,
        period_index: usize,
        group_index: usize,
    },
    #[error(
        "Cost Explorer group {group_index} in period {period_index} has an invalid currency unit"
    )]
    InvalidUnit {
        source_id: &'a str,
        period_index: usize,
        group_index: usize,
    },
    #[error(
        "Cost Explorer amount in period {period_index}, group {group_index} is invalid: {error}"
    )]
    InvalidAmount {
        source_id: &'a str,
        period_index: usize,
        group_index: usize,
        error: PriceError,
    },
    #[error("could not reserve space for Cost Explorer comparison points")]
    AllocationFailure { source_id: &'a str },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PeriodField {
    Start,
    End,
    Order,
    PreviousOrder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum GroupField {
    KeyCount,
    KeyValue,
    KeyValueTooLong,
}

pub fn adapt_ce_response<'a>(
    response: &CeResponse<'a>,
    dimensions: &'a [CeDimension<'a>],
    metric: CeMetric,
) -> Result<CeObservation<'a>, CeError<'a>> {
    validate_response(response, dimensions)?;
    let (points, groups_observed, estimated_periods) = adapt_points(response, dimensions, metric)?;
    let status = decision::coverage_status(response.next_page_token.is_some(), points.is_empty());
    Ok(CeObservation {
        source_id: response.source_id,
        points,
        coverage: CeCoverage {
            status,
            periods_observed: response.results_by_time.len(),
            groups_observed,
            estimated_periods,
        },
    })
}

fn adapt_points<'a>(
    response: &CeResponse<'a>,
    dimensions: &'a [CeDimension<'a>],
    metric: CeMetric,
) -> Result<(Vec<CostPoint<'a>>, usize, usize), CeError<'a>> {
    let source_id = response.source_id;
    let group_count = bounded_group_count(response)?;
    let mut points = Vec::new();
    points
        .try_reserve_exact(group_count)
        .map_err(|_| CeError::AllocationFailure { source_id })?;
    let (estimated_periods, _) = append_results(response, dimensions, metric, &mut points)?;
    Ok((points, group_count, estimated_periods))
}

fn bounded_group_count<'a>(response: &CeResponse<'a>) -> Result<usize, CeError<'a>> {
    let mut count = 0_usize;
    for (period_index, period) in response.results_by_time.iter().enumerate() {
        if !group_count_within_limit(period.groups.len()) {
            return Err(CeError::TooManyGroups {
                source_id: response.source_id,
                period_index,
            });
        }
        count = count
            .checked_add(period.groups.len())
            .ok_or(CeError::TooManyTotalGroups {
                source_id: response.source_id,
                period_index,
            })?;
        if count > MAX_CE_PERIODS * MAX_CE_GROUPS_PER_PERIOD {
            return Err(CeError::TooManyTotalGroups {
                source_id: response.source_id,
                period_index,
            });
        }
    }
    Ok(count)
}

fn append_results<'a>(
    response: &CeResponse<'a>,
    dimensions: &'a [CeDimension<'a>],
    metric: CeMetric,
    points: &mut Vec<CostPoint<'a>>,
) -> Result<(usize, Option<PriceDate>), CeError<'a>> {
    let mut estimated = 0_usize;
    let mut previous_end = None;
    for (period_index, result) in response.results_by_time.iter().enumerate() {
        let period = parse_period(response.source_id, period_index, result.period)?;
        if previous_end.is_some_and(|end| period.start < end) {
            return Err(CeError::InvalidPeriod {
                source_id: response.source_id,
                period_index,
                field: PeriodField::PreviousOrder,
            });
        }
        previous_end = Some(period.end);
        estimated = estimated.checked_add(usize::from(result.estimated)).ok_or(
            CeError::TooManyPeriods {
                source_id: response.source_id,
            },
        )?;
        append_period_points(
            points,
            response.source_id,
            period_index,
            period,
            result,
            dimensions,
            metric,
        )?;
    }
    Ok((estimated, previous_end))
}

fn append_period_points<'a>(
    points: &mut Vec<CostPoint<'a>>,
    source_id: &'a str,
    period_index: usize,
    period: CePeriod,
    result: &CeResultByTime<'a>,
    dimensions: &'a [CeDimension<'a>],
    metric: CeMetric,
) -> Result<(), CeError<'a>> {
    let mut seen = std::collections::HashSet::new();
    seen.try_reserve(result.groups.len())
        .map_err(|_| CeError::AllocationFailure { source_id })?;
    for (group_index, group) in result.groups.iter().enumerate() {
        validate_group(
            source_id,
            period_index,
            group_index,
            group,
            dimensions.len(),
        )?;
        if !seen.insert(group.keys) {
            return Err(CeError::DuplicateGroup {
                source_id,
                period_index,
                group_index,
            });
        }
        let amount = parse_metric(source_id, period_index, group_index, group, metric)?;
        points.push(CostPoint {
            period,
            key: CeGroupKey {
                dimensions,
                values: group.keys,
            },
            metric,
            amount,
            estimated: result.estimated,
            provenance: CeProvenance {
                source_id,
                period_index,
                group_index,
            },
        });
    }
    Ok(())
}

pub(crate) fn validate_response<'a>(
    response: &CeResponse<'a>,
    dimensions: &[CeDimension<'a>],
) -> Result<(), CeError<'a>> {
    let source_id = response.source_id;
    if !valid_label(source_id, MAX_CE_SOURCE_ID_BYTES) {
        return Err(CeError::InvalidSource);
    }
    if !period_count_within_limit(response.results_by_time.len()) {
        return Err(CeError::TooManyPeriods { source_id });
    }
    if !dimension_count_within_limit(dimensions.len()) {
        return Err(CeError::TooManyDimensions { source_id });
    }
    for dimension in dimensions {
        if !valid_label(dimension.name, MAX_CE_DIMENSION_NAME_BYTES)
            || dimension
                .key
                .is_some_and(|key| !valid_label(key, MAX_CE_GROUP_VALUE_BYTES))
        {
            return Err(CeError::InvalidDimension { source_id });
        }
    }
    for (index, dimension) in dimensions.iter().enumerate() {
        if index
            .checked_add(1)
            .and_then(|next| dimensions.get(next..))
            .is_some_and(|remaining| {
                remaining
                    .iter()
                    .any(|other| dimension.name == other.name && dimension.key == other.key)
            })
        {
            return Err(CeError::DuplicateDimension { source_id });
        }
    }
    if let Some(token) = response.next_page_token {
        if token.len() > MAX_CE_CONTINUATION_BYTES {
            return Err(CeError::ContinuationTokenTooLong { source_id });
        }
        if token.is_empty() || token.chars().any(char::is_control) {
            return Err(CeError::InvalidContinuationToken { source_id });
        }
    }
    Ok(())
}

pub(crate) fn parse_period<'a>(
    source_id: &'a str,
    period_index: usize,
    raw: CeRawPeriod<'a>,
) -> Result<CePeriod, CeError<'a>> {
    let start_text = raw.start.ok_or(CeError::InvalidPeriod {
        source_id,
        period_index,
        field: PeriodField::Start,
    })?;
    let end_text = raw.end.ok_or(CeError::InvalidPeriod {
        source_id,
        period_index,
        field: PeriodField::End,
    })?;
    let start = PriceDate::parse(start_text).map_err(|_| CeError::InvalidPeriod {
        source_id,
        period_index,
        field: PeriodField::Start,
    })?;
    let end = PriceDate::parse(end_text).map_err(|_| CeError::InvalidPeriod {
        source_id,
        period_index,
        field: PeriodField::End,
    })?;
    if start >= end {
        return Err(CeError::InvalidPeriod {
            source_id,
            period_index,
            field: PeriodField::Order,
        });
    }
    Ok(CePeriod { start, end })
}

pub(crate) fn validate_group<'a>(
    source_id: &'a str,
    period_index: usize,
    group_index: usize,
    group: &CeGroup<'a>,
    dimension_count: usize,
) -> Result<(), CeError<'a>> {
    if group.keys.len() != dimension_count {
        return Err(CeError::InvalidGroup {
            source_id,
            period_index,
            group_index,
            field: GroupField::KeyCount,
        });
    }
    for value in group.keys {
        if value.len() > MAX_CE_GROUP_VALUE_BYTES {
            return Err(CeError::InvalidGroup {
                source_id,
                period_index,
                group_index,
                field: GroupField::KeyValueTooLong,
            });
        }
        if value.chars().any(char::is_control) {
            return Err(CeError::InvalidGroup {
                source_id,
                period_index,
                group_index,
                field: GroupField::KeyValue,
            });
        }
    }
    Ok(())
}

fn select_ce_metric<'a, 'b>(
    source_id: &'a str,
    period_index: usize,
    group_index: usize,
    group: &'b CeGroup<'a>,
    metric: CeMetric,
) -> Result<&'b CeMetricAmount<'a>, CeError<'a>> {
    let mut selected = None;
    for (index, value) in group.metrics.iter().enumerate() {
        if group
            .metrics
            .iter()
            .skip(index)
            .skip(1)
            .any(|other| other.name == value.name)
        {
            return Err(CeError::DuplicateAnyMetric {
                source_id,
                period_index,
                group_index,
            });
        }
        if !valid_label(value.name, MAX_CE_METRIC_NAME_BYTES) {
            return Err(CeError::InvalidMetricName {
                source_id,
                period_index,
                group_index,
            });
        }
        if value.name == metric.name() {
            selected = Some(value);
        }
    }
    selected.ok_or(CeError::MissingMetric {
        source_id,
        period_index,
        group_index,
    })
}

pub(crate) fn parse_metric<'a>(
    source_id: &'a str,
    period_index: usize,
    group_index: usize,
    group: &CeGroup<'a>,
    metric: CeMetric,
) -> Result<Money, CeError<'a>> {
    if !metric_count_within_limit(group.metrics.len()) {
        return Err(CeError::TooManyMetrics {
            source_id,
            period_index,
            group_index,
        });
    }
    let value = select_ce_metric(source_id, period_index, group_index, group, metric)?;
    let amount_text = value.amount.ok_or(CeError::MissingAmount {
        source_id,
        period_index,
        group_index,
    })?;
    if !amount_bytes_within_limit(amount_text.len()) {
        return Err(CeError::InvalidAmount {
            source_id,
            period_index,
            group_index,
            error: PriceError::DecimalTooLong,
        });
    }
    let amount = parse_ce_decimal(amount_text).map_err(|error| CeError::InvalidAmount {
        source_id,
        period_index,
        group_index,
        error,
    })?;
    let unit = value.unit.ok_or(CeError::MissingUnit {
        source_id,
        period_index,
        group_index,
    })?;
    if unit.len() > 3 {
        return Err(CeError::InvalidUnit {
            source_id,
            period_index,
            group_index,
        });
    }
    let currency = Currency::parse(unit).map_err(|_| CeError::InvalidUnit {
        source_id,
        period_index,
        group_index,
    })?;
    Ok(Money::new(amount.scaled_units(), currency))
}

struct CeMantissa {
    digits: [u8; MAX_CE_AMOUNT_BYTES],
    digit_count: usize,
    fractional_digits: usize,
    negative: bool,
}

fn scan_ce_mantissa(bytes: &[u8], mantissa_end: usize) -> Result<CeMantissa, PriceError> {
    let mut digits = [0_u8; MAX_CE_AMOUNT_BYTES];
    let mut digit_count = 0_usize;
    let mut after_decimal = false;
    let mut integer_digits = 0_usize;
    let mut fractional_digits = 0_usize;
    let mut index = 0_usize;
    let negative = bytes.first() == Some(&b'-');
    if negative || bytes.first() == Some(&b'+') {
        index = 1;
    }
    while index < mantissa_end {
        let byte = *bytes.get(index).ok_or(PriceError::InvalidDecimal)?;
        if byte == b'.' && !after_decimal {
            after_decimal = true;
        } else if byte.is_ascii_digit() {
            let digit = byte
                .checked_sub(b'0')
                .ok_or(PriceError::InvalidDecimal)?;
            *digits
                .get_mut(digit_count)
                .ok_or(PriceError::InvalidDecimal)? = digit;
            digit_count = digit_count
                .checked_add(1)
                .ok_or(PriceError::InvalidDecimal)?;
            if after_decimal {
                fractional_digits = fractional_digits
                    .checked_add(1)
                    .ok_or(PriceError::InvalidDecimal)?;
            } else {
                integer_digits = integer_digits
                    .checked_add(1)
                    .ok_or(PriceError::InvalidDecimal)?;
            }
        } else {
            return Err(PriceError::InvalidDecimal);
        }
        index = index
            .checked_add(1)
            .ok_or(PriceError::InvalidDecimal)?;
    }
    if integer_digits == 0 || after_decimal && fractional_digits == 0 {
        return Err(PriceError::InvalidDecimal);
    }
    Ok(CeMantissa {
        digits,
        digit_count,
        fractional_digits,
        negative,
    })
}

fn assemble_ce_scaled(mantissa: CeMantissa, exponent: i32) -> Result<DecimalScaled, PriceError> {
    let CeMantissa {
        digits,
        digit_count,
        fractional_digits,
        negative,
    } = mantissa;
    let fraction_digits = i32::try_from(fractional_digits).map_err(|_| PriceError::Overflow)?;
    let trimmed = trim_ce_digits(&digits, digit_count)?;
    if trimmed.count == 0 {
        return Ok(DecimalScaled::from_scaled(0));
    }
    let trailing_zeros =
        i32::try_from(digit_count.checked_sub(trimmed.end).ok_or(PriceError::InvalidDecimal)?)
            .map_err(|_| PriceError::Overflow)?;
    let shift = 10_i32
        .checked_add(exponent)
        .and_then(|value| value.checked_sub(fraction_digits))
        .and_then(|value| value.checked_add(trailing_zeros))
        .ok_or(if exponent < 0 {
            PriceError::TooPrecise
        } else {
            PriceError::Overflow
        })?;
    if shift < 0 {
        return Err(PriceError::TooPrecise);
    }
    let mut magnitude = 0_u128;
    for digit in digits
        .get(trimmed.start..trimmed.end)
        .ok_or(PriceError::InvalidDecimal)?
    {
        magnitude = magnitude
            .checked_mul(10)
            .and_then(|value| value.checked_add(u128::from(*digit)))
            .ok_or(PriceError::Overflow)?;
    }
    for _ in 0..shift {
        magnitude = magnitude.checked_mul(10).ok_or(PriceError::Overflow)?;
    }
    let scaled = if negative {
        if magnitude == i128::MIN.unsigned_abs() {
            i128::MIN
        } else {
            i128::try_from(magnitude)
                .map_err(|_| PriceError::Overflow)?
                .checked_neg()
                .ok_or(PriceError::Overflow)?
        }
    } else {
        i128::try_from(magnitude).map_err(|_| PriceError::Overflow)?
    };
    Ok(DecimalScaled::from_scaled(scaled))
}

struct CeTrimmedDigits {
    start: usize,
    end: usize,
    count: usize,
}

fn trim_ce_digits(
    digits: &[u8; MAX_CE_AMOUNT_BYTES],
    digit_count: usize,
) -> Result<CeTrimmedDigits, PriceError> {
    let mut start = 0_usize;
    while start < digit_count && digits.get(start).copied() == Some(0) {
        start = start
            .checked_add(1)
            .ok_or(PriceError::InvalidDecimal)?;
    }
    if start == digit_count {
        return Ok(CeTrimmedDigits {
            start,
            end: digit_count,
            count: 0,
        });
    }
    let mut end = digit_count;
    while end > start
        && digits
            .get(end.checked_sub(1).ok_or(PriceError::InvalidDecimal)?)
            .copied()
            == Some(0)
    {
        end = end
            .checked_sub(1)
            .ok_or(PriceError::InvalidDecimal)?;
    }
    Ok(CeTrimmedDigits {
        start,
        end,
        count: end.checked_sub(start).ok_or(PriceError::InvalidDecimal)?,
    })
}

pub(crate) fn parse_ce_decimal_parts(value: &str) -> Result<(CeMantissa, i32), PriceError> {
    let bytes = value.as_bytes();
    let exponent_index = bytes.iter().position(|byte| matches!(byte, b'e' | b'E'));
    let mantissa_end = exponent_index.unwrap_or(bytes.len());
    let exponent = match exponent_index {
        Some(position) => {
            let tail = bytes
                .get(position.checked_add(1).ok_or(PriceError::InvalidDecimal)?..)
                .ok_or(PriceError::InvalidDecimal)?;
            parse_ce_exponent(tail)?
        }
        None => 0,
    };
    Ok((scan_ce_mantissa(bytes, mantissa_end)?, exponent))
}

pub(crate) fn parse_ce_decimal(value: &str) -> Result<DecimalScaled, PriceError> {
    let (mantissa, exponent) = parse_ce_decimal_parts(value)?;
    assemble_ce_scaled(mantissa, exponent)
}

pub(crate) fn parse_ce_exponent(bytes: &[u8]) -> Result<i32, PriceError> {
    let first = bytes.first().ok_or(PriceError::InvalidDecimal)?;
    let negative = *first == b'-';
    let start = usize::from(negative || *first == b'+');
    if start == bytes.len() {
        return Err(PriceError::InvalidDecimal);
    }
    let mut value = 0_i32;
    for byte in bytes.get(start..).ok_or(PriceError::InvalidDecimal)? {
        if !byte.is_ascii_digit() {
            return Err(PriceError::InvalidDecimal);
        }
        let digit = byte
            .checked_sub(b'0')
            .ok_or(PriceError::InvalidDecimal)?;
        value = value
            .saturating_mul(10)
            .saturating_add(i32::from(digit))
            .min(1024);
    }
    let magnitude = if negative {
        value.checked_neg().ok_or(PriceError::InvalidDecimal)?
    } else {
        value
    };
    Ok(magnitude)
}
pub(crate) fn valid_label(value: &str, maximum: usize) -> bool {
    valid_length(value.len(), maximum) && value.chars().all(|character| !character.is_control())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (length > 0 && length <= maximum),))]
#[cfg_attr(flux, flux::sig(fn(length: usize, maximum: usize) -> bool[length > 0 && length <= maximum]))]
pub(crate) fn valid_length(length: usize, maximum: usize) -> bool {
    length > 0 && length <= maximum
}
