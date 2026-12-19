#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;

#[path = "decimal.rs"]
pub(crate) mod decimal;
#[path = "hourly.rs"]
pub(crate) mod hourly;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool[byte >= 48 && byte <= 57]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (byte >= 48 && byte <= 57),
))]
pub(crate) fn is_ascii_digit(byte: u8) -> bool {
    if byte < b'0' {
        return false;
    }
    byte <= b'9'
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == (i128::MIN as int <= left as int + right as int <= i128::MAX as int),
    result.is_ok() ==> result->Ok_0 as int == left as int + right as int,
    result.is_err() ==> result == Err(overflow),
))]
pub(crate) fn checked_sum<E>(left: i128, right: i128, overflow: E) -> Result<i128, E> {
    left.checked_add(right).ok_or(overflow)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CalculationError {
    UnitMismatch,
    Overflow,
    Inexact,
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    !same_unit ==> result == Err(CalculationError::UnitMismatch),
    same_unit && (rate as int * quantity as int) % 10000000000 == 0 &&
        !(i128::MIN as int <= (rate as int * quantity as int) / 10000000000 <= i128::MAX as int)
        ==> result == Err(CalculationError::Overflow),
    (result is Ok) == (same_unit &&
        (rate as int * quantity as int) % 10000000000 == 0 &&
        i128::MIN as int <= (rate as int * quantity as int) / 10000000000 <= i128::MAX as int
    ),
    (result is Ok) ==> (
        result->Ok_0.0 as int == (rate as int * quantity as int) / 10000000000
        && result->Ok_0.1 == currency && result->Ok_0.2 == date
    ),
    (result == Err(CalculationError::Overflow)) == (same_unit &&
        (rate as int * quantity as int) % 10000000000 == 0 &&
        !(i128::MIN as int <= (rate as int * quantity as int) / 10000000000 <= i128::MAX as int)),
    (result == Err(CalculationError::Inexact)) == (same_unit &&
        (rate as int * quantity as int) % 10000000000 != 0),
))]
pub(crate) fn checked_price_amount<C, D>(
    rate: i128,
    quantity: i128,
    same_unit: bool,
    currency: C,
    date: D,
) -> Result<(i128, C, D), CalculationError> {
    if !same_unit {
        return Err(CalculationError::UnitMismatch);
    }
    if let Some(amount) = hourly::one_hour_amount(rate, quantity) {
        return Ok((amount, currency, date));
    }
    let left = magnitude_of(rate).ok_or(CalculationError::Overflow)?;
    let right = magnitude_of(quantity).ok_or(CalculationError::Overflow)?;
    let negative = (rate < 0) != (quantity < 0);
    #[cfg(inventory_verus)]
    proof! {
        let product = left as int * right as int;
        assert(rate as int * quantity as int == if negative { -product } else { product })
            by (nonlinear_arith)
            requires left == (if rate < 0 { -(rate as int) } else { rate as int }),
                right == (if quantity < 0 { -(quantity as int) } else { quantity as int }),
                negative == ((rate < 0) != (quantity < 0)), product == left as int * right as int;
        if negative {
            let q = product / 10000000000;
            let r = product % 10000000000;
            if r == 0 {
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(-product, 10000000000, -q, 0);
            } else {
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(-product, 10000000000, -q - 1, 10000000000 - r);
            }
        }
    }
    let magnitude = scaled_product(left, right)?;
    let amount = signed_decimal(magnitude, negative).ok_or(CalculationError::Overflow)?;
    Ok((amount, currency, date))
}

