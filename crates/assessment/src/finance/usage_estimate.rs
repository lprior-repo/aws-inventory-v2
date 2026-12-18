use super::cur2_adapter::Cur2Line;
use crate::prices::p01::{PriceError, Unit, UsageQuantity};
use crate::prices::p02::{PriceIndex, PriceInstant};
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
    pub const fn observed_actual(self) -> &'line Cur2Line<'data> {
        self.observed
    }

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
    pub const fn observed_actual(&self) -> &'line Cur2Line<'data> {
        self.observed
    }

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
    whole_second.get_mut(..19).ok_or(error)?.copy_from_slice(prefix);
    *whole_second.get_mut(19).ok_or(error)? = b'Z';
    let whole_second = std::str::from_utf8(&whole_second).map_err(|_| error)?;
    Ok(UsageTimestamp {
        instant: PriceInstant::parse(whole_second).map_err(|_| error)?,
        has_fractional_second: fraction.iter().any(|digit| *digit != b'0'),
    })
}

fn usage_query_start(
    observed: &Cur2Line<'_>,
    index: &PriceIndex,
    query: ItemRateQuery<'_>,
    mapping: UsageRateMapping<'_>,
) -> Result<UsageTimestamp, Cur2UsageEstimateError> {
    if observed.line_item_type() != "Usage" {
        return Err(Cur2UsageEstimateError::NotUsage);
    }
    let region = Region::parse(observed.normalized().region())
        .map_err(|_| Cur2UsageEstimateError::InvalidRegion)?;
    if query.region != &region {
        return Err(Cur2UsageEstimateError::RegionMismatch);
    }
    if query.partition != mapping.partition || index.partition() != mapping.partition {
        return Err(Cur2UsageEstimateError::PartitionMismatch);
    }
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
    if !exact_dimension(query.dimensions, "regionCode", observed.normalized().region())
        || !exact_dimension(query.dimensions, "servicecode", query.service_code)
    {
        return Err(Cur2UsageEstimateError::ServiceMismatch);
    }
    let start = usage_timestamp(
        observed.usage_interval().start(),
        Cur2UsageEstimateError::InvalidUsageStart,
    )?;
    if start.has_fractional_second {
        return Err(Cur2UsageEstimateError::InvalidUsageStart);
    }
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

pub fn estimate_cur2_usage<'line, 'data, 'index, 'query>(
    observed: &'line Cur2Line<'data>,
    index: &'index PriceIndex,
    query: ItemRateQuery<'query>,
    mapping: UsageRateMapping<'_>,
) -> Result<Cur2UsageEstimate<'line, 'data, 'index, 'query>, Cur2UsageEstimateError> {
    let start = usage_query_start(observed, index, query, mapping)?;
    let quantity = UsageQuantity::new(mapping.unit, observed.usage_amount())?;
    let offer_estimate = price_item_quantity(index, query, quantity)?;
    interval_is_priced_by_one_rate(
        observed,
        start.instant,
        offer_estimate.selected().rate().effective_interval().starts_at(),
        offer_estimate.selected().rate().effective_interval().ends_at(),
    )?;
    Ok(Cur2UsageEstimate { observed, offer_estimate })
}

pub fn estimate_cur2_usage_tiered<'line, 'data, 'index, 'query>(
    observed: &'line Cur2Line<'data>,
    index: &'index PriceIndex,
    query: ItemRateQuery<'query>,
    mapping: UsageRateMapping<'_>,
) -> Result<Cur2TieredUsageEstimate<'line, 'data, 'index, 'query>, Cur2UsageEstimateError> {
    let start = usage_query_start(observed, index, query, mapping)?;
    let quantity = UsageQuantity::new(mapping.unit, observed.usage_amount())?;
    let offer_estimate = price_item_tiered_quantity(index, query, quantity)?;
    interval_is_priced_by_one_rate(
        observed,
        start.instant,
        offer_estimate.selected().rate().effective_interval().starts_at(),
        offer_estimate.selected().rate().effective_interval().ends_at(),
    )?;
    Ok(Cur2TieredUsageEstimate { observed, offer_estimate })
}
