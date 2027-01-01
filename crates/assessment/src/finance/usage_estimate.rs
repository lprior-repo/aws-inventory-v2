use super::cur2_adapter::Cur2Line;
use crate::prices::p01::{PriceError, Unit, UsageQuantity};
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::p05::{StoragePrice, StoragePricingError, StorageQuery, price_storage};
use crate::prices::quote::{
    ItemPricingError, ItemRateQuery, PricedItemRate, PricedItemTiers, RateCandidate,
    price_item_quantity, price_item_tiered_quantity,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use thiserror::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum Cur2UsageEstimateError {
    #[error("only CUR usage rows can be estimated")]
    NotUsage,
    #[error("CUR usage region is invalid")]
    InvalidRegion,
    #[error("the price query region does not match the CUR usage region")]
    RegionMismatch,
    #[error("the price query partition does not match the authoritative billing mapping")]
    PartitionMismatch,
    #[error("the price query service does not match the authoritative billing mapping")]
    ServiceMismatch,
    #[error("CUR usage start is not a valid price instant")]
    InvalidUsageStart,
    #[error("CUR usage end is not a valid price instant")]
    InvalidUsageEnd,
    #[error("CUR usage interval spans a price change and must be split before estimating")]
    IntervalCrossesPriceChange,
    #[error("the price query instant does not match the CUR usage start")]
    UsageStartMismatch,
    #[error("the caller-supplied quote candidates do not match the usage-rate mapping")]
    CandidateMismatch,
    #[error("the price query currency does not match the observed CUR currency")]
    CurrencyMismatch,
    #[error("the observed CUR usage cannot form a nonnegative quantity: {0}")]
    Usage(#[from] PriceError),
    #[error("offer-derived price estimate failed: {0}")]
    Pricing(#[from] ItemPricingError),
    #[error("storage price estimate failed: {0}")]
    StoragePricing(#[from] StoragePricingError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BillingUsageIdentity<'a> {
    pub partition: Partition,
    pub cur_service: &'a str,
    pub price_service_code: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsageRateDefinition<'a> {
    pub usage: &'a str,
    pub unit: Unit,
    pub candidates: &'a [RateCandidate<'a>],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateSelection<'a> {
    pub dimensions: &'a [(&'a str, &'a str)],
    pub term_attributes: &'a [(&'a str, &'a str)],
    pub applicable_to: &'a [&'a str],
    pub term_type: &'a str,
    pub tier: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StorageRateMapping<'a> {
    pub partition: Partition,
    pub cur_service: &'a str,
    pub price_service_code: &'a str,
    pub capacity_sku: &'a str,
    pub iops_sku: &'a str,
    pub throughput_sku: &'a str,
    pub term_type: &'a str,
    pub capacity_dimension: &'a str,
    pub capacity_usage_type: &'a str,
    pub iops_dimension: &'a str,
    pub iops_usage_type: &'a str,
    pub throughput_dimension: &'a str,
    pub throughput_usage_type: &'a str,
    pub cur_usage: &'a str,
    pub capacity_unit: Unit,
    pub capacity_dimensions: &'a [(&'a str, &'a str)],
    pub iops_dimensions: &'a [(&'a str, &'a str)],
    pub throughput_dimensions: &'a [(&'a str, &'a str)],
    pub inclusions: Option<&'a crate::prices::p05::StorageInclusionEvidence<'a>>,
    pub currency: crate::prices::p01::Currency,
}

#[derive(Clone, Debug)]
pub struct Cur2StorageEstimate<'line, 'data, 'index> {
    observed: &'line Cur2Line<'data>,
    estimate: StoragePrice<'index>,
}

impl<'line, 'data, 'index> Cur2StorageEstimate<'line, 'data, 'index> {
    #[must_use]
    pub const fn observed_actual(&self) -> &'line Cur2Line<'data> {
        self.observed
    }

    #[must_use]
    pub const fn estimate(&self) -> &StoragePrice<'index> {
        &self.estimate
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsageRateMapping<'a> {
    partition: Partition,
    cur_service: &'a str,
    price_service_code: &'a str,
    usage: &'a str,
    unit: Unit,
    candidates: &'a [RateCandidate<'a>],
    dimensions: &'a [(&'a str, &'a str)],
    term_attributes: &'a [(&'a str, &'a str)],
    applicable_to: &'a [&'a str],
    term_type: &'a str,
    tier: u64,
}