#[cfg_attr(inventory_verus, verus_verify)]
const MIN_MAGNITUDE: u128 = 170_141_183_460_469_231_731_687_303_715_884_105_728;

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result is Some,
    result->Some_0 as int == (if value < 0 { -(value as int) } else { value as int }),
))]
fn magnitude_of(value: i128) -> Option<u128> {
    if value == i128::MIN {
        return Some(MIN_MAGNITUDE);
    }
    let positive = if value < 0 {
        0_i128.checked_sub(value)?
    } else {
        value
    };
    u128::try_from(positive).ok()
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == Err(CalculationError::Inexact)) == ((left as int * right as int) % 10000000000 != 0),
    (result == Err(CalculationError::Overflow)) == ((left as int * right as int) % 10000000000 == 0
        && (left as int * right as int) / 10000000000 > u128::MAX),
    (result is Ok) == ((left as int * right as int) % 10000000000 == 0
        && (left as int * right as int) / 10000000000 <= u128::MAX),
    result is Ok ==> result->Ok_0 as int == (left as int * right as int) / 10000000000,
))]
fn scaled_product(left: u128, right: u128) -> Result<u128, CalculationError> {
    const SCALE: u128 = 10_000_000_000;
    if right > 0 && right < SCALE && SCALE.checked_rem(right) == Some(0) {
        let divisor = SCALE.checked_div(right).ok_or(CalculationError::Overflow)?;
        #[cfg(inventory_verus)]
        proof! {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(10000000000, right as int);
            assert(divisor * right == 10000000000) by (nonlinear_arith)
                requires right * divisor == 10000000000;
            assert(divisor > 0) by (nonlinear_arith)
                requires divisor * right == 10000000000, 0 < right;
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(left as int, divisor as int);
            vstd::arithmetic::div_mod::lemma_mod_bound(left as int, divisor as int);
            let q = left as int / divisor as int;
            let r = left as int % divisor as int;
            assert(left == q * divisor + r) by (nonlinear_arith)
                requires left == divisor * q + r;
            assert(left * right == q * 10000000000 + r * right && 0 <= r * right < 10000000000)
                by (nonlinear_arith)
                requires left == q * divisor + r, 0 <= r < divisor, 0 < right,
                    divisor * right == 10000000000;
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
                left as int * right as int, 10000000000, q, r * right);
            assert((r * right == 0) == (r == 0)) by (nonlinear_arith) requires 0 < right;
        }
        return if left.checked_rem(divisor) == Some(0) {
            left.checked_div(divisor).ok_or(CalculationError::Overflow)
        } else {
            Err(CalculationError::Inexact)
        };
    }
    if let Some(product) = left.checked_mul(right) {
        return if product % SCALE == 0 {
            Ok(product / SCALE)
        } else {
            Err(CalculationError::Inexact)
        };
    }
    let a = left % SCALE;
    let b = right % SCALE;
    let whole_left = left / SCALE;
    let whole_right = right / SCALE;
    #[cfg(inventory_verus)]
    proof! {
        assert(0 <= (a as int * b as int) < u128::MAX) by (nonlinear_arith)
            requires 0 <= a < 10000000000, 0 <= b < 10000000000;
    }
    let tail = a.checked_mul(b).ok_or(CalculationError::Overflow)?;
    #[cfg(inventory_verus)]
    proof! {
        let x = whole_left as int * right as int;
        let y = a as int * whole_right as int;
        assert(x >= 0 && y >= 0 && left as int * right as int == (x + y) * 10000000000 + tail)
            by (nonlinear_arith)
            requires left == whole_left * 10000000000 + a,
                right == whole_right * 10000000000 + b,
                x == whole_left as int * right as int, y == a as int * whole_right as int,
                tail == a as int * b as int, 0 <= whole_left, 0 <= whole_right, 0 <= a, 0 <= right;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
            left as int * right as int, 10000000000, x + y + tail / 10000000000, (tail as int) % 10000000000);
    }
    if tail % SCALE != 0 {
        return Err(CalculationError::Inexact);
    }
    let x = whole_left
        .checked_mul(right)
        .ok_or(CalculationError::Overflow)?;
    let y = a
        .checked_mul(whole_right)
        .ok_or(CalculationError::Overflow)?;
    let whole = x.checked_add(y).ok_or(CalculationError::Overflow)?;
    whole
        .checked_add(tail / SCALE)
        .ok_or(CalculationError::Overflow)
}

