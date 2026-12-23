#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn checked_product_fits(bytes: i128, rate: i128) -> bool {
        i128::MIN as int <= bytes as int * rate as int
            && bytes as int * rate as int <= i128::MAX as int
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(bytes: i128, rate: i128) -> Option<i128[bytes * rate]>[
i128::MIN <= bytes * rate && bytes * rate <= i128::MAX
])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == checked_product_fits(bytes, rate),
    result.is_some() ==> result->Some_0 as int == bytes as int * rate as int,
))]
pub(crate) fn checked_product(bytes: i128, rate: i128) -> Option<i128> {
    bytes.checked_mul(rate)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (quantity >= 0),
))]
#[cfg_attr(flux, flux::sig(fn(quantity: i128) -> bool[quantity >= 0]))]
pub(crate) fn nonnegative_quantity(quantity: i128) -> bool {
    quantity >= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (rate >= 0),
))]
#[cfg_attr(flux, flux::sig(fn(rate: i128) -> bool[rate >= 0]))]
pub(crate) fn nonnegative_rate(rate: i128) -> bool {
    rate >= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (delta > 0 && delta >= threshold),
))]
#[cfg_attr(
    flux,
    flux::sig(fn(delta: i128, threshold: i128) -> bool{result: result == (delta > 0 && delta >= threshold)})
)]
pub(crate) fn price_at_or_above_threshold(delta: i128, threshold: i128) -> bool {
    delta > 0 && delta >= threshold
}
