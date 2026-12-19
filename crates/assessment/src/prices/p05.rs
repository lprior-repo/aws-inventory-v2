use super::p01::{Currency, DecimalScaled, Money, PriceError, Unit, UsageQuantity};
use super::p02::{MAX_RATES, PriceIndex, PriceInstant, SkuOffer};
use super::p03::{TieredPrice, TieredPriceError, price_tiered_usage};
use super::rate::{RateQuery, RateResolveError, ResolvedRate, resolve_rate};
#[path = "p05/decision.rs"]
mod decision;
pub use self::decision::{can_publish_storage_price, excess_units};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use thiserror::Error;

pub const VOLUME_API_NAME_ATTRIBUTE: &str = "volumeApiName";
pub const CUR_USAGE_TYPE_ATTRIBUTE: &str = "usagetype";
pub const CAPACITY_USAGE_PREFIX: &str = "EBS:VolumeUsage.";
pub const IOPS_USAGE_PREFIX: &str = "EBS:VolumeP-IOPS.";
pub const THROUGHPUT_USAGE_PREFIX: &str = "EBS:VolumeP-Throughput.";
pub const PRICE_LIST_PROVENANCE: &str =
    "AWS Price List product SKU volumeApiName/usagetype with published EBS gp3 baseline";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum StorageUnknownReason {
    MissingCapacity,
    MissingInclusions,
    MissingProvisionedIops,
    MissingProvisionedThroughput,
    MissingRate,
    UnpricedDimension,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum StoragePricingError {
    #[error("storage pricing evidence is unknown: {0:?}")]
    Unknown(StorageUnknownReason),
    #[error("storage SKU metadata does not match the request")]
    InvalidEvidence,
    #[error("storage rate selection failed: {0:?}")]
    Selection(RateResolveError),
    #[error("storage component rates have inconsistent effective intervals")]
    InconsistentIntervals,
    #[error("storage tiered pricing failed: {0}")]
    Pricing(TieredPriceError),
    #[error("storage arithmetic failed: {0}")]
    Arithmetic(PriceError),
    #[error("storage rate collection allocation failed")]
    AllocationFailed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StorageQuery<'a> {
    pub partition: Partition,
    pub region: &'a Region,
    pub service_code: &'a str,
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
    pub capacity_dimensions: &'a [(&'a str, &'a str)],
    pub iops_dimensions: &'a [(&'a str, &'a str)],
    pub throughput_dimensions: &'a [(&'a str, &'a str)],
    pub inclusions: Option<&'a StorageInclusionEvidence<'a>>,
    pub currency: Currency,
    pub at: PriceInstant,
    pub capacity: Option<UsageQuantity>,
    pub provisioned_iops: Option<UsageQuantity>,
    pub provisioned_throughput: Option<UsageQuantity>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StorageInclusionEvidence<'a> {
    source: &'a PriceIndex,
    sku: &'a str,
    service_code: &'a str,
    volume_api_name: &'a str,
    included_iops: DecimalScaled,
    included_throughput: DecimalScaled,
}

impl<'a> StorageInclusionEvidence<'a> {
    pub fn from_price_list_attributes(
        index: &'a PriceIndex,
        sku: &'a str,
        service_code: &'a str,
    ) -> Result<Self, StoragePricingError> {
        let offer = indexed_offer(index, sku)?;
        validate_offer_scope(offer, index.region().as_str(), service_code)?;
        let volume_api_name = required_attribute(offer, VOLUME_API_NAME_ATTRIBUTE)?;
        let usage_type = required_attribute(offer, CUR_USAGE_TYPE_ATTRIBUTE)?;
        validate_usage_type(offer, usage_type, CAPACITY_USAGE_PREFIX, volume_api_name)?;
        let (included_iops, included_throughput) = match volume_api_name {
            "gp3" if usage_type == "EBS:VolumeUsage.gp3" => (
                DecimalScaled::from_scaled(30_000_000_000_000),
                DecimalScaled::from_scaled(1_250_000_000_000),
            ),
            _ => {
                return Err(StoragePricingError::Unknown(
                    StorageUnknownReason::MissingInclusions,
                ));
            }
        };
        Ok(Self {
            source: index,
            sku,
            service_code,
            volume_api_name,
            included_iops,
            included_throughput,
        })
    }

    pub const fn provenance(self) -> &'static str {
        PRICE_LIST_PROVENANCE
    }

    pub const fn volume_api_name(self) -> &'a str {
        self.volume_api_name
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StorageInclusions<'a> {
    volume_api_name: &'a str,
    included_iops: DecimalScaled,
    included_throughput: DecimalScaled,
}