#[cfg_attr(flux, flux::sig(fn(value: u128, digits: usize) -> Option<u128{v:
    digits >= 1 && digits <= 10 && (digits != 10 || v == value)
}>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (
        digits >= 1 && digits <= 10 &&
        value as int * (if digits == 1 { 1000000000int } else if digits == 2 { 100000000 } else if digits == 3 { 10000000 } else if digits == 4 { 1000000 } else if digits == 5 { 100000 } else if digits == 6 { 10000 } else if digits == 7 { 1000 } else if digits == 8 { 100 } else if digits == 9 { 10 } else { 1 }) <= u128::MAX as int
    ),
    (result is Some) ==> result->Some_0 as int == value as int * (if digits == 1 { 1000000000int } else if digits == 2 { 100000000 } else if digits == 3 { 10000000 } else if digits == 4 { 1000000 } else if digits == 5 { 100000 } else if digits == 6 { 10000 } else if digits == 7 { 1000 } else if digits == 8 { 100 } else if digits == 9 { 10 } else { 1 }),
))]
pub(crate) fn pad_fraction(value: u128, digits: usize) -> Option<u128> {
    let factor = match digits {
        1 => 1_000_000_000,
        2 => 100_000_000,
        3 => 10_000_000,
        4 => 1_000_000,
        5 => 100_000,
        6 => 10_000,
        7 => 1_000,
        8 => 100,
        9 => 10,
        10 => return Some(value),
        _ => return None,
    };
    value.checked_mul(factor)
}

#[cfg_attr(flux, flux::sig(fn(integral: u128, fraction: u128) -> Option<u128{v:
    fraction < 10000000000 && (integral != 0 || v == fraction)
}>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (integral as int * 10000000000 + fraction as int <= u128::MAX as int &&
        fraction < 10000000000),
    (result is Some) ==> result->Some_0 as int == integral as int * 10000000000 + fraction as int,
))]
pub(crate) fn checked_decimal_magnitude(integral: u128, fraction: u128) -> Option<u128> {
    if fraction >= 10_000_000_000 {
        return None;
    }
    if integral == 0 {
        return Some(fraction);
    }
    let scaled = integral.checked_mul(10_000_000_000)?;
    scaled.checked_add(fraction)
}

#[cfg_attr(flux, flux::sig(fn(magnitude: u128, negative: bool) -> Option<i128{v:
    (negative && v == -magnitude) || (!negative && v == magnitude)
}>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (if negative {
        magnitude <= i128::MAX as int + 1
    } else {
        magnitude <= i128::MAX as int
    }),
    (result is Some) ==> result->Some_0 as int == (if negative { -(magnitude as int) } else { magnitude as int }),
))]
pub(crate) fn signed_decimal(magnitude: u128, negative: bool) -> Option<i128> {
    if magnitude >= MIN_MAGNITUDE {
        if negative && magnitude == MIN_MAGNITUDE {
            return Some(i128::MIN);
        }
        return None;
    }
    let value = i128::try_from(magnitude).ok()?;
    if negative {
        0_i128.checked_sub(value)
    } else {
        Some(value)
    }
}

#[cfg_attr(flux, flux::sig(fn(value: u128, digit: u8) -> Option<u128{v:
    digit <= 9 && value <= 34028236692093846346337460743176821145 &&
    (value != 34028236692093846346337460743176821145 || digit <= 5)
}>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (digit <= 9 && value as int * 10 + digit as int <= u128::MAX as int),
    (result is Some) ==> result->Some_0 as int == value as int * 10 + digit as int,
))]
pub(crate) fn checked_decimal_step(value: u128, digit: u8) -> Option<u128> {
    if digit > 9 || value > u128::MAX / 10 || (value == u128::MAX / 10 && digit > 5) {
        return None;
    }
    let scaled = value.checked_mul(10)?;
    scaled.checked_add(u128::from(digit))
}

