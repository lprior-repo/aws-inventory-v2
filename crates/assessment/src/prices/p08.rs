use super::p01::{DecimalScaled, Money, PriceError, Unit, UsageQuantity};
use super::p02::{MAX_RATES, PriceIndex};
use super::p03::{price_tiered_usage, TieredPrice, TieredPriceError};
use super::rate::ResolvedRate;
use thiserror::Error;

mod decision;
pub use decision::CapacityDimension;

pub const MAX_CAPACITY_RESERVATIONS: usize = 4_096;
const MAX_RESOURCE_ID_BYTES: usize = 4_096;
const MAX_CAPACITY_UNITS: i128 = 1_000_000_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct UnitConversion<'sku> {
    sku: &'sku str,
    dimension: CapacityDimension,
    numerator: u64,
    denominator: u64,
}

impl<'sku> UnitConversion<'sku> {
    pub fn new(
        sku: &'sku str,
        dimension: CapacityDimension,
        numerator: u64,
        denominator: u64,
    ) -> Result<Self, CapacityPriceError> {
        if sku.is_empty() || sku.len() > MAX_RESOURCE_ID_BYTES {
            return Err(CapacityPriceError::InvalidSku);
        }
        if !decision::conversion_is_positive(numerator, denominator) {
            return Err(CapacityPriceError::InvalidConversion);
        }
        Ok(Self { sku, dimension, numerator, denominator })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReservedHours<'a> {
    resource_id: &'a str,
    starts_at_seconds: i64,
    ends_at_seconds: i64,
    capacity: DecimalScaled,
}

impl<'a> ReservedHours<'a> {
    #[cfg_attr(flux, flux::sig(fn(resource_id: &'a str, starts_at_seconds: i64, ends_at_seconds: i64{starts_at_seconds < ends_at_seconds}, capacity: DecimalScaled) -> Result<ReservedHours<'a>, CapacityPriceError>))]
    pub fn new(
        resource_id: &'a str,
        starts_at_seconds: i64,
        ends_at_seconds: i64,
        capacity: DecimalScaled,
    ) -> Result<Self, CapacityPriceError> {
        if resource_id.is_empty()
            || resource_id.len() > MAX_RESOURCE_ID_BYTES
            || starts_at_seconds >= ends_at_seconds
        {
            return Err(CapacityPriceError::InvalidInterval);
        }
        if capacity.scaled_units() < 0 {
            return Err(CapacityPriceError::NegativeQuantity);
        }
        if capacity.scaled_units() > MAX_CAPACITY_UNITS {
            return Err(CapacityPriceError::QuantityTooLarge);
        }
        Ok(Self {
            resource_id,
            starts_at_seconds,
            ends_at_seconds,
            capacity,
        })
    }
}

#[derive(Clone, Copy)]
pub struct ProvisionedCapacityQuery<'reservations, 'resource, 'sku> {
    conversion: UnitConversion<'sku>,
    reservations: &'reservations [ReservedHours<'resource>],
}

impl<'reservations, 'resource, 'sku> ProvisionedCapacityQuery<'reservations, 'resource, 'sku> {
    pub const fn new(
        conversion: UnitConversion<'sku>,
        reservations: &'reservations [ReservedHours<'resource>],
    ) -> Self {
        Self { conversion, reservations }
    }
}

pub struct CapacityCharge<'rates, 'input> {
    resource_id: &'input str,
    quantity: UsageQuantity,
    price: TieredPrice<'rates>,
}

impl<'rates, 'input> CapacityCharge<'rates, 'input> {
    pub const fn resource_id(&self) -> &'input str {
        self.resource_id
    }

    pub const fn quantity(&self) -> UsageQuantity {
        self.quantity
    }

    pub const fn amount(&self) -> Money {
        self.price.total()
    }

    pub const fn tiered_price(&self) -> &TieredPrice<'rates> {
        &self.price
    }
}

pub struct ProvisionedCapacityPrice<'rates, 'input> {
    source: &'rates PriceIndex,
    dimension: CapacityDimension,
    total: Money,
    charges: Vec<CapacityCharge<'rates, 'input>>,
}

