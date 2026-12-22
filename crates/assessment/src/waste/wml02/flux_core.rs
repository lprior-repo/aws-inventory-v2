#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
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

#[cfg(inventory_verus)]
verus! {
#[derive(Clone, Copy)]
pub(crate) struct EligibilityInput {
    pub(crate) check_kind: u8,
    pub(crate) identity_retention_valid: bool,
    pub(crate) spend: i128,
    pub(crate) usage_binding_is_zero: bool,
    pub(crate) lookback_hours: i128,
    pub(crate) threshold: i128,
}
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

#[cfg_attr(flux, flux::sig(fn(scaled_amount: i128) -> Option<i128[scaled_amount * 1_000_000]>[
    scaled_amount > 0 && scaled_amount <= i128::MAX / 1_000_000
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() ==> result.unwrap() == scaled_amount * 1_000_000,
))]
fn scaled_product(scaled_amount: i128) -> Option<i128> {
    if scaled_amount <= 0 || scaled_amount > i128::MAX / 1_000_000 {
        return None;
    }
    scaled_amount.checked_mul(1_000_000)
}

#[cfg_attr(flux, flux::sig(fn(
    numerator: i128{numerator >= 0},
    divisor: i128{divisor > 0},
) -> bool[numerator % divisor == 0]))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    numerator >= 0,
    divisor > 0,
    ensures result == (numerator % divisor == 0),
))]
fn exact_division(numerator: i128, divisor: i128) -> bool {
    numerator % divisor == 0
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    scaled_amount: i128,
    scaled_usage: i128,
) -> Option<i128[scaled_amount * 1_000_000 / scaled_usage]>[
    scaled_amount > 0 && scaled_usage > 0
        && scaled_amount <= i128::MAX / 1_000_000
        && scaled_usage <= scaled_amount * 1_000_000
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
    let numerator = scaled_product(scaled_amount)?;
    if scaled_usage > numerator {
        return None;
    }
    let rate = numerator.checked_div(scaled_usage)?;
    #[cfg(inventory_verus)]
    proof! {
        assert(scaled_amount > 0);
        assert(scaled_amount <= i128::MAX / 1_000_000);
        assert(numerator == scaled_amount * 1_000_000);
    }
    if rate <= 0 || !exact_division(numerator, scaled_usage) {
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
        assert(numerator as int % scaled_usage as int == 0);
        assert(rate as int == numerator as int / scaled_usage as int);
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