#[cfg(inventory_verus)]
verus! {
    fn parse_tenth(digit: u8) -> (value: i128)
        requires 49 <= digit <= 51,
        ensures value as int == (digit as int - 48) * 1000000000,
    {
        let bytes = [48u8, 46, digit];
        let text = bytes.as_slice();
        proof {
            reveal_with_fuel(decimal::digits, 4);
            assert(decimal::valid_at(text@, 1));
            assert(decimal::valid(text@));
        }
        let parsed = decimal::parse_units(text);
        let result = parsed.unwrap();
        proof {
            let point = choose|p: int| decimal::represents(text@, p, result);
            assert(1 <= point <= 3);
            if point > 1 {
                assert(decimal::decimal_digits(text@, 0, point));
                assert(text@[1] == 46);
                assert(false);
            }
            assert(point == 1);
            reveal_with_fuel(decimal::digits, 4);
        }
        result
    }

    fn price_bridge_tenths() {
        let left = parse_tenth(49);
        let right = parse_tenth(50);
        let expected = parse_tenth(51);
        let result = checked_sum(left, right, CalculationError::Overflow);
        assert(result == Ok::<i128, CalculationError>(expected));
        assert(expected == 3000000000);
        let rejected = checked_sum(i128::MAX, left, CalculationError::Overflow);
        assert(rejected == Err::<i128, CalculationError>(CalculationError::Overflow));
        let charge = checked_price_amount(expected, 10000000000, true, 7u8, 15u8);
        let maximum = checked_price_amount(i128::MAX, 10000000000, true, 7u8, 15u8);
        assert(maximum == Ok::<(i128, u8, u8), CalculationError>((i128::MAX, 7, 15)));
        let minimum = checked_price_amount(i128::MIN, 10000000000, true, 7u8, 15u8);
        assert(minimum == Ok::<(i128, u8, u8), CalculationError>((i128::MIN, 7, 15)));
        let half_maximum = checked_price_amount(i128::MAX - 1, 5000000000, true, 7u8, 15u8);
        assert(half_maximum == Ok::<(i128, u8, u8), CalculationError>((85070591730234615865843651857942052863, 7, 15)));
        let positive_overflow = checked_price_amount(i128::MAX, 20000000000, true, 7u8, 15u8);
        assert(positive_overflow == Err::<(i128, u8, u8), CalculationError>(CalculationError::Overflow));
        let negative_overflow = checked_price_amount(i128::MIN, 20000000000, true, 7u8, 15u8);
        assert(negative_overflow == Err::<(i128, u8, u8), CalculationError>(CalculationError::Overflow));
        assert(charge == Ok::<(i128, u8, u8), CalculationError>((3000000000, 7, 15)));
    }
}

#[cfg(kani)]
mod kani_decimal_proofs {
    use super::checked_decimal_step;

    #[kani::proof]
    fn symbolic_decimal_accumulation_matches_checked_arithmetic() {
        let value: u128 = kani::any();
        let digit: u8 = kani::any();
        let expected = if digit <= 9 {
            value
                .checked_mul(10)
                .and_then(|scaled| scaled.checked_add(u128::from(digit)))
        } else {
            None
        };
        assert_eq!(checked_decimal_step(value, digit), expected);
        kani::cover!(digit <= 9 && value == 12, "valid decimal digit accumulates");
        kani::cover!(digit == 10, "invalid decimal digit rejected");
        kani::cover!(
            digit == 9 && value == u128::MAX,
            "decimal accumulation overflow rejected"
        );
    }
}
#[cfg_attr(flux, flux::sig(fn(year: u16, month: u8, day: u8) -> bool[
    year >= 1 && year <= 9999 && month >= 1 && month <= 12 && day >= 1 && (
        ((month == 1 || month == 3 || month == 5 || month == 7 || month == 8 || month == 10 || month == 12) && day <= 31) ||
        ((month == 4 || month == 6 || month == 9 || month == 11) && day <= 30) ||
        (month == 2 && day <= (if year % 400 == 0 || (year % 4 == 0 && year % 100 != 0) { 29 } else { 28 }))
    )
]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (
        year >= 1 && year <= 9999 && month >= 1 && month <= 12 && day >= 1 &&
        (((month == 1 || month == 3 || month == 5 || month == 7 || month == 8 || month == 10 || month == 12) && day <= 31) ||
        ((month == 4 || month == 6 || month == 9 || month == 11) && day <= 30) ||
        (month == 2 && day <= (if year % 400 == 0 || (year % 4 == 0 && year % 100 != 0) { 29u8 } else { 28u8 })))
    ),
))]
pub(crate) fn date_valid(year: u16, month: u8, day: u8) -> bool {
    if year == 0 || year > 9999 || day == 0 {
        return false;
    }
    let limit = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => match (year % 4, year % 100, year % 400) {
            (_, _, 0) => 29,
            (_, 0, _) => 28,
            (0, _, _) => 29,
            _ => 28,
        },
        _ => return false,
    };
    day <= limit
}
