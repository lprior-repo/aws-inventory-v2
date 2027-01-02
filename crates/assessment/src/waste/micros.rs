#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> bool[delta > 0 && delta >= threshold]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (delta > 0 && delta >= threshold)))]
pub(crate) const fn meets_threshold(delta: i128, threshold: i128) -> bool {
    delta > 0 && delta >= threshold
}

#[cfg(inventory_verus)]
verus! {
pub open spec fn truncated_micros_spec(raw: int) -> int {
    if raw >= 0int {
        raw / 10_000int
    } else {
        0int - ((0int - (raw + 1int)) / 10_000int)
            - (if (0int - (raw + 1int)) % 10_000int == 9_999int { 1int } else { 0int })
    }
}
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(raw: i128) -> i128[if raw >= 0 { raw / 10_000 } else { 0 - ((0 - (raw + 1)) / 10_000) - if ((0 - (raw + 1)) % 10_000 == 9_999) { 1 } else { 0 } }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result as int == truncated_micros_spec(raw as int)))]
#[allow(
    clippy::arithmetic_side_effects,
    reason = "the negative-input transformation keeps every intermediate within i128 and the Flux and Verus specifications define the same truncation"
)]
pub(crate) fn truncated_micros(raw: i128) -> i128 {
    if raw < 0 {
        let magnitude_minus_one = 0 - (raw + 1);
        let quotient = magnitude_minus_one / 10_000;
        let round_up = if magnitude_minus_one % 10_000 == 9_999 {
            1
        } else {
            0
        };
        0 - quotient - round_up
    } else {
        raw / 10_000
    }
}

#[cfg(test)]
mod tests {
    use super::truncated_micros;

    #[test]
    fn signed_extremes_and_negative_whole_micros_truncate_toward_zero() {
        for raw in [i128::MIN, -20_001, -20_000, -19_999, i128::MAX] {
            assert_eq!(truncated_micros(raw), raw / 10_000, "{raw}");
        }
    }
}