impl<'rates, 'input> ProvisionedCapacityPrice<'rates, 'input> {
    pub const fn source(&self) -> &'rates PriceIndex {
        self.source
    }

    pub const fn dimension(&self) -> CapacityDimension {
        self.dimension
    }

    pub const fn total(&self) -> Money {
        self.total
    }

    pub fn charges(&self) -> &[CapacityCharge<'rates, 'input>] {
        &self.charges
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum CapacityPriceError {
    #[error("no resolved price dimension was supplied")]
    UnpricedDimension,
    #[error("the resolved price dimension is not a known capacity dimension")]
    UnknownDimension,
    #[error("the resolved price unit does not match the requested capacity dimension")]
    UnitMismatch,
    #[error("the capacity conversion SKU is invalid")]
    InvalidSku,
    #[error("the resolved SKU does not match its capacity conversion metadata")]
    SkuMismatch,
    #[error("resolved capacity rates mix price book sources")]
    MixedSources,
    #[error("resolved capacity rates mix SKU offers")]
    MixedOffers,
    #[error("resolved capacity rates mix logical rate dimensions or offer terms")]
    MixedRateIdentities,
    #[error("too many price tiers were supplied")]
    TooManyTiers,
    #[error("capacity conversion factors must both be positive")]
    InvalidConversion,
    #[error("the reservation identity or interval is invalid")]
    InvalidInterval,
    #[error("reservation capacity cannot be negative")]
    NegativeQuantity,
    #[error("reservation capacity exceeds the supported bound")]
    QuantityTooLarge,
    #[error("capacity conversion is not exactly representable at scale 10")]
    InexactConversion,
    #[error("the capacity calculation overflowed")]
    Overflow,
    #[error("too many reservations were supplied")]
    TooManyReservations,
    #[error("overlapping reservations for one resource disagree on capacity")]
    OverlappingCapacityConflict,
    #[error("capacity pricing allocation failed")]
    AllocationFailed,
    #[error("capacity tiered pricing failed: {0}")]
    Tiered(#[from] TieredPriceError),
    #[error("capacity money calculation failed: {0}")]
    Price(#[from] PriceError),
}

#[cfg_attr(flux, flux::sig(fn(rates: &[ResolvedRate<'rates>], query: ProvisionedCapacityQuery<'reservations, 'input, 'sku>) -> Result<ProvisionedCapacityPrice<'rates, 'input>, CapacityPriceError>))]
pub fn price_provisioned_capacity<'rates, 'reservations, 'input, 'sku>(
    rates: &[ResolvedRate<'rates>],
    query: ProvisionedCapacityQuery<'reservations, 'input, 'sku>,
) -> Result<ProvisionedCapacityPrice<'rates, 'input>, CapacityPriceError> {
    validate_request(rates, query)?;
    let unit = usage_unit(query.conversion.dimension);
    let zero = UsageQuantity::new(unit, DecimalScaled::from_scaled(0))?;
    let empty_price = price_tiered_usage(rates, zero)?;
    price_reservations(rates, query, unit, empty_price)
}

fn validate_request<'sku>(
    rates: &[ResolvedRate<'_>],
    query: ProvisionedCapacityQuery<'_, '_, 'sku>,
) -> Result<(), CapacityPriceError> {
    if rates.is_empty() {
        return Err(CapacityPriceError::UnpricedDimension);
    }
    if rates.len() > MAX_RATES {
        return Err(CapacityPriceError::TooManyTiers);
    }
    if query.reservations.len() > MAX_CAPACITY_RESERVATIONS {
        return Err(CapacityPriceError::TooManyReservations);
    }
    validate_capacity_rates(rates, query.conversion)
}

fn price_reservations<'rates, 'reservations, 'input, 'sku>(
    rates: &[ResolvedRate<'rates>],
    query: ProvisionedCapacityQuery<'reservations, 'input, 'sku>,
    unit: Unit,
    empty_price: TieredPrice<'rates>,
) -> Result<ProvisionedCapacityPrice<'rates, 'input>, CapacityPriceError> {
    let ordered = reservation_order(query.reservations)?;
    let mut charges = Vec::new();
    charges
        .try_reserve_exact(ordered.len())
        .map_err(|_| CapacityPriceError::AllocationFailed)?;
    let mut total = empty_price.total();
    let pricing = ChargePricing { rates, query, unit };
    let mut position = 0usize;
    while let Some(first) = ordered.get(position).copied() {
        let (start, end, capacity, next_position) = merged_interval(&ordered, position, first)?;
        total = append_charge(&mut charges, &pricing, first.resource_id, start, end, capacity, total)?;
        position = next_position;
    }
    Ok(ProvisionedCapacityPrice {
        source: empty_price.source(),
        dimension: query.conversion.dimension,
        total,
        charges,
    })
}

fn reservation_order<'reservations, 'input>(
    reservations: &'reservations [ReservedHours<'input>],
) -> Result<Vec<&'reservations ReservedHours<'input>>, CapacityPriceError> {
    let mut ordered: Vec<&'reservations ReservedHours<'input>> = Vec::new();
    ordered
        .try_reserve_exact(reservations.len())
        .map_err(|_| CapacityPriceError::AllocationFailed)?;
    ordered.extend(reservations.iter());
    ordered.sort_unstable_by(|left, right| {
        left.resource_id
            .cmp(right.resource_id)
            .then_with(|| left.starts_at_seconds.cmp(&right.starts_at_seconds))
            .then_with(|| left.ends_at_seconds.cmp(&right.ends_at_seconds))
    });
    Ok(ordered)
}


fn validate_capacity_rates<'sku>(
    rates: &[ResolvedRate<'_>],
    conversion: UnitConversion<'sku>,
) -> Result<(), CapacityPriceError> {
    let Some(first) = rates.first() else {
        return Err(CapacityPriceError::UnpricedDimension);
    };
    let first_rate = first.rate();
    for resolved in rates {
        if !std::ptr::eq(first.source(), resolved.source()) {
            return Err(CapacityPriceError::MixedSources);
        }
        if !std::ptr::eq(first.offer(), resolved.offer()) {
            return Err(CapacityPriceError::MixedOffers);
        }
        let rate = resolved.rate();
        if rate.tier_identity() != first_rate.tier_identity() {
            return Err(CapacityPriceError::MixedRateIdentities);
        }
        if resolved.offer().sku() != conversion.sku {
            return Err(CapacityPriceError::SkuMismatch);
        }
        let indexed = decision::classify_indexed_unit(resolved.rate().unit());
        let Some(actual) = decision::dimension_for_unit(indexed) else {
            return if indexed == decision::IndexedUnit::Requests {
                Err(CapacityPriceError::UnitMismatch)
            } else {
                Err(CapacityPriceError::UnknownDimension)
            };
        };
        if !decision::dimension_matches(conversion.dimension, actual) {
            return Err(CapacityPriceError::UnitMismatch);
        }
    }
    Ok(())
}


fn usage_unit(dimension: CapacityDimension) -> Unit {
    match dimension {
        CapacityDimension::Concurrency => Unit::ProvisionedConcurrency,
        CapacityDimension::Cache => Unit::CacheUnits,
        CapacityDimension::Inference => Unit::InferenceUnits,
        CapacityDimension::DatabaseThroughput => Unit::DatabaseThroughputUnits,
    }
}


#[cfg_attr(flux, flux::sig(fn<'a>(reservations: &[&'a ReservedHours<'_>], position: usize, first: &'a ReservedHours<'_>) -> Result<(i64, i64, DecimalScaled, usize), CapacityPriceError>))]
fn merged_interval(
    reservations: &[&ReservedHours<'_>],
    position: usize,
    first: &ReservedHours<'_>,
) -> Result<(i64, i64, DecimalScaled, usize), CapacityPriceError> {
    let start = first.starts_at_seconds;
    let mut end = first.ends_at_seconds;
    let capacity = first.capacity;
    let mut next_position = position
        .checked_add(1)
        .ok_or(CapacityPriceError::Overflow)?;
    while let Some(next) = reservations.get(next_position) {
        if next.resource_id != first.resource_id || next.starts_at_seconds > end {
            break;
        }
        if next.starts_at_seconds < end && next.capacity != capacity {
            return Err(CapacityPriceError::OverlappingCapacityConflict);
        }
        if next.capacity != capacity {
            break;
        }
        end = end.max(next.ends_at_seconds);
        next_position = next_position
            .checked_add(1)
            .ok_or(CapacityPriceError::Overflow)?;
    }
    Ok((start, end, capacity, next_position))
}

struct ChargePricing<'slice, 'rates, 'reservations, 'input, 'sku> {
    rates: &'slice [ResolvedRate<'rates>],
    query: ProvisionedCapacityQuery<'reservations, 'input, 'sku>,
    unit: Unit,
}

fn append_charge<'slice, 'rates, 'reservations, 'input, 'sku>(
    charges: &mut Vec<CapacityCharge<'rates, 'input>>,
    pricing: &ChargePricing<'slice, 'rates, 'reservations, 'input, 'sku>,
    resource_id: &'input str,
    starts_at_seconds: i64,
    ends_at_seconds: i64,
    capacity: DecimalScaled,
    total: Money,
) -> Result<Money, CapacityPriceError> {
    let duration = ends_at_seconds
        .checked_sub(starts_at_seconds)
        .ok_or(CapacityPriceError::Overflow)?;
    let scaled_quantity = decision::capacity_quantity(
        capacity.scaled_units(),
        duration,
        pricing.query.conversion.numerator,
        pricing.query.conversion.denominator,
    )
    .map_err(map_conversion_error)?;
    let quantity = UsageQuantity::new(pricing.unit, DecimalScaled::from_scaled(scaled_quantity))?;
    let price = price_tiered_usage(pricing.rates, quantity)?;
    let next_total = total.checked_add(price.total())?;
    charges.push(CapacityCharge {
        resource_id,
        quantity,
        price,
    });
    Ok(next_total)
}

fn map_conversion_error(error: decision::ConversionError) -> CapacityPriceError {
    match error {
        decision::ConversionError::NegativeCapacity => CapacityPriceError::NegativeQuantity,
        decision::ConversionError::InvalidDuration => CapacityPriceError::InvalidInterval,
        decision::ConversionError::InvalidFactor => CapacityPriceError::InvalidConversion,
        decision::ConversionError::Inexact => CapacityPriceError::InexactConversion,
        decision::ConversionError::Overflow => CapacityPriceError::Overflow,
    }
}