impl<'a> StorageInclusions<'a> {
    pub const fn volume_api_name(self) -> &'a str {
        self.volume_api_name
    }

    pub const fn included_iops(self) -> DecimalScaled {
        self.included_iops
    }

    pub const fn included_throughput(self) -> DecimalScaled {
        self.included_throughput
    }
}

#[derive(Clone, Debug)]
pub struct StoragePrice<'a> {
    source: &'a PriceIndex,
    capacity_offer: &'a SkuOffer,
    iops_offer: &'a SkuOffer,
    throughput_offer: &'a SkuOffer,
    inclusions: StorageInclusions<'a>,
    capacity: TieredPrice<'a>,
    excess_iops: TieredPrice<'a>,
    excess_throughput: TieredPrice<'a>,
    effective_interval: (PriceInstant, Option<PriceInstant>),
    total: Money,
}

impl StoragePrice<'_> {
    pub const fn source(&self) -> &PriceIndex {
        self.source
    }

    pub const fn capacity_offer(&self) -> &SkuOffer {
        self.capacity_offer
    }

    pub const fn iops_offer(&self) -> &SkuOffer {
        self.iops_offer
    }

    pub const fn throughput_offer(&self) -> &SkuOffer {
        self.throughput_offer
    }

    pub const fn inclusions(&self) -> StorageInclusions<'_> {
        self.inclusions
    }

    pub const fn capacity(&self) -> &TieredPrice<'_> {
        &self.capacity
    }

    pub const fn excess_iops(&self) -> &TieredPrice<'_> {
        &self.excess_iops
    }

    pub const fn excess_throughput(&self) -> &TieredPrice<'_> {
        &self.excess_throughput
    }

    pub fn matches_meter(&self, usage: &str, service_code: &str) -> bool {
        attribute(self.capacity_offer, "servicecode") == Some(service_code)
            && attribute(self.capacity_offer, VOLUME_API_NAME_ATTRIBUTE)
                == Some(self.inclusions.volume_api_name)
            && attribute(self.capacity_offer, CUR_USAGE_TYPE_ATTRIBUTE) == Some(usage)
    }

    pub const fn effective_interval(&self) -> (PriceInstant, Option<PriceInstant>) {
        self.effective_interval
    }

    pub const fn total(&self) -> Money {
        self.total
    }
}

struct StorageComponents<'a> {
    interval: (PriceInstant, Option<PriceInstant>),
    capacity: TieredPrice<'a>,
    iops: TieredPrice<'a>,
    throughput: TieredPrice<'a>,
}

struct StorageInputs<'a> {
    capacity: UsageQuantity,
    provisioned_iops: UsageQuantity,
    provisioned_throughput: UsageQuantity,
    capacity_offer: &'a SkuOffer,
    iops_offer: &'a SkuOffer,
    throughput_offer: &'a SkuOffer,
    inclusions: StorageInclusions<'a>,
}

pub fn price_storage<'a>(
    index: &'a PriceIndex,
    query: StorageQuery<'_>,
) -> Result<StoragePrice<'a>, StoragePricingError> {
    let inputs = storage_inputs(index, query)?;
    let components = price_components(
        index,
        query,
        inputs.capacity,
        inputs.provisioned_iops,
        inputs.provisioned_throughput,
        inputs.inclusions,
    )?;
    validate_component_currencies(&components, query.currency)?;
    let total = components
        .capacity
        .total()
        .checked_add(components.iops.total())
        .and_then(|amount| amount.checked_add(components.throughput.total()))
        .map_err(StoragePricingError::Arithmetic)?;
    Ok(StoragePrice {
        source: index,
        capacity_offer: inputs.capacity_offer,
        iops_offer: inputs.iops_offer,
        throughput_offer: inputs.throughput_offer,
        inclusions: inputs.inclusions,
        capacity: components.capacity,
        excess_iops: components.iops,
        excess_throughput: components.throughput,
        effective_interval: components.interval,
        total,
    })
}

