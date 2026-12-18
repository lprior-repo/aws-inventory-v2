use super::p01::{DecimalScaled, Money, PriceError, Unit, UsageQuantity};
use super::p02::{IndexedRate, PriceIndex, RateMetadata, SkuOffer, MAX_RATES};
use super::rate::ResolvedRate;
use std::collections::HashMap;
use thiserror::Error;

pub(super) mod decision;
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) const QUANTITY_SCALE: i128 = 10_000_000_000;

#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct TieredCharge<'a> {
    rate: &'a IndexedRate,
    quantity: DecimalScaled,
    amount_units: i128,
    amount_remainder: i128,
}

impl PartialEq for TieredCharge<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.rate, other.rate)
            && self.quantity == other.quantity
            && self.amount_units == other.amount_units
            && self.amount_remainder == other.amount_remainder
    }
}

impl Eq for TieredCharge<'_> {}

impl<'a> TieredCharge<'a> {
    pub const fn rate(&self) -> &'a IndexedRate {
        self.rate
    }

    pub const fn quantity(&self) -> DecimalScaled {
        self.quantity
    }

    pub fn amount(&self) -> Result<Money, PriceError> {
        if self.amount_remainder != 0 {
            return Err(PriceError::InexactAmount);
        }
        Ok(Money::new(self.amount_units, self.rate.amount().currency()))
    }

    pub const fn amount_remainder(&self) -> i128 {
        self.amount_remainder
    }
}

#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct TieredPrice<'a> {
    source: &'a PriceIndex,
    unit: Unit,
    total: Money,
    charges: Vec<TieredCharge<'a>>,
}

impl PartialEq for TieredPrice<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.source, other.source)
            && self.unit == other.unit
            && self.total == other.total
            && self.charges == other.charges
    }
}

impl Eq for TieredPrice<'_> {}

impl<'a> TieredPrice<'a> {
    pub const fn source(&self) -> &'a PriceIndex {
        self.source
    }

    pub const fn unit(&self) -> Unit {
        self.unit
    }

    pub const fn total(&self) -> Money {
        self.total
    }

    pub fn charges(&self) -> &[TieredCharge<'a>] {
        &self.charges
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum TieredPriceError {
    #[error("no resolved rates were supplied")]
    Unpriced,
    #[error("too many resolved tiers were supplied")]
    TooManyTiers,
    #[error("resolved rates do not come from the same price source")]
    MixedSources,
    #[error("resolved rates do not belong to the same SKU offer")]
    MixedOffers,
    #[error("resolved rates have different normalized tier identities")]
    MixedRateIdentities,
    #[error("resolved rates use different offer term types")]
    MixedTermTypes,
    #[error("resolved rates have different term attributes or applicability")]
    MixedRateMetadata,
    #[error("resolved rates have different effective intervals")]
    MixedEffectiveIntervals,
    #[error("resolved rates use different currencies")]
    MixedCurrencies,
    #[error("resolved rate unit is unsupported or does not match the usage unit")]
    UnitMismatch,
    #[error("resolved rate has an invalid tier range")]
    InvalidTierRange,
    #[error("resolved tiers overlap, are unsorted, or have a gap")]
    DiscontinuousTiers,
    #[error("quantity exceeds the resolved tier coverage")]
    NoApplicableTier,
    #[error("tiered charge allocation failed")]
    AllocationFailed,
    #[error("tiered price calculation failed: {0}")]
    Price(#[from] PriceError),
}

#[derive(Clone, Copy)]
pub(super) struct Tier<'a> {
    pub(super) resolved: ResolvedRate<'a>,
    pub(super) begin: i128,
    pub(super) end: Option<i128>,
}

pub fn price_tiered_usage<'a>(
    rates: &[ResolvedRate<'a>],
    quantity: UsageQuantity,
) -> Result<TieredPrice<'a>, TieredPriceError> {
    let (source, currency, tiers) = collect_tiers(rates, quantity.unit())?;
    validate_tier_sequence(&tiers)?;
    let (total, charges) = calculate_tiers(&tiers, quantity, currency.currency())?;
    Ok(TieredPrice { source, unit: quantity.unit(), total, charges })
}

