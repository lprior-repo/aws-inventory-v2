use super::{
    checked_decimal_magnitude, checked_decimal_step, is_ascii_digit, pad_fraction, signed_decimal,
};
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DecimalError {
    Invalid,
    TooPrecise,
    Overflow,
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn digits(bytes: Seq<u8>, start: int, end: int) -> int
        decreases end - start,
    {
        if end <= start { 0 } else {
            10 * digits(bytes, start, end - 1) + bytes[end - 1] as int - 48
        }
    }

    pub(crate) open spec fn decimal_digits(bytes: Seq<u8>, start: int, end: int) -> bool {
        0 <= start <= end <= bytes.len() &&
            forall|i: int| start <= i < end ==> 48 <= #[trigger] bytes[i] <= 57
    }

    pub(crate) open spec fn fraction_factor(n: int) -> int {
        if n == 1 { 1000000000 } else if n == 2 { 100000000 }
        else if n == 3 { 10000000 } else if n == 4 { 1000000 }
        else if n == 5 { 100000 } else if n == 6 { 10000 }
        else if n == 7 { 1000 } else if n == 8 { 100 }
        else if n == 9 { 10 } else { 1 }
    }

    pub(crate) open spec fn represents(bytes: Seq<u8>, point: int, units: i128) -> bool {
        let start: int = if bytes[0] == 45 || bytes[0] == 43 { 1 } else { 0 };
        let n = bytes.len() as int;
        let fraction = if point == n { 0int } else {
            digits(bytes, point + 1, n) * fraction_factor(n - point - 1)
        };
        let magnitude = digits(bytes, start, point) * 10000000000 + fraction;
        n > 0 && start < point && decimal_digits(bytes, start, point) &&
            (point == n || (bytes[point] == 46 && 1 <= n - point - 1 <= 10 &&
                decimal_digits(bytes, point + 1, n))) &&
            units as int == if bytes[0] == 45 { -magnitude } else { magnitude }
    }

    pub(crate) open spec fn exact(bytes: Seq<u8>, units: i128) -> bool {
        exists|point: int| #[trigger] represents(bytes, point, units)
    }

    pub(crate) open spec fn valid_at(bytes: Seq<u8>, point: int) -> bool {
        let n = bytes.len() as int;
        let start: int = if bytes[0] == 45 || bytes[0] == 43 { 1 } else { 0 };
        let fraction = if point == n { 0int } else {
            digits(bytes, point + 1, n) * fraction_factor(n - point - 1)
        };
        let magnitude = digits(bytes, start, point) * 10000000000 + fraction;
        n > 0 && start < point && decimal_digits(bytes, start, point) &&
            (point == n || (bytes[point] == 46 && 1 <= n - point - 1 <= 10 &&
                decimal_digits(bytes, point + 1, n))) &&
            0 <= fraction < 10000000000 &&
            0 <= magnitude <= i128::MAX as int + (if bytes[0] == 45 { 1int } else { 0int })
    }

    pub(crate) open spec fn valid(bytes: Seq<u8>) -> bool {
        exists|point: int| #[trigger] valid_at(bytes, point)
    }

    spec fn separator(bytes: Seq<u8>) -> int {
        choose|point: int| valid_at(bytes, point)
    }

    proof fn prefix_bound(bytes: Seq<u8>, start: int, prefix: int, end: int)
        requires decimal_digits(bytes, start, end), start <= prefix <= end,
        ensures digits(bytes, start, prefix) <= digits(bytes, start, end),
        decreases end - prefix,
    {
        if prefix < end {
            prefix_bound(bytes, start, prefix, end - 1);
            assert(48 <= bytes[end - 1] <= 57);
            assert(digits(bytes, start, end) == 10 * digits(bytes, start, end - 1) + bytes[end - 1] as int - 48);
            if digits(bytes, start, end - 1) < 0 {
                nonnegative(bytes, start, end - 1);
            }
        }
    }

    proof fn nonnegative(bytes: Seq<u8>, start: int, end: int)
        requires decimal_digits(bytes, start, end),
        ensures digits(bytes, start, end) >= 0,
        decreases end - start,
    {
        if start < end {
            nonnegative(bytes, start, end - 1);
            assert(48 <= bytes[end - 1] <= 57);
        }
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> start < end && decimal_digits(bytes@, start as int, end as int),
    result.is_ok() ==> result.unwrap() as int == digits(bytes@, start as int, end as int),
    start < end && decimal_digits(bytes@, start as int, end as int) &&
        digits(bytes@, start as int, end as int) <= u128::MAX as int ==> result.is_ok(),
))]
pub(crate) fn parse_digits(bytes: &[u8], start: usize, end: usize) -> Result<u128, DecimalError> {
    if start >= end || end > bytes.len() {
        return Err(DecimalError::Invalid);
    }
    let mut index = start;
    let mut value = 0u128;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            start <= index <= end <= bytes.len(),
            decimal_digits(bytes@, start as int, index as int),
            value as int == digits(bytes@, start as int, index as int),
        decreases end - index,
    ))]
    while index < end {
        let byte = *bytes.get(index).ok_or(DecimalError::Invalid)?;
        if !is_ascii_digit(byte) {
            return Err(DecimalError::Invalid);
        }
        let digit = byte.checked_sub(b'0').ok_or(DecimalError::Invalid)?;
        #[cfg(inventory_verus)]
        proof! {
            if decimal_digits(bytes@, start as int, end as int) {
                prefix_bound(bytes@, start as int, index as int + 1, end as int);
                assert(digits(bytes@, start as int, index as int + 1) == value as int * 10 + digit as int);
            }
        }
        value = checked_decimal_step(value, digit).ok_or(DecimalError::Overflow)?;
        #[cfg(inventory_verus)]
        proof! { assert(digits(bytes@, start as int, index as int + 1) == value as int); }
        index = index.saturating_add(1);
    }
    Ok(value)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> exact(bytes@, result.unwrap()),
    valid(bytes@) ==> result.is_ok(),
))]
pub(crate) fn parse_units(bytes: &[u8]) -> Result<i128, DecimalError> {
    let first = *bytes.first().ok_or(DecimalError::Invalid)?;
    let negative = first == b'-';
    let start = if negative || first == b'+' { 1usize } else { 0 };
    let mut point = bytes.len();
    let mut index = start;
    #[cfg(inventory_verus)]
    proof! {
        if valid(bytes@) {
            assert(valid_at(bytes@, separator(bytes@)));
        }
    }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            start <= index <= bytes.len(),
            start == if bytes@[0] == 45 || bytes@[0] == 43 { 1int } else { 0int },
            valid(bytes@) ==> valid_at(bytes@, separator(bytes@)),
            valid(bytes@) ==> point as int == if index <= separator(bytes@) { bytes@.len() as int } else { separator(bytes@) },
            start <= point <= bytes.len(),
            point < bytes.len() ==> bytes@[point as int] == 46,
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        #[cfg(inventory_verus)]
        proof! {
            if valid(bytes@) {
                let p = separator(bytes@);
                if index < p {
                    assert(decimal_digits(bytes@, start as int, p));
                    assert(48 <= bytes@[index as int] <= 57);
                } else if index > p {
                    assert(decimal_digits(bytes@, p + 1, bytes@.len() as int));
                    assert(48 <= bytes@[index as int] <= 57);
                }
            }
        }
        let byte = *bytes.get(index).ok_or(DecimalError::Invalid)?;
        if byte == b'.' {
            if point != bytes.len() || index == start {
                return Err(DecimalError::Invalid);
            }
            point = index;
        } else if !is_ascii_digit(byte) {
            return Err(DecimalError::Invalid);
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! {
        if valid(bytes@) {
            assert(point as int == separator(bytes@));
            assert(valid_at(bytes@, point as int));
        }
    }
    let after = point.saturating_add(1);
    let places = bytes.len().saturating_sub(after);
    if places > 10 {
        return Err(DecimalError::TooPrecise);
    }
    if point < bytes.len() && places == 0 {
        return Err(DecimalError::Invalid);
    }
    let whole = parse_digits(bytes, start, point)?;
    let fraction = if point == bytes.len() {
        0
    } else {
        #[cfg(inventory_verus)]
        proof! {
            if valid(bytes@) {
                let f = digits(bytes@, after as int, bytes@.len() as int);
                assert(0 <= f * fraction_factor(places as int) < 10000000000);
                assert(f <= u128::MAX as int);
            }
        }
        let value = parse_digits(bytes, after, bytes.len())?;
        pad_fraction(value, places).ok_or(DecimalError::Overflow)?
    };
    let magnitude = checked_decimal_magnitude(whole, fraction).ok_or(DecimalError::Overflow)?;
    let units = signed_decimal(magnitude, negative).ok_or(DecimalError::Overflow)?;
    #[cfg(inventory_verus)]
    proof! {
        let n = bytes@.len() as int;
        let p = point as int;
        assert(first == bytes@[0]);
        assert(whole as int == digits(bytes@, start as int, p));
        if p < n {
            assert(bytes@[p] == 46);
            assert(1 <= n - p - 1 <= 10);
            assert(decimal_digits(bytes@, p + 1, n));
            assert(fraction as int == digits(bytes@, p + 1, n) * fraction_factor(n - p - 1));
        } else {
            assert(fraction == 0);
        }
        assert(magnitude as int == whole as int * 10000000000 + fraction as int);
        assert(units as int == if negative { -(magnitude as int) } else { magnitude as int });
        assert(represents(bytes@, p, units));
    }
    Ok(units)
}
