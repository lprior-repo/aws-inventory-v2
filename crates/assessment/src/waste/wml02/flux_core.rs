#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(
    check: u8,
    kind: u8,
    identity_present: bool,
    retention_guard: bool,
    spend_known: bool,
    spend: i128,
    usage_known: bool,
    usage: i128,
    usage_binding_matches: bool,
    hours_known: bool,
    hours: i128,
    threshold: i128,
) -> bool[
    ((check == 1 && kind == 1) || (check == 2 && kind == 2))
        && identity_present && !retention_guard && spend_known && spend > 0
        && usage_known && usage == 0 && usage_binding_matches
        && hours_known && hours > 0 && spend >= threshold
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (((check == 1 && kind == 1) || (check == 2 && kind == 2))
        && identity_present && !retention_guard && spend_known && spend > 0
        && usage_known && usage == 0 && usage_binding_matches
        && hours_known && hours > 0 && spend >= threshold),
))]
pub(crate) fn eligible_for_savings(
    check: u8,
    kind: u8,
    identity_present: bool,
    retention_guard: bool,
    spend_known: bool,
    spend: i128,
    usage_known: bool,
    usage: i128,
    usage_binding_matches: bool,
    hours_known: bool,
    hours: i128,
    threshold: i128,
) -> bool {
    (check == 1 && kind == 1 || check == 2 && kind == 2)
        && identity_present
        && !retention_guard
        && spend_known
        && spend > 0
        && usage_known
        && usage == 0
        && usage_binding_matches
        && hours_known
        && hours > 0
        && spend >= threshold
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

#[cfg_attr(flux, flux::sig(fn(scaled_amount: i128) -> bool[scaled_amount > 0 && scaled_amount <= i128::MAX / 1_000_000]))]
pub(crate) fn rate_product_fits(scaled_amount: i128) -> bool {
    scaled_amount > 0 && scaled_amount <= i128::MAX / 1_000_000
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
    if scaled_amount <= 0
        || scaled_usage <= 0
        || scaled_amount > i128::MAX / 1_000_000
        || scaled_usage > scaled_amount * 1_000_000
    {
        return None;
    }
    let numerator = scaled_amount * 1_000_000;
    if numerator % scaled_usage != 0 {
        return None;
    }
    let rate = numerator / scaled_usage;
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
