#[cfg(flux)]
extern crate flux_core;

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128)
    -> Option<i128[left * right]>[
        i128::MIN as int <= left as int * right as int
            && left as int * right as int <= i128::MAX as int
    ]
))]
pub(super) fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(bytes: i128, standard_rate: i128, cold_rate: i128)
    -> Option<i128[bytes * standard_rate - bytes * cold_rate]>[
        i128::MIN as int <= bytes as int * standard_rate as int
            && bytes as int * standard_rate as int <= i128::MAX as int
            && i128::MIN as int <= bytes as int * cold_rate as int
            && bytes as int * cold_rate as int <= i128::MAX as int
            && i128::MIN as int <= bytes as int * standard_rate as int - bytes as int * cold_rate as int
            && bytes as int * standard_rate as int - bytes as int * cold_rate as int <= i128::MAX as int
    ]
))]
pub(super) fn checked_cold_delta(
    bytes: i128,
    standard_rate: i128,
    cold_rate: i128,
) -> Option<i128> {
    let standard_cost = checked_product(bytes, standard_rate)?;
    let cold_cost = checked_product(bytes, cold_rate)?;
    standard_cost.checked_sub(cold_cost)
}

#[cfg_attr(flux, flux::sig(fn(signal: i128, threshold: i128) -> bool[signal >= threshold]))]
pub(super) const fn at_or_above(signal: i128, threshold: i128) -> bool {
    signal >= threshold
}

#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> bool[
    delta > 0 && delta >= threshold
]))]
pub(super) const fn positive_savings_at_threshold(delta: i128, threshold: i128) -> bool {
    delta > 0 && delta >= threshold
}
