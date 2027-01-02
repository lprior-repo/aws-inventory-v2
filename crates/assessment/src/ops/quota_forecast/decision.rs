#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

pub(super) type Decimal = (u128, u8);
pub(super) type Sample = (i128, Decimal);

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct Bounds {
    pub(super) first: Sample,
    pub(super) last: Sample,
    pub(super) first_conflict: bool,
    pub(super) last_conflict: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    left.1 <= 6, right.1 <= 6,
    ensures result == same_amount(*left, *right),
))]
fn equal_amount(left: &Decimal, right: &Decimal) -> bool {
    #[cfg(inventory_verus)]
    proof! {
        assert(pow10(0) == 1);
        assert(aligned(*left, left.1) == left.0);
        assert(aligned(*right, right.1) == right.0);
    }
    if left.1 == right.1 {
        return left.0 == right.0;
    }
    let (low, high) = if left.1 < right.1 {
        (*left, *right)
    } else {
        (*right, *left)
    };
    match scale_quantity(low.0, low.1, high.1) {
        Some(value) => value == high.0,
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    bounds.first.0 <= bounds.last.0,
    bounds.first.1.1 <= 6, bounds.last.1.1 <= 6, sample.1.1 <= 6,
    ensures
        result.first == (if sample.0 < bounds.first.0 { sample } else { bounds.first }),
        result.last == (if sample.0 > bounds.last.0 { sample } else { bounds.last }),
        result.first.0 <= result.last.0,
        result.first_conflict == (sample.0 >= bounds.first.0 && (bounds.first_conflict
            || (sample.0 == bounds.first.0 && !same_amount(sample.1, bounds.first.1)))),
        result.last_conflict == (sample.0 <= bounds.last.0 && (bounds.last_conflict
            || (sample.0 == bounds.last.0 && !same_amount(sample.1, bounds.last.1)))),
))]
pub(super) fn include_sample(mut bounds: Bounds, sample: Sample) -> Bounds {
    if sample.0 < bounds.first.0 {
        bounds.first = sample;
        bounds.first_conflict = false;
    } else if sample.0 == bounds.first.0 && !equal_amount(&sample.1, &bounds.first.1) {
        bounds.first_conflict = true;
    }
    if sample.0 > bounds.last.0 {
        bounds.last = sample;
        bounds.last_conflict = false;
    } else if sample.0 == bounds.last.0 && !equal_amount(&sample.1, &bounds.last.1) {
        bounds.last_conflict = true;
    }
    bounds
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(scale => ensures
    scale >= first.1 && scale >= last.1 && scale >= limit.1,
    scale == first.1 || scale == last.1 || scale == limit.1,
))]
pub(super) fn common_scale(first: Decimal, last: Decimal, limit: Decimal) -> u8 {
    first.1.max(last.1).max(limit.1)
}

#[cfg(inventory_verus)]
verus! {
    pub(super) open spec fn aligned(value: Decimal, scale: u8) -> int {
        value.0 as int * pow10(scale as int - value.1 as int)
    }

    pub(super) open spec fn same_amount(left: Decimal, right: Decimal) -> bool {
        let scale = if left.1 > right.1 { left.1 } else { right.1 };
        aligned(left, scale) == aligned(right, scale)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    first.0 <= last.0,
    last.0 as int - first.0 as int <= i128::MAX,
    first.1.1 <= 6, last.1.1 <= 6, limit.1 <= 6,
    ensures
        forall|scale: u8| scale >= first.1.1 && scale >= last.1.1 && scale >= limit.1
            && (scale == first.1.1 || scale == last.1.1 || scale == limit.1) ==> {
            let a = #[trigger] aligned(first.1, scale);
            let b = aligned(last.1, scale);
            let c = aligned(limit, scale);
            let elapsed = last.0 as int - first.0 as int;
            match result {
                Err(_) => a > u128::MAX || b > u128::MAX || c > u128::MAX,
                Ok(Some(at)) => elapsed > 0 && a < b < c && at > last.0
                    && at as int == last.0 as int + forecast_duration(c - b, elapsed, b - a),
                Ok(None) => elapsed == 0 || a >= b || b >= c
                    || last.0 as int + forecast_duration(c - b, elapsed, b - a) > i128::MAX,
            }
        },
))]
pub(super) fn forecast_samples(
    first: Sample,
    last: Sample,
    limit: Decimal,
) -> Result<Option<i128>, ()> {
    let scale = common_scale(first.1, last.1, limit);
    let start = scale_quantity(first.1.0, first.1.1, scale).ok_or(())?;
    let end = scale_quantity(last.1.0, last.1.1, scale).ok_or(())?;
    let capacity = scale_quantity(limit.0, limit.1, scale).ok_or(())?;
    let Some(delta) = last.0.checked_sub(first.0) else {
        return Ok(None);
    };
    let Ok(elapsed) = u128::try_from(delta) else {
        return Ok(None);
    };
    let amounts = ForecastAmounts {
        first_usage: start,
        last_usage: end,
        limit: capacity,
    };
    Ok(forecast_from_usage(
        &amounts,
        last.0,
        elapsed,
        first.0 < last.0,
    ))
}

