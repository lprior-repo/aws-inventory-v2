//! Exact arithmetic decisions shared by the deployed backup classifier and Flux.

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(bytes: i128, rate: i128) -> Option<i128[bytes * rate]>[i128::MIN <= bytes * rate && bytes * rate <= i128::MAX])
)]
pub(crate) fn checked_product(bytes: i128, rate: i128) -> Option<i128> {
    bytes.checked_mul(rate)
}

#[cfg_attr(flux, flux::sig(fn(rate: i128) -> bool{result: result == (rate >= 0)}))]
pub(crate) fn nonnegative_rate(rate: i128) -> bool {
    rate >= 0
}

#[cfg_attr(
    flux,
    flux::sig(fn(delta: i128, threshold: i128) -> bool{result: result == (delta > 0 && delta >= threshold)})
)]
pub(crate) fn price_at_or_above_threshold(delta: i128, threshold: i128) -> bool {
    delta > 0 && delta >= threshold
}
