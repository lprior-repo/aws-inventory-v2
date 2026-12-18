use super::super::p01::PriceError;
use super::TieredPriceError;

pub mod numeric;

pub(super) use numeric::tier_bounds_valid;
pub(super) use numeric::tier_quantity;
pub(super) use numeric::checked_total;

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(rate_units: i128, quantity_units: i128) -> Result<(i128, i128), TieredPriceError>))]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) fn weighted_amount(
    rate_units: i128,
    quantity_units: i128,
) -> Result<(i128, i128), TieredPriceError> {
    if quantity_units < 0 {
        return Err(TieredPriceError::Price(PriceError::NegativeQuantity));
    }
    numeric::weighted_amount(rate_units, quantity_units)
        .ok_or(TieredPriceError::Price(PriceError::Overflow))
}