#[cfg_attr(flux, flux::sig(fn(coefficient: u128, from_scale: u8, to_scale: u8) ->
    Option<u128{v: from_scale <= to_scale && to_scale - from_scale <= 6 && v >= coefficient}>
))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Some(value) => to_scale >= from_scale && value as int == coefficient as int * pow10(to_scale - from_scale),
        None => to_scale < from_scale || to_scale as int - from_scale as int > 6
            || coefficient as int * pow10(to_scale - from_scale) > u128::MAX,
    },
))]
pub(crate) fn scale_quantity(coefficient: u128, from_scale: u8, to_scale: u8) -> Option<u128> {
    let difference = to_scale.checked_sub(from_scale)?;
    let factor = match difference {
        0 => 1_u128,
        1 => 10,
        2 => 100,
        3 => 1_000,
        4 => 10_000,
        5 => 100_000,
        6 => 1_000_000,
        _ => return None,
    };
    coefficient.checked_mul(factor)
}

#[cfg(inventory_verus)]
verus! {
    closed spec fn ceil_ratio(numerator: int, denominator: int) -> int
        recommends numerator >= 0 && denominator > 0,
    {
        numerator / denominator + if numerator % denominator == 0 { 0int } else { 1int }
    }

    spec fn numerator(parts: (u128, u128), d: u128) -> int {
        parts.0 as int * d as int + parts.1 as int
    }

    proof fn rounded(n: int, d: int, q: int, r: int)
        requires n > 0, d > 0, 0 <= r < d, n == q * d + r, q >= 0,
        ensures ceil_ratio(n, d) == q + if r == 0 { 0int } else { 1int },
            ceil_ratio(n, d) > 0,
    {
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(n, d, q, r);
        if q == 0 {
            assert(r > 0);
        }
    }

    pub(crate) closed spec fn forecast_duration(remaining: int, elapsed: int, increase: int) -> int
        recommends remaining > 0 && elapsed > 0 && increase > 0,
    {
        ceil_ratio(remaining * elapsed, increase)
    }

    pub(crate) closed spec fn pow10(exponent: int) -> int {
        if exponent == 0 { 1 }
        else if exponent == 1 { 10 }
        else if exponent == 2 { 100 }
        else if exponent == 3 { 1_000 }
        else if exponent == 4 { 10_000 }
        else if exponent == 5 { 100_000 }
        else if exponent == 6 { 1_000_000 }
        else { 0 }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    remaining > 0,
    elapsed > 0,
    divisor > 0,
    ensures result == if forecast_duration(remaining as int, elapsed as int, divisor as int)
        <= u128::MAX as int
    {
        Some(forecast_duration(remaining as int, elapsed as int, divisor as int) as u128)
    } else {
        None
    },
))]
#[cfg_attr(flux, flux::sig(fn(remaining: u128, elapsed: u128, divisor: u128) ->
    Option<u128{v: v > 0}> requires remaining > 0 && elapsed > 0 && divisor > 0
))]
fn ceil_mul_div(remaining: u128, elapsed: u128, divisor: u128) -> Option<u128> {
    let (whole, residue) = if let Some(product) = remaining.checked_mul(elapsed) {
        (product.checked_div(divisor)?, product.checked_rem(divisor)?)
    } else {
        wide_parts(remaining, elapsed, divisor)?
    };
    #[cfg(inventory_verus)]
    proof! {
        let n = remaining as int * elapsed as int;
        let d = divisor as int;
        assert(n > 0) by (nonlinear_arith)
            requires n == remaining as int * elapsed as int, remaining > 0, elapsed > 0;
        if n <= u128::MAX as int {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(n, d);
            vstd::arithmetic::div_mod::lemma_mod_bound(n, d);
            assert(n == whole as int * d + residue as int) by (nonlinear_arith)
                requires n == d * whole as int + residue as int;
        }
        rounded(n, d, whole as int, residue as int);
    }
    if whole == 0 {
        Some(1)
    } else if residue == 0 {
        Some(whole)
    } else {
        whole.checked_add(1)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    divisor > 0, left.1 < divisor, right.1 < divisor,
    ensures match result {
        Some(parts) => parts.1 < divisor && numerator(parts, divisor)
            == numerator(*left, divisor) + numerator(*right, divisor),
        None => numerator(*left, divisor) + numerator(*right, divisor)
            >= (u128::MAX as int + 1) * divisor as int,
    },
))]
fn add_parts(left: &(u128, u128), right: &(u128, u128), divisor: u128) -> Option<(u128, u128)> {
    let (residue, carry) = add_reduced_terms(left.1, right.1, divisor)?;
    #[cfg(inventory_verus)]
    proof! {
        let q = left.0 as int + right.0 as int + carry as int;
        let d = divisor as int;
        assert(numerator(*left, divisor) + numerator(*right, divisor) == q * d + residue as int)
            by (nonlinear_arith)
            requires numerator(*left, divisor) == left.0 as int * d + left.1 as int,
                numerator(*right, divisor) == right.0 as int * d + right.1 as int,
                q == left.0 as int + right.0 as int + carry as int,
                residue as int + carry as int * d == left.1 as int + right.1 as int;
        if q > u128::MAX as int {
            assert(q * d >= (u128::MAX as int + 1) * d) by (nonlinear_arith)
                requires q > u128::MAX as int, d > 0;
        }
    }
    Some((left.0.checked_add(right.0)?.checked_add(carry)?, residue))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    divisor > 0, multiplier > 0, value > 0,
    ensures match result {
        Some(parts) => parts.1 < divisor && numerator(parts, divisor)
            == value as int * multiplier as int,
        None => ceil_ratio(value as int * multiplier as int, divisor as int) > u128::MAX as int,
    },
))]
fn wide_parts(value: u128, multiplier: u128, divisor: u128) -> Option<(u128, u128)> {
    let mut bits = multiplier;
    let mut total = (0_u128, 0_u128);
    let mut term = (value.checked_div(divisor)?, value.checked_rem(divisor)?);
    #[cfg(inventory_verus)]
    proof! {
        let n = value as int * multiplier as int;
        let d = divisor as int;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(value as int, d);
        vstd::arithmetic::div_mod::lemma_mod_bound(value as int, d);
        assert(value as int == numerator(term, divisor)) by (nonlinear_arith)
            requires value as int == d * term.0 as int + term.1 as int,
                numerator(term, divisor) == term.0 as int * d + term.1 as int;
        assert(n == bits as int * numerator(term, divisor)) by (nonlinear_arith)
            requires n == value as int * bits as int, numerator(term, divisor) == value as int;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(n, d);
        vstd::arithmetic::div_mod::lemma_mod_bound(n, d);
        if n >= (u128::MAX as int + 1) * d {
            assert(n / d > u128::MAX as int) by (nonlinear_arith)
                requires d > 0, n == d * (n / d) + n % d, n % d < d,
                    n >= (u128::MAX as int + 1) * d;
        }
    }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            divisor > 0,
            total.1 < divisor, term.1 < divisor,
            numerator(total, divisor) >= 0, numerator(term, divisor) >= 0,
            value as int * multiplier as int ==
                numerator(total, divisor) + bits as int * numerator(term, divisor),
            value as int * multiplier as int >= (u128::MAX as int + 1) * divisor as int
                ==> ceil_ratio(value as int * multiplier as int, divisor as int) > u128::MAX as int,
        decreases bits,
    ))]
    while bits > 0 {
        let half = bits / 2;
        #[cfg(inventory_verus)]
        proof! {
            let t = numerator(total, divisor);
            let w = numerator(term, divisor);
            let n = value as int * multiplier as int;
            assert(t + w <= n && (half > 0 ==> w + w <= n)) by (nonlinear_arith)
                requires t >= 0, w >= 0, bits > 0, n == t + bits as int * w,
                    half > 0 ==> bits >= 2;
            if bits % 2 == 1 {
                assert(n == (t + w) + half as int * (w + w)) by (nonlinear_arith)
                    requires n == t + bits as int * w, bits as int == 2 * half as int + 1;
            } else {
                assert(n == t + half as int * (w + w)) by (nonlinear_arith)
                    requires n == t + bits as int * w, bits as int == 2 * half as int;
            }
        }
        if bits % 2 == 1 {
            total = add_parts(&total, &term, divisor)?;
        }
        #[cfg(inventory_verus)]
        proof! {
            let w = numerator(term, divisor);
            assert(value as int * multiplier as int
                == numerator(total, divisor) + half as int * (w + w));
        }
        if half == 0 {
            return Some(total);
        }
        term = add_parts(&term, &term, divisor)?;
        bits = half;
    }
    Some(total)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    divisor > 0,
    left < divisor,
    right < divisor,
    ensures match result {
        Some((remainder, quotient)) => remainder as int
            + quotient as int * divisor as int == left as int + right as int
            && remainder < divisor && quotient <= 1,
        None => false,
    },
))]
fn add_reduced_terms(left: u128, right: u128, divisor: u128) -> Option<(u128, u128)> {
    let threshold = divisor.checked_sub(right)?;
    if left >= threshold {
        Some((left.checked_sub(threshold)?, 1))
    } else {
        Some((left.checked_add(right)?, 0))
    }
}

