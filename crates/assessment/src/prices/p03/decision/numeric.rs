#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn weighted_amount_fits(rate: i128, quantity: i128) -> bool {
        let rw = rate as int / 10000000000;
        let rf = rate as int % 10000000000;
        let qw = quantity as int / 10000000000;
        let qf = quantity as int % 10000000000;
        let whole = rw * quantity as int;
        let fraction = rf * qw;
        let tail = rf * qf;
        let partial = whole + fraction;
        rate >= 0 && quantity >= 0
            && 0 <= whole <= i128::MAX as int
            && 0 <= fraction <= i128::MAX as int
            && 0 <= tail <= i128::MAX as int
            && 0 <= partial <= i128::MAX as int
            && partial + tail / 10000000000 <= i128::MAX as int
    }

    proof fn split_scaled_relation(value: i128, whole: i128, fraction: i128)
        requires value >= 0,
            whole as int == value as int / 10000000000,
            fraction as int == value as int % 10000000000,
        ensures value as int == whole as int * 10000000000 + fraction as int,
    {
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(value as int, 10000000000);
        assert(value as int == (value as int / 10000000000) * 10000000000
            + value as int % 10000000000);
        assert(value as int == whole as int * 10000000000 + fraction as int);
    }

    proof fn weighted_product_decomposition(
        rate: i128,
        quantity: i128,
        rate_whole: i128,
        rate_fraction: i128,
        quantity_whole: i128,
        quantity_fraction: i128,
    )
        requires rate >= 0,
            quantity >= 0,
            rate as int == rate_whole as int * 10000000000 + rate_fraction as int,
            quantity as int == quantity_whole as int * 10000000000 + quantity_fraction as int,
        ensures rate as int * quantity as int
            == (rate_whole as int * quantity as int + rate_fraction as int * quantity_whole as int)
                * 10000000000 + rate_fraction as int * quantity_fraction as int,
    {
        let scale: int = 10000000000;
        let rw = rate_whole as int;
        let rf = rate_fraction as int;
        let qw = quantity_whole as int;
        let qf = quantity_fraction as int;
        assert(rate as int * quantity as int
            == (rw * scale + rf) * quantity as int) by (nonlinear_arith)
            requires rate as int == rw * scale + rf;
        assert((rw * scale + rf) * quantity as int
            == (rw * scale + rf) * (qw * scale + qf)) by (nonlinear_arith)
            requires quantity as int == qw * scale + qf;
        assert((rw * scale + rf) * (qw * scale + qf)
            == (rw * quantity as int + rf * qw) * scale + rf * qf) by (nonlinear_arith)
            requires quantity as int == qw * scale + qf;
        assert(rate as int * quantity as int
            == (rw * quantity as int + rf * qw) * scale + rf * qf) by (nonlinear_arith)
            requires rate as int == rw * scale + rf,
                quantity as int == qw * scale + qf;
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(begin: i128, finite_end: bool, end: i128) -> bool[begin >= 0 && (!finite_end || (end >= 0 && end > begin))]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (begin >= 0 && (!finite_end || (end >= 0 && end > begin))),
))]
pub fn tier_bounds_valid(begin: i128, finite_end: bool, end: i128) -> bool {
    begin >= 0 && (!finite_end || (end >= 0 && end > begin))
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(remaining: i128, begin: i128, finite_end: bool, end: i128)
    -> Option<i128>[remaining >= 0 && begin >= 0 && (!finite_end || end > begin)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (remaining >= 0
        && begin >= 0
        && (!finite_end || end > begin)),
    result is Some ==> result->Some_0 as int == if begin > remaining {
        0
    } else {
        if finite_end {
            let available = remaining as int - begin as int;
            let bounded = if end as int - begin as int <= available {
                end as int - begin as int
            } else {
                available
            };
            bounded
        } else {
            remaining as int - begin as int
        }
    },
    result is Some ==> 0 <= result->Some_0 <= remaining,
))]
pub fn tier_quantity(remaining: i128, begin: i128, finite_end: bool, end: i128) -> Option<i128> {
    if remaining < 0 || !tier_bounds_valid(begin, finite_end, end) {
        return None;
    }
    if begin > remaining {
        return Some(0);
    }
    let available = remaining.checked_sub(begin)?;
    if finite_end {
        Some(available.min(end.checked_sub(begin)?))
    } else {
        Some(available)
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (i128::MIN as int <= left as int * right as int <= i128::MAX as int),
    result is Some ==> result->Some_0 as int == left as int * right as int,
))]
fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(flux, flux::sig(fn(accumulated: i128, next: i128) -> Option<i128>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (i128::MIN as int <= accumulated as int + next as int <= i128::MAX as int),
    result is Some ==> result->Some_0 as int == accumulated as int + next as int,
))]
pub fn checked_total(accumulated: i128, next: i128) -> Option<i128> {
    accumulated.checked_add(next)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(value: i128) -> (i128, i128)))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    value >= 0,
    ensures
        result.0 as int == value as int / 10000000000,
        result.1 as int == value as int % 10000000000,
))]
fn split_scaled(value: i128) -> (i128, i128) {
    (value / 10_000_000_000, value % 10_000_000_000)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(rate_units: i128, quantity_units: i128) -> Option<(i128, i128)>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == weighted_amount_fits(rate_units, quantity_units),
    result is Some ==> result->Some_0.0 as int
        == (rate_units as int * quantity_units as int) / 10000000000,
    result is Some ==> result->Some_0.1 as int
        == (rate_units as int * quantity_units as int) % 10000000000,
    result is Some ==> result->Some_0.0 as int * 10000000000
        + result->Some_0.1 as int == rate_units as int * quantity_units as int,
    result is Some ==> 0 <= result->Some_0.1 < 10000000000,
))]
pub fn weighted_amount(rate_units: i128, quantity_units: i128) -> Option<(i128, i128)> {
    if rate_units < 0 || quantity_units < 0 {
        return None;
    }
    let (rate_whole, rate_fraction) = split_scaled(rate_units);
    let (quantity_whole, quantity_fraction) = split_scaled(quantity_units);
    let whole_rate_product = checked_product(rate_whole, quantity_units)?;
    let fractional_rate_product = checked_product(rate_fraction, quantity_whole)?;
    let fractional_tail = checked_product(rate_fraction, quantity_fraction)?;
    let partial_amount = checked_total(whole_rate_product, fractional_rate_product)?;
    let amount_units = checked_total(partial_amount, fractional_tail / 10_000_000_000)?;
    let amount_remainder = fractional_tail % 10_000_000_000;
    #[cfg(inventory_verus)]
    proof! {
        let scale: int = 10000000000;
        let rate_product = rate_units as int * quantity_units as int;
        weighted_product_decomposition(
            rate_units, quantity_units, rate_whole, rate_fraction,
            quantity_whole, quantity_fraction,
        );
        assert(whole_rate_product as int == rate_whole as int * quantity_units as int)
            by (nonlinear_arith)
            requires rate_whole.checked_mul(quantity_units) == Some(whole_rate_product),
                0 <= rate_whole as int, 0 <= quantity_units as int;
        assert(fractional_rate_product as int == rate_fraction as int * quantity_whole as int)
            by (nonlinear_arith)
            requires rate_fraction.checked_mul(quantity_whole) == Some(fractional_rate_product),
                0 <= rate_fraction as int, 0 <= quantity_whole as int;
        assert(fractional_tail as int == rate_fraction as int * quantity_fraction as int)
            by (nonlinear_arith)
            requires rate_fraction.checked_mul(quantity_fraction) == Some(fractional_tail),
                0 <= rate_fraction as int, 0 <= quantity_fraction as int;
        assert(rate_product == whole_rate_product as int * scale
            + fractional_rate_product as int * scale + fractional_tail as int)
            by (nonlinear_arith)
            requires rate_product == (rate_whole as int * quantity_units as int
                    + rate_fraction as int * quantity_whole as int) * scale
                    + rate_fraction as int * quantity_fraction as int,
                whole_rate_product as int == rate_whole as int * quantity_units as int,
                fractional_rate_product as int == rate_fraction as int * quantity_whole as int,
                fractional_tail as int == rate_fraction as int * quantity_fraction as int;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(fractional_tail as int, scale);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
            fractional_tail as int, scale,
            (fractional_tail / 10000000000) as int,
            (fractional_tail % 10000000000) as int);
        vstd::arithmetic::div_mod::lemma_mod_bound(fractional_tail as int, scale);
        assert(amount_units as int == whole_rate_product as int + fractional_rate_product as int
            + fractional_tail as int / scale) by (nonlinear_arith)
            requires amount_units as int == partial_amount as int + fractional_tail as int / scale,
                partial_amount as int == whole_rate_product as int + fractional_rate_product as int;
        assert(amount_remainder as int == fractional_tail as int % scale);
        assert(rate_product == amount_units as int * scale + amount_remainder as int) by (nonlinear_arith)
            requires rate_product == whole_rate_product as int * scale
                    + fractional_rate_product as int * scale + fractional_tail as int,
                amount_units as int == whole_rate_product as int + fractional_rate_product as int
                    + fractional_tail as int / scale,
                amount_remainder as int == fractional_tail as int % scale,
                fractional_tail as int == (fractional_tail as int / scale) * scale
                    + fractional_tail as int % scale;
    }
    Some((amount_units, amount_remainder))
}