fn storage_inputs<'a>(
    index: &'a PriceIndex,
    query: StorageQuery<'_>,
) -> Result<StorageInputs<'a>, StoragePricingError> {
    if !can_publish_storage_price(query.capacity.is_some(), true) {
        return Err(StoragePricingError::Unknown(
            StorageUnknownReason::MissingCapacity,
        ));
    }
    let capacity = query.capacity.ok_or(StoragePricingError::Unknown(
        StorageUnknownReason::MissingCapacity,
    ))?;
    validate_index_scope(index, query)?;
    let capacity_offer = selected_offer(index, query.capacity_sku, query.capacity_dimensions)?;
    let iops_offer = selected_offer(index, query.iops_sku, query.iops_dimensions)?;
    let throughput_offer =
        selected_offer(index, query.throughput_sku, query.throughput_dimensions)?;
    let evidence = query.inclusions.ok_or(StoragePricingError::Unknown(
        StorageUnknownReason::MissingInclusions,
    ))?;
    let inclusions = inclusion_values(index, capacity_offer, query, evidence)?;
    validate_capacity_profile(capacity_offer, query, inclusions.volume_api_name)?;
    validate_component_profile(
        iops_offer,
        query,
        query.iops_usage_type,
        IOPS_USAGE_PREFIX,
        inclusions.volume_api_name,
    )?;
    validate_component_profile(
        throughput_offer,
        query,
        query.throughput_usage_type,
        THROUGHPUT_USAGE_PREFIX,
        inclusions.volume_api_name,
    )?;
    let provisioned_iops = query.provisioned_iops.ok_or(StoragePricingError::Unknown(
        StorageUnknownReason::MissingProvisionedIops,
    ))?;
    let provisioned_throughput =
        query
            .provisioned_throughput
            .ok_or(StoragePricingError::Unknown(
                StorageUnknownReason::MissingProvisionedThroughput,
            ))?;
    let quantities_valid = capacity.unit() == Unit::GBMonth
        && provisioned_iops.unit() == Unit::MonthlyIOPS
        && provisioned_throughput.unit() == Unit::MonthlyThroughput;
    if !can_publish_storage_price(true, quantities_valid) {
        return Err(StoragePricingError::Arithmetic(PriceError::UnitMismatch));
    }
    Ok(StorageInputs {
        capacity,
        provisioned_iops,
        provisioned_throughput,
        capacity_offer,
        iops_offer,
        throughput_offer,
        inclusions,
    })
}

fn validate_component_currencies(
    components: &StorageComponents<'_>,
    currency: Currency,
) -> Result<(), StoragePricingError> {
    if components.capacity.total().currency() != currency
        || components.iops.total().currency() != currency
        || components.throughput.total().currency() != currency
    {
        return Err(StoragePricingError::Arithmetic(
            PriceError::CurrencyMismatch,
        ));
    }
    Ok(())
}

fn price_components<'a>(
    index: &'a PriceIndex,
    query: StorageQuery<'_>,
    capacity: UsageQuantity,
    provisioned_iops: UsageQuantity,
    provisioned_throughput: UsageQuantity,
    inclusions: StorageInclusions<'_>,
) -> Result<StorageComponents<'a>, StoragePricingError> {
    let (capacity_interval, capacity_price) = price_component(
        index,
        query,
        query.capacity_sku,
        query.capacity_dimensions,
        query.capacity_dimension,
        capacity,
    )?;
    let excess_iops = decision::excess_units(
        provisioned_iops.amount().scaled_units(),
        inclusions.included_iops.scaled_units(),
    )
    .ok_or(StoragePricingError::InvalidEvidence)?;
    let excess_throughput = decision::excess_units(
        provisioned_throughput.amount().scaled_units(),
        inclusions.included_throughput.scaled_units(),
    )
    .ok_or(StoragePricingError::InvalidEvidence)?;
    let iops_quantity =
        UsageQuantity::new(Unit::MonthlyIOPS, DecimalScaled::from_scaled(excess_iops))
            .map_err(StoragePricingError::Arithmetic)?;
    let (iops_interval, iops_price) = price_component(
        index,
        query,
        query.iops_sku,
        query.iops_dimensions,
        query.iops_dimension,
        iops_quantity,
    )?;
    let throughput_quantity = UsageQuantity::new(
        Unit::MonthlyThroughput,
        DecimalScaled::from_scaled(excess_throughput),
    )
    .map_err(StoragePricingError::Arithmetic)?;
    let (throughput_interval, throughput_price) = price_component(
        index,
        query,
        query.throughput_sku,
        query.throughput_dimensions,
        query.throughput_dimension,
        throughput_quantity,
    )?;
    if capacity_interval != iops_interval || capacity_interval != throughput_interval {
        return Err(StoragePricingError::InconsistentIntervals);
    }
    Ok(StorageComponents {
        interval: capacity_interval,
        capacity: capacity_price,
        iops: iops_price,
        throughput: throughput_price,
    })
}