#[cfg_attr(flux, flux::sig(fn(higher: u128, lower: u128) -> Option<u128{v: v > 0 && higher > lower && v == higher - lower}>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if higher > lower { Some((higher - lower) as u128) } else { None },
))]
pub(crate) fn positive_difference(higher: u128, lower: u128) -> Option<u128> {
    if higher > lower {
        higher.checked_sub(lower)
    } else {
        None
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(last_ns: i128, elapsed_ns: u128, remaining: u128, increase: u128, permitted: bool) -> Option<i128{v: last_ns < v}>)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Some(timestamp) => permitted && elapsed_ns > 0 && remaining > 0 && increase > 0
            && timestamp > last_ns
            && timestamp as int == last_ns as int
                + forecast_duration(remaining as int, elapsed_ns as int, increase as int),
        None => !permitted || elapsed_ns == 0 || remaining == 0 || increase == 0
            || last_ns as int
                + forecast_duration(remaining as int, elapsed_ns as int, increase as int)
                > i128::MAX as int,
    },
    (!permitted || elapsed_ns == 0 || remaining == 0 || increase == 0)
        ==> result.is_none(),
))]
pub(crate) fn forecast_timestamp(
    last_ns: i128,
    elapsed_ns: u128,
    remaining: u128,
    increase: u128,
    permitted: bool,
) -> Option<i128> {
    if !permitted || elapsed_ns == 0 || remaining == 0 || increase == 0 {
        return None;
    }
    let duration = ceil_mul_div(remaining, elapsed_ns, increase)?;
    #[cfg(inventory_verus)]
    proof! {
        let n = remaining as int * elapsed_ns as int;
        let d = increase as int;
        assert(n > 0) by (nonlinear_arith)
            requires remaining > 0, elapsed_ns > 0, n == remaining as int * elapsed_ns as int;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(n, d);
        vstd::arithmetic::div_mod::lemma_mod_bound(n, d);
        assert(n == (n / d) * d + n % d) by (nonlinear_arith)
            requires n == d * (n / d) + n % d;
        rounded(n, d, n / d, n % d);
    }
    add_positive_duration(last_ns, duration)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    duration > 0,
    ensures match result {
        Some(timestamp) => timestamp as int == last_ns as int + duration as int
            && timestamp > last_ns,
        None => last_ns as int + duration as int > i128::MAX as int,
    },
))]
#[cfg_attr(flux, flux::sig(fn(last_ns: i128, duration: u128) ->
    Option<i128{v: v == last_ns + duration && v > last_ns}> requires duration > 0
))]
fn add_positive_duration(last_ns: i128, duration: u128) -> Option<i128> {
    let signed_max = u128::try_from(i128::MAX).ok()?;
    if duration <= signed_max {
        return last_ns.checked_add(i128::try_from(duration).ok()?);
    }
    let excess = duration.checked_sub(signed_max)?.checked_sub(1)?;
    last_ns
        .checked_sub(i128::MIN)?
        .checked_add(i128::try_from(excess).ok()?)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(first_usage: int, last_usage: int, limit: int))]
