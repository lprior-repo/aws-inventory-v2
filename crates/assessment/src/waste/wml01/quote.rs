use thiserror::Error;

use super::decision::{HOURS_PER_DAY, OBSERVATION_DAYS, QuoteBinding, RateQuote};
use crate::prices::p01::{Currency, DecimalScaled, PriceError, Unit, UsageQuantity};
use crate::prices::p02::PriceIndex;
use crate::prices::quote::{ItemPricingError, ItemRateQuery, price_item_quantity};

const FIXED_POINT_SCALE: i128 = 10_000_000_000;
const MINOR_UNITS_PER_MICRO_USD: i128 = 10_000;
pub(super) const ELIGIBLE_SERVICE_CODE: &str = "AmazonSageMaker";

/// Digest of the region and service code a quote was priced under.
pub(super) fn pricing_scope_digest(region: &str, service_code: &str) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"aws-inventory/wml01-pricing-scope/v1\0");
    hasher.update(region.as_bytes());
    hasher.update(b"\0");
    hasher.update(service_code.as_bytes());
    *hasher.finalize().as_bytes()
}

/// Digest of an instance type; binds the endpoint's type to a priced rate.
pub fn instance_type_digest(instance_type: &str) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"aws-inventory/wml01-instance-type/v1\0");
    hasher.update(instance_type.as_bytes());
    *hasher.finalize().as_bytes()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum PairedQuoteError {
    #[error("the paired quote must be priced in USD")]
    NonUsdCurrency,
    #[error("the rate query must price exactly the binding's instance type")]
    InstanceTypeMismatch,
    #[error("replica-hour quantity cannot be represented")]
    QuantityOverflow,
    #[error("priced amount is not a whole number of micro-USD")]
    FractionalMicros,
    #[error("paired quote quantity is invalid: {0}")]
    Quantity(#[from] PriceError),
    #[error("paired quote pricing failed: {0}")]
    Pricing(#[from] ItemPricingError),
}

pub fn price_paired_quote(
    index: &PriceIndex,
    binding: QuoteBinding,
    query: ItemRateQuery<'_>,
) -> Result<RateQuote, PairedQuoteError> {
    if query.currency != Currency::USD {
        return Err(PairedQuoteError::NonUsdCurrency);
    }
    let mut instance_types = query
        .dimensions
        .iter()
        .filter(|(name, _)| *name == "instanceType")
        .map(|(_, value)| *value);
    match (instance_types.next(), instance_types.next()) {
        (Some(value), None) if instance_type_digest(value) == binding.instance_type_digest => {}
        _ => return Err(PairedQuoteError::InstanceTypeMismatch),
    }
    let baseline = priced_micros(index, query, binding.baseline_replicas)?;
    let alternative = priced_micros(index, query, binding.alternative_replicas)?;
    let pricing_scope = pricing_scope_digest(query.region.as_str(), query.service_code);
    Ok(RateQuote::paired(
        binding,
        baseline,
        alternative,
        pricing_scope,
    ))
}

fn priced_micros(
    index: &PriceIndex,
    query: ItemRateQuery<'_>,
    replicas: u64,
) -> Result<i128, PairedQuoteError> {
    let scaled_hours = replica_hours_scaled(replicas).ok_or(PairedQuoteError::QuantityOverflow)?;
    let quantity = UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(scaled_hours))?;
    let amount = price_item_quantity(index, query, quantity)?
        .priced()
        .amount();
    if amount.currency() != Currency::USD {
        return Err(PairedQuoteError::NonUsdCurrency);
    }
    let minor = amount.scaled_units();
    if minor % MINOR_UNITS_PER_MICRO_USD != 0 {
        return Err(PairedQuoteError::FractionalMicros);
    }
    Ok(minor / MINOR_UNITS_PER_MICRO_USD)
}

fn replica_hours_scaled(replicas: u64) -> Option<i128> {
    let days = i128::try_from(OBSERVATION_DAYS).ok()?;
    i128::from(replicas)
        .checked_mul(days)?
        .checked_mul(HOURS_PER_DAY)?
        .checked_mul(FIXED_POINT_SCALE)
}
