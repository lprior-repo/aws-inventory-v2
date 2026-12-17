#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "decimal.rs"]
pub(crate) mod decimal;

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

#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (i128::MIN as int <= left as int + right as int <= i128::MAX as int),
    (result is Some) ==> result->Some_0 as int == left as int + right as int,
))]
pub(crate) fn checked_sum(left: i128, right: i128) -> Option<i128> {
    left.checked_add(right)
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
    if quantity == 10_000_000_000 {
        return Ok((rate, currency, date));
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

#[cfg_attr(flux, flux::sig(fn(value: u128, digits: usize) -> Option<u128>))]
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
        10 => 1,
        _ => return None,
    };
    value.checked_mul(factor)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (integral as int * 10000000000 + fraction as int <= u128::MAX as int &&
        fraction < 10000000000),
    (result is Some) ==> result->Some_0 as int == integral as int * 10000000000 + fraction as int,
))]
pub(crate) fn checked_decimal_magnitude(integral: u128, fraction: u128) -> Option<u128> {
    if fraction >= 10_000_000_000 {
        return None;
    }
    let scaled = integral.checked_mul(10_000_000_000)?;
    scaled.checked_add(fraction)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (if negative {
        magnitude <= i128::MAX as int + 1
    } else {
        magnitude <= i128::MAX as int
    }),
    (result is Some) ==> result->Some_0 as int == (if negative { -(magnitude as int) } else { magnitude as int }),
))]
pub(crate) fn signed_decimal(magnitude: u128, negative: bool) -> Option<i128> {
    if negative && magnitude == MIN_MAGNITUDE {
        return Some(i128::MIN);
    }
    let value = i128::try_from(magnitude).ok()?;
    if negative {
        0_i128.checked_sub(value)
    } else {
        Some(value)
    }
}

#[cfg_attr(flux, flux::sig(fn(value: u128, digit: u8) -> Option<u128>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (digit <= 9 && value as int * 10 + digit as int <= u128::MAX as int),
    (result is Some) ==> result->Some_0 as int == value as int * 10 + digit as int,
))]
pub(crate) fn checked_decimal_step(value: u128, digit: u8) -> Option<u128> {
    if digit > 9 {
        return None;
    }
    let scaled = value.checked_mul(10)?;
    scaled.checked_add(u128::from(digit))
}

#[cfg(inventory_verus)]
verus! {
    fn price_bridge_tenths() {
        let a = checked_decimal_step(0, 1).unwrap();
        let b = checked_decimal_step(0, 2).unwrap();
        let c = checked_decimal_step(0, 3).unwrap();
        let left = signed_decimal(checked_decimal_magnitude(0, pad_fraction(a, 1).unwrap()).unwrap(), false).unwrap();
        let right = signed_decimal(checked_decimal_magnitude(0, pad_fraction(b, 1).unwrap()).unwrap(), false).unwrap();
        let expected = signed_decimal(checked_decimal_magnitude(0, pad_fraction(c, 1).unwrap()).unwrap(), false).unwrap();
        let result = checked_sum(left, right);
        assert(result == Some(expected));
        assert(expected == 3000000000);
        let rejected = checked_sum(i128::MAX, left);
        assert(rejected == None::<i128>);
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