fn collect_tiers<'a>(
    rates: &[ResolvedRate<'a>],
    usage_unit: Unit,
) -> Result<(&'a PriceIndex, Money, Vec<Tier<'a>>), TieredPriceError> {
    if rates.is_empty() {
        return Err(TieredPriceError::Unpriced);
    }
    if rates.len() > MAX_RATES {
        return Err(TieredPriceError::TooManyTiers);
    }
    let first = *rates.first().ok_or(TieredPriceError::Unpriced)?;
    let first_rate = first.rate();
    let unit = indexed_unit(first_rate.unit()).ok_or(TieredPriceError::UnitMismatch)?;
    if unit != usage_unit {
        return Err(TieredPriceError::UnitMismatch);
    }
    let metadata_positions = if rates.len() > 1 {
        Some(rate_positions(rates, first.offer())?)
    } else {
        None
    };
    let first_metadata = metadata_positions
        .as_ref()
        .map(|positions| rate_metadata(first.offer(), first.rate(), positions))
        .transpose()?;
    let mut tiers = Vec::new();
    tiers
        .try_reserve_exact(rates.len())
        .map_err(|_| TieredPriceError::AllocationFailed)?;
    for resolved in rates.iter().copied() {
        tiers.push(collect_tier(
            resolved,
            first,
            first_metadata,
            metadata_positions.as_ref(),
            unit,
            usage_unit,
        )?);
    }
    Ok((first.source(), first_rate.amount(), tiers))
}

fn rate_positions(
    rates: &[ResolvedRate<'_>],
    offer: &SkuOffer,
) -> Result<HashMap<*const IndexedRate, Option<usize>>, TieredPriceError> {
    let mut positions = HashMap::new();
    positions
        .try_reserve(rates.len())
        .map_err(|_| TieredPriceError::AllocationFailed)?;
    for resolved in rates {
        positions
            .entry(std::ptr::from_ref(resolved.rate()))
            .or_insert(None);
    }
    for (position, rate) in offer.rates().iter().enumerate() {
        if let Some(index) = positions.get_mut(&std::ptr::from_ref(rate)) {
            *index = Some(position);
        }
    }
    Ok(positions)
}

fn rate_metadata<'a>(
    offer: &'a SkuOffer,
    rate: &IndexedRate,
    positions: &HashMap<*const IndexedRate, Option<usize>>,
) -> Result<RateMetadata<'a>, TieredPriceError> {
    let position = positions
        .get(&std::ptr::from_ref(rate))
        .copied()
        .flatten()
        .ok_or(TieredPriceError::MixedOffers)?;
    offer
        .rate_metadata(position)
        .ok_or(TieredPriceError::MixedOffers)
}

fn collect_tier<'a>(
    resolved: ResolvedRate<'a>,
    first: ResolvedRate<'a>,
    first_metadata: Option<RateMetadata<'a>>,
    metadata_positions: Option<&HashMap<*const IndexedRate, Option<usize>>>,
    expected_unit: Unit,
    usage_unit: Unit,
) -> Result<Tier<'a>, TieredPriceError> {
    let rate = resolved.rate();
    validate_rate_identity(resolved, first)?;
    if let (Some(first_metadata), Some(positions)) = (first_metadata, metadata_positions) {
        let metadata = rate_metadata(first.offer(), rate, positions)?;
        if metadata.term_attributes() != first_metadata.term_attributes()
            || metadata.applies_to() != first_metadata.applies_to()
        {
            return Err(TieredPriceError::MixedRateMetadata);
        }
    }
    let unit = indexed_unit(rate.unit()).ok_or(TieredPriceError::UnitMismatch)?;
    if unit != usage_unit || unit != expected_unit {
        return Err(TieredPriceError::UnitMismatch);
    }
    let begin = tier_bound(rate.begin_range())?;
    let (finite_end, end_limit) = if rate.end_range() == "Inf" {
        (false, 0)
    } else {
        (true, tier_bound(rate.end_range())?)
    };
    let end = if finite_end { Some(end_limit) } else { None };
    if !decision::tier_bounds_valid(begin, finite_end, end_limit) {
        return Err(TieredPriceError::InvalidTierRange);
    }
    Ok(Tier { resolved, begin, end })
}

fn tier_bound(value: &str) -> Result<i128, TieredPriceError> {
    DecimalScaled::parse(value)
        .map(DecimalScaled::scaled_units)
        .map_err(|_| TieredPriceError::InvalidTierRange)
}

