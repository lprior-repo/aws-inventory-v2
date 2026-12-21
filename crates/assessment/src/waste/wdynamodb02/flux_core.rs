//! Pure arithmetic and dimension gates shared by DynamoDB production policy and Flux.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(provisioned: i128, consumed: i128) -> Option<i128[provisioned - consumed]>[
    i128::MIN <= provisioned - consumed && provisioned - consumed <= i128::MAX
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (i128::MIN as int <= provisioned as int - consumed as int <= i128::MAX as int),
    result is Some ==> result->Some_0 as int == provisioned as int - consumed as int,
))]
pub fn checked_excess_units(provisioned: i128, consumed: i128) -> Option<i128> {
    provisioned.checked_sub(consumed)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(excess_units: i128) -> Option<i128[excess_units * 730]>[
    i128::MIN <= excess_units * 730 && excess_units * 730 <= i128::MAX
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (i128::MIN as int <= excess_units as int * 730 <= i128::MAX as int),
    result is Some ==> result->Some_0 as int == excess_units as int * 730,
))]
pub fn checked_monthly_unit_hours(excess_units: i128) -> Option<i128> {
    excess_units.checked_mul(730)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(unit_hours: i128, rate: i128) -> Option<i128[unit_hours * rate]>[
    i128::MIN <= unit_hours * rate && unit_hours * rate <= i128::MAX
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (i128::MIN as int <= unit_hours as int * rate as int <= i128::MAX as int),
    result is Some ==> result->Some_0 as int == unit_hours as int * rate as int,
))]
pub fn checked_price(unit_hours: i128, rate: i128) -> Option<i128> {
    unit_hours.checked_mul(rate)
}

#[cfg_attr(flux, flux::sig(fn(rate: i128) -> bool[rate >= 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (rate >= 0),))]
pub fn rate_is_nonnegative(rate: i128) -> bool {
    rate >= 0
}

/// Exact production sequence: excess units, 730-hour month normalization, price.
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(provisioned: i128, consumed: i128, rate: i128) -> Option<i128[(provisioned - consumed) * 730 * rate]>[
    i128::MIN <= provisioned - consumed && provisioned - consumed <= i128::MAX
        && i128::MIN <= (provisioned - consumed) * 730
        && (provisioned - consumed) * 730 <= i128::MAX
        && i128::MIN <= (provisioned - consumed) * 730 * rate
        && (provisioned - consumed) * 730 * rate <= i128::MAX
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (
        i128::MIN as int <= provisioned as int - consumed as int <= i128::MAX
            && i128::MIN as int <= (provisioned as int - consumed as int) * 730
            && (provisioned as int - consumed as int) * 730 <= i128::MAX as int
            && i128::MIN as int <= (provisioned as int - consumed as int) * 730 * rate as int
            && (provisioned as int - consumed as int) * 730 * rate as int <= i128::MAX as int
    ),
    result.is_some() ==> result->Some_0 as int
        == (provisioned as int - consumed as int) * 730 * rate as int,
))]
pub fn checked_monthly_cost(provisioned: i128, consumed: i128, rate: i128) -> Option<i128> {
    match checked_excess_units(provisioned, consumed) {
        Some(excess_units) => match checked_monthly_unit_hours(excess_units) {
            Some(unit_hours) => match checked_price(unit_hours, rate) {
                Some(monthly_cost) => Some(monthly_cost),
                None => None,
            },
            None => None,
        },
        None => None,
    }
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == Some(7300),))]
fn monthly_cost_example() -> Option<i128> {
    checked_monthly_cost(10, 0, 1)
}

#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool[cost > 0 && cost >= threshold]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (cost > 0 && cost >= threshold),
    (cost == 0 && threshold == 0) ==> !result,
))]
pub fn cost_meets_threshold(cost: i128, threshold: i128) -> bool {
    cost > 0 && cost >= threshold
}

#[cfg_attr(flux, flux::sig(fn(check_is_read: bool, evidence_is_read: bool) -> bool[check_is_read == evidence_is_read]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (check_is_read == evidence_is_read),))]
pub fn check_dimension_matches(check_is_read: bool, evidence_is_read: bool) -> bool {
    check_is_read == evidence_is_read
}