impl<'a> UsageRateMapping<'a> {
    #[must_use]
    pub const fn from_billing_catalog(
        billing: BillingUsageIdentity<'a>,
        definition: UsageRateDefinition<'a>,
        selection: RateSelection<'a>,
    ) -> Self {
        Self {
            partition: billing.partition,
            cur_service: billing.cur_service,
            price_service_code: billing.price_service_code,
            usage: definition.usage,
            unit: definition.unit,
            candidates: definition.candidates,
            dimensions: selection.dimensions,
            term_attributes: selection.term_attributes,
            applicable_to: selection.applicable_to,
            term_type: selection.term_type,
            tier: selection.tier,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Cur2UsageEstimate<'line, 'data, 'index, 'query> {
    observed: &'line Cur2Line<'data>,
    offer_estimate: PricedItemRate<'index, 'query>,
}

impl<'line, 'data, 'index, 'query> Cur2UsageEstimate<'line, 'data, 'index, 'query> {
    #[must_use]
    pub const fn observed_actual(self) -> &'line Cur2Line<'data> {
        self.observed
    }

    #[must_use]
    pub const fn offer_estimate(self) -> PricedItemRate<'index, 'query> {
        self.offer_estimate
    }
}

#[derive(Debug)]
pub struct Cur2TieredUsageEstimate<'line, 'data, 'index, 'query> {
    observed: &'line Cur2Line<'data>,
    offer_estimate: PricedItemTiers<'index, 'query>,
}

impl<'line, 'data, 'index, 'query> Cur2TieredUsageEstimate<'line, 'data, 'index, 'query> {
    #[must_use]
    pub const fn observed_actual(&self) -> &'line Cur2Line<'data> {
        self.observed
    }

    #[must_use]
    pub const fn offer_estimate(&self) -> &PricedItemTiers<'index, 'query> {
        &self.offer_estimate
    }
}

#[derive(Clone, Copy)]
struct UsageTimestamp {
    instant: PriceInstant,
    has_fractional_second: bool,
}

fn usage_timestamp(
    value: &str,
    error: Cur2UsageEstimateError,
) -> Result<UsageTimestamp, Cur2UsageEstimateError> {
    let bytes = value.as_bytes();
    if bytes.len() == 20 {
        return Ok(UsageTimestamp {
            instant: PriceInstant::parse(value).map_err(|_| error)?,
            has_fractional_second: false,
        });
    }
    if bytes.last() != Some(&b'Z') || bytes.get(19) != Some(&b'.') {
        return Err(error);
    }
    let fraction = bytes
        .get(20..bytes.len().saturating_sub(1))
        .filter(|part| !part.is_empty() && part.iter().all(u8::is_ascii_digit))
        .ok_or(error)?;
    let prefix = bytes.get(..19).ok_or(error)?;
    let mut whole_second = [0; 20];
    whole_second
        .get_mut(..19)
        .ok_or(error)?
        .copy_from_slice(prefix);
    *whole_second.get_mut(19).ok_or(error)? = b'Z';
    let resolved_whole_second = std::str::from_utf8(&whole_second).map_err(|_| error)?;
    Ok(UsageTimestamp {
        instant: PriceInstant::parse(resolved_whole_second).map_err(|_| error)?,
        has_fractional_second: fraction.iter().any(|digit| *digit != b'0'),
    })
}

fn validate_query_scope(
    observed: &Cur2Line<'_>,
    index: &PriceIndex,
    region: &Region,
    partition: Partition,
    mapping_partition: Partition,
) -> Result<(), Cur2UsageEstimateError> {
    if observed.line_item_type() != "Usage" {
        return Err(Cur2UsageEstimateError::NotUsage);
    }
    let observed_region = Region::parse(observed.normalized().region())
        .map_err(|_| Cur2UsageEstimateError::InvalidRegion)?;
    if region != &observed_region {
        return Err(Cur2UsageEstimateError::RegionMismatch);
    }
    if partition != mapping_partition || index.partition() != mapping_partition {
        return Err(Cur2UsageEstimateError::PartitionMismatch);
    }
    Ok(())
}

fn usage_start(observed: &Cur2Line<'_>) -> Result<UsageTimestamp, Cur2UsageEstimateError> {
    let start = usage_timestamp(
        observed.usage_interval().start(),
        Cur2UsageEstimateError::InvalidUsageStart,
    )?;
    if start.has_fractional_second {
        return Err(Cur2UsageEstimateError::InvalidUsageStart);
    }
    Ok(start)
}

fn dimensions_bind_service(dimensions: &[(&str, &str)], region: &str, service_code: &str) -> bool {
    exact_dimension(dimensions, "regionCode", region)
        && exact_dimension(dimensions, "servicecode", service_code)
}

fn usage_query_start(
    observed: &Cur2Line<'_>,
    index: &PriceIndex,
    query: &ItemRateQuery<'_>,
    mapping: &UsageRateMapping<'_>,
) -> Result<UsageTimestamp, Cur2UsageEstimateError> {
    validate_query_scope(
        observed,
        index,
        query.region,
        query.partition,
        mapping.partition,
    )?;
    if mapping.cur_service != observed.normalized().service()
        || query.service_code != mapping.price_service_code
        || mapping.usage != observed.normalized().usage()
    {
        return Err(Cur2UsageEstimateError::ServiceMismatch);
    }
    if query.currency != observed.currency() {
        return Err(Cur2UsageEstimateError::CurrencyMismatch);
    }
    if query.candidates != mapping.candidates
        || query.dimensions != mapping.dimensions
        || query.term_attributes != mapping.term_attributes
        || query.applicable_to != mapping.applicable_to
        || query.term_type != mapping.term_type
        || query.tier != mapping.tier
    {
        return Err(Cur2UsageEstimateError::CandidateMismatch);
    }
    if !dimensions_bind_service(
        query.dimensions,
        observed.normalized().region(),
        query.service_code,
    ) {
        return Err(Cur2UsageEstimateError::ServiceMismatch);
    }
    let start = usage_start(observed)?;
    if query.at != start.instant {
        return Err(Cur2UsageEstimateError::UsageStartMismatch);
    }
    Ok(start)
}

fn interval_is_priced_by_one_rate(
    observed: &Cur2Line<'_>,
    start: PriceInstant,
    effective_start: PriceInstant,
    effective_end: Option<PriceInstant>,
) -> Result<(), Cur2UsageEstimateError> {
    let end = usage_timestamp(
        observed.usage_interval().end(),
        Cur2UsageEstimateError::InvalidUsageEnd,
    )?;
    if end.instant < start || (end.instant == start && !end.has_fractional_second) {
        return Err(Cur2UsageEstimateError::InvalidUsageEnd);
    }
    if effective_start > start
        || effective_start > end.instant
        || effective_end.is_some_and(|cutover| {
            end.instant > cutover || (end.instant == cutover && end.has_fractional_second)
        })
    {
        return Err(Cur2UsageEstimateError::IntervalCrossesPriceChange);
    }
    Ok(())
}

fn exact_dimension(dimensions: &[(&str, &str)], key: &str, expected: &str) -> bool {
    let mut matching = dimensions.iter().filter(|(actual, _)| *actual == key);
    matching
        .next()
        .is_some_and(|(_, value)| *value == expected && matching.next().is_none())
}

fn validate_storage_mapping(
    observed: &Cur2Line<'_>,
    index: &PriceIndex,
    query: &StorageQuery<'_>,
    mapping: &StorageRateMapping<'_>,
) -> Result<(), Cur2UsageEstimateError> {
    validate_query_scope(
        observed,
        index,
        query.region,
        query.partition,
        mapping.partition,
    )?;
    if query.service_code != mapping.price_service_code
        || mapping.cur_service != observed.normalized().service()
        || mapping.capacity_sku != query.capacity_sku
        || mapping.iops_sku != query.iops_sku
        || mapping.throughput_sku != query.throughput_sku
        || query.term_type != mapping.term_type
        || query.capacity_dimension != mapping.capacity_dimension
        || query.capacity_usage_type != mapping.capacity_usage_type
        || query.iops_dimension != mapping.iops_dimension
        || query.iops_usage_type != mapping.iops_usage_type
        || query.throughput_dimension != mapping.throughput_dimension
        || query.throughput_usage_type != mapping.throughput_usage_type
        || observed.normalized().usage() != mapping.cur_usage
        || mapping.capacity_unit != Unit::GBMonth
        || query.capacity_dimensions != mapping.capacity_dimensions
        || query.iops_dimensions != mapping.iops_dimensions
        || query.throughput_dimensions != mapping.throughput_dimensions
        || query.inclusions != mapping.inclusions
        || query.currency != mapping.currency
    {
        return Err(Cur2UsageEstimateError::CandidateMismatch);
    }
    let dimension_sets = [
        query.capacity_dimensions,
        query.iops_dimensions,
        query.throughput_dimensions,
    ];
    if !dimension_sets.into_iter().all(|dimensions| {
        dimensions_bind_service(
            dimensions,
            observed.normalized().region(),
            query.service_code,
        )
    }) {
        return Err(Cur2UsageEstimateError::ServiceMismatch);
    }
    Ok(())
}

pub fn estimate_cur2_storage<'line, 'data, 'index, 'mapping>(
    observed: &'line Cur2Line<'data>,
    index: &'index PriceIndex,
    query: StorageQuery<'mapping>,
    mapping: StorageRateMapping<'mapping>,
) -> Result<Cur2StorageEstimate<'line, 'data, 'index>, Cur2UsageEstimateError> {
    validate_storage_mapping(observed, index, &query, &mapping)?;
    let start = usage_start(observed)?;
    let end = usage_timestamp(
        observed.usage_interval().end(),
        Cur2UsageEstimateError::InvalidUsageEnd,
    )?;
    if end.instant < start.instant || end.instant == start.instant && !end.has_fractional_second {
        return Err(Cur2UsageEstimateError::InvalidUsageEnd);
    }
    if query.at != start.instant {
        return Err(Cur2UsageEstimateError::UsageStartMismatch);
    }
    if observed.currency() != mapping.currency {
        return Err(Cur2UsageEstimateError::CurrencyMismatch);
    }
    let capacity = UsageQuantity::new(mapping.capacity_unit, observed.usage_amount())?;
    let storage_query = StorageQuery {
        capacity: Some(capacity),
        ..query
    };
    let estimate = price_storage(index, storage_query)?;
    if !estimate.matches_meter(observed.normalized().usage(), query.service_code) {
        return Err(Cur2UsageEstimateError::CandidateMismatch);
    }
    let (effective_start, effective_end) = estimate.effective_interval();
    interval_is_priced_by_one_rate(observed, start.instant, effective_start, effective_end)?;
    Ok(Cur2StorageEstimate { observed, estimate })
}

fn priced_offer_interval(
    observed: &Cur2Line<'_>,
    start: UsageTimestamp,
    interval: &crate::prices::p02::EffectiveInterval,
) -> Result<(), Cur2UsageEstimateError> {
    interval_is_priced_by_one_rate(
        observed,
        start.instant,
        interval.starts_at(),
        interval.ends_at(),
    )
}

pub fn estimate_cur2_usage<'line, 'data, 'index, 'query>(
    observed: &'line Cur2Line<'data>,
    index: &'index PriceIndex,
    query: ItemRateQuery<'query>,
    mapping: UsageRateMapping<'_>,
) -> Result<Cur2UsageEstimate<'line, 'data, 'index, 'query>, Cur2UsageEstimateError> {
    let start = usage_query_start(observed, index, &query, &mapping)?;
    let quantity = UsageQuantity::new(mapping.unit, observed.usage_amount())?;
    let offer_estimate = price_item_quantity(index, query, quantity)?;
    priced_offer_interval(
        observed,
        start,
        &offer_estimate.selected().rate().effective_interval(),
    )?;
    Ok(Cur2UsageEstimate {
        observed,
        offer_estimate,
    })
}

pub fn estimate_cur2_usage_tiered<'line, 'data, 'index, 'query>(
    observed: &'line Cur2Line<'data>,
    index: &'index PriceIndex,
    query: ItemRateQuery<'query>,
    mapping: UsageRateMapping<'_>,
) -> Result<Cur2TieredUsageEstimate<'line, 'data, 'index, 'query>, Cur2UsageEstimateError> {
    let start = usage_query_start(observed, index, &query, &mapping)?;
    let quantity = UsageQuantity::new(mapping.unit, observed.usage_amount())?;
    let offer_estimate = price_item_tiered_quantity(index, query, quantity)?;
    priced_offer_interval(
        observed,
        start,
        &offer_estimate.selected().rate().effective_interval(),
    )?;
    Ok(Cur2TieredUsageEstimate {
        observed,
        offer_estimate,
    })
}