fn price_component<'a>(
    index: &'a PriceIndex,
    query: StorageQuery<'_>,
    sku: &str,
    dimensions: &[(&str, &str)],
    dimension_code: &str,
    quantity: UsageQuantity,
) -> Result<((PriceInstant, Option<PriceInstant>), TieredPrice<'a>), StoragePricingError> {
    let offer = selected_offer(index, sku, dimensions)?;
    let anchor = resolve_component(index, offer, query, dimension_code, dimensions)?;
    let interval = (
        anchor.rate().effective_interval().starts_at(),
        anchor.rate().effective_interval().ends_at(),
    );
    let price = price_dimension(anchor, quantity)?;
    Ok((interval, price))
}

fn validate_index_scope(
    index: &PriceIndex,
    query: StorageQuery<'_>,
) -> Result<(), StoragePricingError> {
    if index.partition() != query.partition || index.region() != query.region {
        return Err(StoragePricingError::Selection(
            RateResolveError::RegionMismatch,
        ));
    }
    Ok(())
}

fn selected_offer<'a>(
    index: &'a PriceIndex,
    sku: &str,
    dimensions: &[(&str, &str)],
) -> Result<&'a SkuOffer, StoragePricingError> {
    index
        .sku(sku, dimensions)
        .ok_or(StoragePricingError::InvalidEvidence)
}

fn indexed_offer<'a>(
    index: &'a PriceIndex,
    sku: &str,
) -> Result<&'a SkuOffer, StoragePricingError> {
    index
        .products()
        .binary_search_by(|offer| offer.sku().cmp(sku))
        .ok()
        .and_then(|position| index.products().get(position))
        .ok_or(StoragePricingError::Unknown(
            StorageUnknownReason::MissingRate,
        ))
}

fn inclusion_values<'a>(
    index: &'a PriceIndex,
    capacity_offer: &'a SkuOffer,
    query: StorageQuery<'_>,
    evidence: &StorageInclusionEvidence<'_>,
) -> Result<StorageInclusions<'a>, StoragePricingError> {
    if !std::ptr::eq(evidence.source, index)
        || evidence.volume_api_name != "gp3"
        || evidence.sku != query.capacity_sku
        || evidence.service_code != query.service_code
        || capacity_offer.sku() != evidence.sku
        || attribute(capacity_offer, VOLUME_API_NAME_ATTRIBUTE) != Some(evidence.volume_api_name)
    {
        return Err(StoragePricingError::InvalidEvidence);
    }
    let volume_api_name = attribute(capacity_offer, VOLUME_API_NAME_ATTRIBUTE).ok_or(
        StoragePricingError::Unknown(StorageUnknownReason::MissingInclusions),
    )?;
    Ok(StorageInclusions {
        volume_api_name,
        included_iops: evidence.included_iops,
        included_throughput: evidence.included_throughput,
    })
}

fn validate_capacity_profile(
    offer: &SkuOffer,
    query: StorageQuery<'_>,
    volume_api_name: &str,
) -> Result<(), StoragePricingError> {
    validate_offer_scope(offer, query.region.as_str(), query.service_code)?;
    if attribute(offer, VOLUME_API_NAME_ATTRIBUTE) != Some(volume_api_name) {
        return Err(StoragePricingError::InvalidEvidence);
    }
    validate_usage_type(
        offer,
        query.capacity_usage_type,
        CAPACITY_USAGE_PREFIX,
        volume_api_name,
    )
}

fn validate_component_profile(
    offer: &SkuOffer,
    query: StorageQuery<'_>,
    usage_type: &str,
    prefix: &str,
    volume_api_name: &str,
) -> Result<(), StoragePricingError> {
    validate_offer_scope(offer, query.region.as_str(), query.service_code)?;
    if attribute(offer, VOLUME_API_NAME_ATTRIBUTE) != Some(volume_api_name) {
        return Err(StoragePricingError::InvalidEvidence);
    }
    validate_usage_type(offer, usage_type, prefix, volume_api_name)
}

fn validate_offer_scope(
    offer: &SkuOffer,
    region: &str,
    service_code: &str,
) -> Result<(), StoragePricingError> {
    if attribute(offer, "servicecode") != Some(service_code)
        || attribute(offer, "regionCode") != Some(region)
    {
        return Err(StoragePricingError::InvalidEvidence);
    }
    Ok(())
}