struct ForecastAmounts {
    #[cfg_attr(flux, flux::field(u128[first_usage]))]
    first_usage: u128,
    #[cfg_attr(flux, flux::field(u128[last_usage]))]
    last_usage: u128,
    #[cfg_attr(flux, flux::field(u128[limit]))]
    limit: u128,
}

#[cfg_attr(
    flux,
    flux::sig(fn(
        amounts: &ForecastAmounts[@first_usage, @last_usage, @limit],
        last_ns: i128,
        elapsed_ns: u128,
        permitted: bool,
    ) -> Option<i128{v: last_ns < v}>)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Some(timestamp) => permitted && elapsed_ns > 0 && amounts.first_usage < amounts.last_usage
            && amounts.last_usage < amounts.limit && timestamp > last_ns
            && timestamp as int == last_ns as int
                + forecast_duration(
                    amounts.limit as int - amounts.last_usage as int,
                    elapsed_ns as int,
                    amounts.last_usage as int - amounts.first_usage as int,
                ),
        None => !permitted || elapsed_ns == 0 || amounts.first_usage >= amounts.last_usage
            || amounts.last_usage >= amounts.limit
            || last_ns as int
                + forecast_duration(
                    amounts.limit as int - amounts.last_usage as int,
                    elapsed_ns as int,
                    amounts.last_usage as int - amounts.first_usage as int,
                ) > i128::MAX as int,
    },
    (!permitted || elapsed_ns == 0 || amounts.first_usage >= amounts.last_usage
        || amounts.last_usage >= amounts.limit) ==> result.is_none(),
    (permitted && elapsed_ns > 0 && amounts.first_usage < amounts.last_usage
        && amounts.last_usage < amounts.limit
        && last_ns as int
            + forecast_duration(
                amounts.limit as int - amounts.last_usage as int,
                elapsed_ns as int,
                amounts.last_usage as int - amounts.first_usage as int,
            ) <= i128::MAX as int)
        ==> result.is_some(),
))]
fn forecast_from_usage(
    amounts: &ForecastAmounts,
    last_ns: i128,
    elapsed_ns: u128,
    permitted: bool,
) -> Option<i128> {
    let increase = positive_difference(amounts.last_usage, amounts.first_usage)?;
    let remaining = positive_difference(amounts.limit, amounts.last_usage)?;
    forecast_timestamp(last_ns, elapsed_ns, remaining, increase, permitted)
}