fn validate_rate_identity(
    resolved: ResolvedRate<'_>,
    first: ResolvedRate<'_>,
) -> Result<(), TieredPriceError> {
    let rate = resolved.rate();
    let first_rate = first.rate();
    if !std::ptr::eq(first.source(), resolved.source()) {
        return Err(TieredPriceError::MixedSources);
    }
    if !std::ptr::eq(first.offer(), resolved.offer()) {
        return Err(TieredPriceError::MixedOffers);
    }
    if rate.tier_identity() != first_rate.tier_identity() {
        return Err(TieredPriceError::MixedRateIdentities);
    }
    if rate.term_type() != first_rate.term_type() {
        return Err(TieredPriceError::MixedTermTypes);
    }
    if rate.effective_interval() != first_rate.effective_interval() {
        return Err(TieredPriceError::MixedEffectiveIntervals);
    }
    if rate.amount().currency() != first_rate.amount().currency() {
        return Err(TieredPriceError::MixedCurrencies);
    }
    Ok(())
}

fn calculate_tiers<'a>(
    tiers: &[Tier<'a>],
    quantity: UsageQuantity,
    currency: super::p01::Currency,
) -> Result<(Money, Vec<TieredCharge<'a>>), TieredPriceError> {
    let total_quantity = quantity.amount().scaled_units();
    let mut charged_quantity = 0_i128;
    let mut total_units = 0_i128;
    let mut remainder = 0_i128;
    let mut charges = Vec::new();
    charges
        .try_reserve_exact(tiers.len())
        .map_err(|_| TieredPriceError::AllocationFailed)?;
    for tier in tiers {
        let (finite_end, end_limit) = match tier.end {
            Some(limit) => (true, limit),
            None => (false, 0),
        };
        let charge_units = decision::tier_quantity(
            total_quantity, tier.begin, finite_end, end_limit,
        )
            .ok_or(TieredPriceError::InvalidTierRange)?;
        charged_quantity = decision::checked_total(charged_quantity, charge_units)
            .ok_or(TieredPriceError::InvalidTierRange)?;
        let Some(charge) = calculate_tier(tier, charge_units)? else {
            continue;
        };
        total_units = decision::checked_total(total_units, charge.amount_units)
            .ok_or(TieredPriceError::Price(PriceError::Overflow))?;
        remainder = decision::checked_total(remainder, charge.amount_remainder)
            .ok_or(TieredPriceError::Price(PriceError::Overflow))?;
        charges.push(charge);
    }
    if charged_quantity != total_quantity {
        return Err(TieredPriceError::NoApplicableTier);
    }
    if remainder % QUANTITY_SCALE != 0 {
        return Err(TieredPriceError::Price(PriceError::InexactAmount));
    }
    total_units = decision::checked_total(total_units, remainder / QUANTITY_SCALE)
        .ok_or(TieredPriceError::Price(PriceError::Overflow))?;
    Ok((Money::new(total_units, currency), charges))
}

fn calculate_tier<'a>(
    tier: &Tier<'a>,
    charge_units: i128,
) -> Result<Option<TieredCharge<'a>>, TieredPriceError> {
    let rate = tier.resolved.rate();
    if charge_units == 0 {
        return Ok(None);
    }
    let (amount_units, amount_remainder) =
        decision::weighted_amount(rate.amount().scaled_units(), charge_units)?;
    Ok(Some(TieredCharge {
        rate,
        quantity: DecimalScaled::from_scaled(charge_units),
        amount_units,
        amount_remainder,
    }))
}

fn validate_tier_sequence(tiers: &[Tier<'_>]) -> Result<(), TieredPriceError> {
    let mut expected_begin = 0_i128;
    for (position, tier) in tiers.iter().enumerate() {
        if tier.begin != expected_begin {
            return Err(TieredPriceError::DiscontinuousTiers);
        }
        let Some(end) = tier.end else {
            return if position.checked_add(1) == Some(tiers.len()) {
                Ok(())
            } else {
                Err(TieredPriceError::DiscontinuousTiers)
            };
        };
        expected_begin = end;
    }
    Ok(())
}

fn indexed_unit(unit: &str) -> Option<Unit> {
    match unit {
        "Hrs" | "Hours" => Some(Unit::Hours),
        "GB-Mo" => Some(Unit::GBMonth),
        "Requests" => Some(Unit::Requests),
        "Concurrency" => Some(Unit::ProvisionedConcurrency),
        "Cache" => Some(Unit::CacheUnits),
        "Inference" => Some(Unit::InferenceUnits),
        "DatabaseThroughput" => Some(Unit::DatabaseThroughputUnits),
        "IOPS" => Some(Unit::IOPS),
        "IOPS-Mo" => Some(Unit::MonthlyIOPS),
        "Throughput" => Some(Unit::Throughput),
        "MBps-Mo" => Some(Unit::MonthlyThroughput),
        "Bytes" => Some(Unit::Bytes),
        _ => None,
    }
}
