#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::refined_by(
    check_kind: int,
    identity_retention_valid: bool,
    spend: int,
    usage_binding_is_zero: bool,
    lookback_hours: int,
    threshold: int,
))]
#[derive(Clone, Copy)]
pub(crate) struct EligibilityInput {
    #[cfg_attr(flux, flux::field(u8[check_kind]))]
    pub(crate) check_kind: u8,
    #[cfg_attr(flux, flux::field(bool[identity_retention_valid]))]
    pub(crate) identity_retention_valid: bool,
    #[cfg_attr(flux, flux::field(i128[spend]))]
    pub(crate) spend: i128,
    #[cfg_attr(flux, flux::field(bool[usage_binding_is_zero]))]
    pub(crate) usage_binding_is_zero: bool,
    #[cfg_attr(flux, flux::field(i128[lookback_hours]))]
    pub(crate) lookback_hours: i128,
    #[cfg_attr(flux, flux::field(i128[threshold]))]
    pub(crate) threshold: i128,
}

#[cfg_attr(flux, flux::sig(fn(input: EligibilityInput) -> bool[
    (input.check_kind == 1 || input.check_kind == 2)
        && input.identity_retention_valid && input.spend > 0
        && input.usage_binding_is_zero && input.lookback_hours > 0
        && input.spend >= input.threshold
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == ((input.check_kind == 1 || input.check_kind == 2)
        && input.identity_retention_valid && input.spend > 0
        && input.usage_binding_is_zero && input.lookback_hours > 0
        && input.spend >= input.threshold),
))]
pub(crate) fn eligible_for_savings(input: EligibilityInput) -> bool {
    (input.check_kind == 1 || input.check_kind == 2)
        && input.identity_retention_valid
        && input.spend > 0
        && input.usage_binding_is_zero
        && input.lookback_hours > 0
        && input.spend >= input.threshold
}

#[cfg_attr(flux, flux::sig(fn(scaled_amount: i128) -> Option<i128[scaled_amount / 10_000]>[scaled_amount >= 0 && scaled_amount % 10_000 == 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (scaled_amount >= 0 && scaled_amount % 10_000 == 0),
    result.is_some() ==> result.unwrap() == scaled_amount / 10000,
))]
pub(crate) fn monthly_spend_usd_micros(scaled_amount: i128) -> Option<i128> {
    if scaled_amount < 0 || scaled_amount % 10_000 != 0 {
        None
    } else {
        Some(scaled_amount / 10_000)
    }
}

#[cfg(any(flux, inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(scaled_amount: i128) -> bool[scaled_amount > 0 && scaled_amount <= i128::MAX / 1_000_000]))]
pub(crate) fn rate_product_fits(scaled_amount: i128) -> bool {
    scaled_amount > 0 && scaled_amount <= i128::MAX / 1_000_000
}

#[cfg_attr(flux, flux::sig(fn(scaled_amount: i128) -> Option<i128[scaled_amount * 1_000_000]>[
    scaled_amount > 0 && scaled_amount <= i128::MAX / 1_000_000
]))]
#[cfg_attr(inventory_verus, verus_verify)]
fn scaled_product(scaled_amount: i128) -> Option<i128> {
    if !rate_product_fits(scaled_amount) {
        return None;
    }
    scaled_amount.checked_mul(1_000_000)
}

#[cfg_attr(flux, flux::sig(fn(numerator: i128, denominator: i128) -> Option<i128[numerator / denominator]>[
    denominator > 0 && numerator % denominator == 0
]))]
#[cfg_attr(inventory_verus, verus_verify)]
fn exact_quotient(numerator: i128, denominator: i128) -> Option<i128> {
    if denominator <= 0 {
        return None;
    }
    let Some(remainder) = numerator.checked_rem(denominator) else {
        return None;
    };
    if remainder != 0 {
        return None;
    }
    numerator.checked_div(denominator)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    scaled_amount: i128,
    scaled_usage: i128,
) -> Option<i128[scaled_amount * 1_000_000 / scaled_usage]>[
    scaled_amount > 0 && scaled_usage > 0
        && scaled_amount <= i128::MAX / 1_000_000
        && scaled_usage <= scaled_amount * 1_000_000
        && (scaled_amount * 1_000_000) % scaled_usage == 0
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() ==> result.unwrap() * scaled_usage == scaled_amount * 1000000,
    result.is_some() ==> result.unwrap() > 0,
))]
pub(crate) fn usage_rate_usd_micros(scaled_amount: i128, scaled_usage: i128) -> Option<i128> {
    if scaled_usage <= 0 {
        return None;
    }
    let Some(numerator) = scaled_product(scaled_amount) else {
        return None;
    };
    if scaled_usage > numerator {
        return None;
    }
    let Some(rate) = exact_quotient(numerator, scaled_usage) else {
        return None;
    };
    if rate <= 0 {
        return None;
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(scaled_usage > 0);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            numerator as int,
            scaled_usage as int,
        );
        assert(numerator % scaled_usage == 0);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
            numerator as int,
            scaled_usage as int,
            rate as int,
            (numerator % scaled_usage) as int,
        );
        assert(numerator as int == rate as int * scaled_usage as int) by (nonlinear_arith)
            requires
                numerator == scaled_usage * rate + numerator % scaled_usage,
                numerator % scaled_usage == 0;
    }
    Some(rate)
}

#[cfg_attr(flux, flux::sig(fn(check: u8, kind: u8) -> bool[(check == 1 && kind == 1) || (check == 2 && kind == 2)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == ((check == 1 && kind == 1) || (check == 2 && kind == 2)),
))]
pub(crate) fn kind_eligible(check: u8, kind: u8) -> bool {
    (check == 1 && kind == 1) || (check == 2 && kind == 2)
}

#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> bool[delta > 0 && delta >= threshold]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (delta > 0 && delta >= threshold),
))]
pub(crate) fn threshold_eligible(delta: i128, threshold: i128) -> bool {
    delta > 0 && delta >= threshold
}