fn validate_usage_type(
    offer: &SkuOffer,
    usage_type: &str,
    expected_prefix: &str,
    volume_api_name: &str,
) -> Result<(), StoragePricingError> {
    if usage_type.strip_prefix(expected_prefix) != Some(volume_api_name)
        || attribute(offer, CUR_USAGE_TYPE_ATTRIBUTE) != Some(usage_type)
    {
        return Err(StoragePricingError::InvalidEvidence);
    }
    Ok(())
}

fn required_attribute<'a>(offer: &'a SkuOffer, key: &str) -> Result<&'a str, StoragePricingError> {
    attribute(offer, key).ok_or(StoragePricingError::Unknown(
        StorageUnknownReason::MissingInclusions,
    ))
}

fn attribute<'a>(offer: &'a SkuOffer, key: &str) -> Option<&'a str> {
    offer
        .dimensions()
        .iter()
        .find(|(field, _)| field == key)
        .map(|(_, value)| value.as_str())
}

fn resolve_component<'a>(
    index: &'a PriceIndex,
    offer: &'a SkuOffer,
    query: StorageQuery<'_>,
    dimension_code: &str,
    dimensions: &[(&str, &str)],
) -> Result<ResolvedRate<'a>, StoragePricingError> {
    resolve_rate(
        index,
        RateQuery {
            region: query.region,
            sku: offer.sku(),
            dimensions,
            term_type: query.term_type,
            dimension_code,
            currency: query.currency,
            at: query.at,
            tier: 0,
        },
    )
    .map_err(|error| match error {
        RateResolveError::Unpriced => {
            StoragePricingError::Unknown(StorageUnknownReason::UnpricedDimension)
        }
        other => StoragePricingError::Selection(other),
    })
}

fn price_dimension<'a>(
    anchor: ResolvedRate<'a>,
    quantity: UsageQuantity,
) -> Result<TieredPrice<'a>, StoragePricingError> {
    let first = anchor.rate();
    let metadata = anchor.metadata();
    let mut rates = Vec::new();
    let candidate_count = anchor
        .offer()
        .rates()
        .iter()
        .enumerate()
        .filter(|(position, rate)| {
            rate.term_type() == first.term_type()
                && rate.tier_identity() == first.tier_identity()
                && rate.unit() == first.unit()
                && rate.amount().currency() == first.amount().currency()
                && rate.effective_interval() == first.effective_interval()
                && anchor
                    .offer()
                    .rate_metadata(*position)
                    .is_some_and(|candidate| {
                        candidate.term_attributes() == metadata.term_attributes()
                            && candidate.applies_to() == metadata.applies_to()
                    })
        })
        .count();
    if candidate_count > MAX_RATES {
        return Err(StoragePricingError::Pricing(TieredPriceError::TooManyTiers));
    }
    rates
        .try_reserve_exact(candidate_count)
        .map_err(|_| StoragePricingError::AllocationFailed)?;
    for (position, rate) in anchor.offer().rates().iter().enumerate() {
        if rate.term_type() != first.term_type()
            || rate.tier_identity() != first.tier_identity()
            || rate.unit() != first.unit()
            || rate.amount().currency() != first.amount().currency()
            || rate.effective_interval() != first.effective_interval()
        {
            continue;
        }
        let Some(candidate) = anchor.offer().rate_metadata(position) else {
            continue;
        };
        if candidate.term_attributes() != metadata.term_attributes()
            || candidate.applies_to() != metadata.applies_to()
        {
            continue;
        }
        if let Some(resolved) = ResolvedRate::sibling_at(anchor, position) {
            if rates.len() >= MAX_RATES {
                return Err(StoragePricingError::Pricing(TieredPriceError::TooManyTiers));
            }
            let begin = DecimalScaled::parse(rate.begin_range())
                .map_err(StoragePricingError::Arithmetic)?;
            rates.push((begin.scaled_units(), resolved));
        }
    }
    rates.sort_unstable_by_key(|(begin, _)| *begin);
    let mut resolved = Vec::new();
    resolved
        .try_reserve_exact(rates.len())
        .map_err(|_| StoragePricingError::AllocationFailed)?;
    resolved.extend(rates.into_iter().map(|(_, rate)| rate));
    price_tiered_usage(&resolved, quantity).map_err(StoragePricingError::Pricing)
}
