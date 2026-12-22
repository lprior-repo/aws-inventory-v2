#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn product_fits(left: i128, right: i128) -> bool {
        i128::MIN as int <= left as int * right as int
            && left as int * right as int <= i128::MAX as int
    }

    pub open spec fn cold_delta_fits(bytes: i128, standard_rate: i128, cold_rate: i128) -> bool {
        let standard = bytes as int * standard_rate as int;
        let cold = bytes as int * cold_rate as int;
        i128::MIN as int <= standard
            && standard <= i128::MAX as int
            && i128::MIN as int <= cold
            && cold <= i128::MAX as int
            && i128::MIN as int <= standard - cold
            && standard - cold <= i128::MAX as int
    }

    pub open spec fn checked_difference_fits(left: i128, right: i128) -> bool {
        i128::MIN as int <= left as int - right as int
            && left as int - right as int <= i128::MAX as int
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(left: i128, right: i128) -> Option<i128[left * right]>[
        i128::MIN <= left * right && left * right <= i128::MAX
    ])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == product_fits(left, right),
    result.is_some() ==> result->Some_0 as int == left as int * right as int,
))]
pub(super) fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(
    flux,
    flux::sig(fn(left: i128, right: i128) -> Option<i128[left - right]>[
        i128::MIN <= left - right && left - right <= i128::MAX
    ])
)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == checked_difference_fits(left, right),
    result.is_some() ==> result->Some_0 as int == left as int - right as int,
))]
pub(super) fn checked_difference(left: i128, right: i128) -> Option<i128> {
    left.checked_sub(right)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(bytes: i128, standard_rate: i128, cold_rate: i128) -> Option<i128[bytes * standard_rate - bytes * cold_rate]>[
        i128::MIN <= bytes * standard_rate && bytes * standard_rate <= i128::MAX
            && i128::MIN <= bytes * cold_rate && bytes * cold_rate <= i128::MAX
            && i128::MIN <= bytes * standard_rate - bytes * cold_rate
            && bytes * standard_rate - bytes * cold_rate <= i128::MAX
    ])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == cold_delta_fits(bytes, standard_rate, cold_rate),
    result.is_some() ==> result->Some_0 as int
        == bytes as int * standard_rate as int - bytes as int * cold_rate as int,
))]
pub(super) fn checked_cold_delta(
    bytes: i128,
    standard_rate: i128,
    cold_rate: i128,
) -> Option<i128> {
    let standard_cost = checked_product(bytes, standard_rate)?;
    let cold_cost = checked_product(bytes, cold_rate)?;
    checked_difference(standard_cost, cold_cost)
}

#[cfg_attr(flux, flux::sig(fn(signal: i128, threshold: i128) -> bool[signal >= threshold]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (signal >= threshold)))]
pub(super) const fn at_or_above(signal: i128, threshold: i128) -> bool {
    signal >= threshold
}
#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> bool[delta > 0 && delta >= threshold]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (delta > 0 && delta >= threshold)))]
pub(super) const fn positive_savings_at_threshold(delta: i128, threshold: i128) -> bool {
    delta > 0 && delta >= threshold
}
