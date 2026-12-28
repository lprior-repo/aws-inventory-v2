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

    spec fn number_start(bytes: Seq<u8>) -> int {
        if bytes[0] == 45 || bytes[0] == 43 { 1 } else { 0 }
    }

    spec fn scan(bytes: Seq<u8>, start: int, i: int, point: int) -> Option<int>
        decreases bytes.len() - i,
    {
        if i >= bytes.len() {
            Some(point)
        } else if bytes[i] == 46 {
            if i == start || point != bytes.len() { None }
            else { scan(bytes, start, i + 1, i) }
        } else if 48 <= bytes[i] <= 57 {
            scan(bytes, start, i + 1, point)
        } else {
            None
        }
    }

    spec fn finish(bytes: Seq<u8>, start: int, point: int) -> Result<i128, DecimalError> {
        let places = if point == bytes.len() { 0int } else { bytes.len() - point - 1 };
        let whole = digits(bytes, start, point);
        let fractional_digits = if places == 0 { 0int } else { digits(bytes, point + 1, bytes.len() as int) };
        let fraction = fractional_digits * fraction_factor(places);
        let magnitude = whole * 10000000000 + fraction;
        let signed = if bytes[0] == 45 { -magnitude } else { magnitude };
        if places > 10 {
            Err(DecimalError::TooPrecise)
        } else if point == start || (point < bytes.len() && places == 0) {
            Err(DecimalError::Invalid)
        } else if whole > u128::MAX || fractional_digits > u128::MAX || fraction > u128::MAX
            || fraction >= 10000000000 || magnitude > u128::MAX
            || !(i128::MIN as int <= signed <= i128::MAX as int) {
            Err(DecimalError::Overflow)
        } else {
            Ok(signed as i128)
        }
    }

    pub(crate) closed spec fn units_result(bytes: Seq<u8>) -> Result<i128, DecimalError> {
        if bytes.len() == 0 {
            Err(DecimalError::Invalid)
        } else {
            let start = number_start(bytes);
            match scan(bytes, start, start, bytes.len() as int) {
                None => Err(DecimalError::Invalid),
                Some(point) => finish(bytes, start, point),
            }
        }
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> start < end && decimal_digits(bytes@, start as int, end as int),
    result.is_ok() ==> result.unwrap() as int == digits(bytes@, start as int, end as int),
    start == end ==> result == Err(DecimalError::Invalid),
    start < end && decimal_digits(bytes@, start as int, end as int) && result.is_err()
        ==> result == Err(DecimalError::Overflow),
    start < end && decimal_digits(bytes@, start as int, end as int) &&
        digits(bytes@, start as int, end as int) <= u128::MAX as int ==> result.is_ok(),
))]
pub(crate) fn parse_digits(bytes: &[u8], start: usize, end: usize) -> Result<u128, DecimalError> {
    if start >= end || end > bytes.len() {
        return Err(DecimalError::Invalid);
    }
    let mut index = start;
    let mut value = 0u128;
    macro_rules! parse_digit_loop {
        ($emit:ident $($spec:tt)*) => {
            $emit! {
                while index < end $($spec)* {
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
            }
        };
    }
    #[cfg(inventory_verus)]
    parse_digit_loop!(verus_exec_expr
        invariant
            start <= index <= end <= bytes.len(),
            decimal_digits(bytes@, start as int, index as int),
            value as int == digits(bytes@, start as int, index as int),
        decreases end - index,
    );
    #[cfg(not(inventory_verus))]
    {
        macro_rules! rust_expr {
            ($expr:expr) => {
                $expr
            };
        }
        parse_digit_loop!(rust_expr);
    }
    Ok(value)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == units_result(bytes@),
    result.is_ok() ==> exact(bytes@, result.unwrap()),
    valid(bytes@) ==> result.is_ok(),
))]
pub(crate) fn parse_units(bytes: &[u8]) -> Result<i128, DecimalError> {
    #[cfg(inventory_verus)]
    proof! {
        if valid(bytes@) {
            assert(valid_at(bytes@, separator(bytes@)));
            assert(bytes@.len() > 0);
        }
    }
    let first = *bytes.first().ok_or(DecimalError::Invalid)?;
    let negative = first == b'-';
    let start = if negative || first == b'+' { 1usize } else { 0 };
    let mut point = bytes.len();
    let mut index = start;
    macro_rules! parse_units_loop {
        ($emit:ident $($spec:tt)*) => {
            $emit! {
                while index < bytes.len() $($spec)* {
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
                    #[cfg(inventory_verus)]
                    proof! { reveal_with_fuel(scan, 2); }
                    if byte == b'.' {
                        if point != bytes.len() || index == start {
                            #[cfg(inventory_verus)]
                            proof! { assert(units_result(bytes@) == Err(DecimalError::Invalid)); }
                            return Err(DecimalError::Invalid);
                        }
                        point = index;
                    } else {
                        if !is_ascii_digit(byte) {
                            #[cfg(inventory_verus)]
                            proof! { assert(units_result(bytes@) == Err(DecimalError::Invalid)); }
                            return Err(DecimalError::Invalid);
                        }
                        #[cfg(inventory_verus)]
                        proof! {
                            if valid(bytes@) {
                                assert(valid_at(bytes@, separator(bytes@)));
                                assert(byte == bytes@[index as int]);
                                assert((index < separator(bytes@) ==> byte != 46)
                                    && (index > separator(bytes@) ==> byte != 46));
                            }
                        }
                    }
                    index = index.saturating_add(1);
                }
            }
        };
    }
    #[cfg(inventory_verus)]
    parse_units_loop!(verus_exec_expr
        invariant
            0 < bytes.len(), first == bytes@[0], negative == (first == 45),
            start <= index <= bytes.len(), start == number_start(bytes@),
            scan(bytes@, start as int, start as int, bytes.len() as int)
                == scan(bytes@, start as int, index as int, point as int),
            valid(bytes@) ==> valid_at(bytes@, separator(bytes@)),
            valid(bytes@) ==> point as int == if index <= separator(bytes@) { bytes@.len() as int } else { separator(bytes@) },
            start <= point <= bytes.len(),
            decimal_digits(bytes@, start as int, if index <= point { index as int } else { point as int }),
            point < bytes.len() ==> start < point < index && bytes@[point as int] == 46
                && decimal_digits(bytes@, point as int + 1, index as int),
        decreases bytes.len() - index,
    );
    #[cfg(not(inventory_verus))]
    {
        macro_rules! rust_expr {
            ($expr:expr) => {
                $expr
            };
        }
        parse_units_loop!(rust_expr);
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal_with_fuel(scan, 2);
        assert(units_result(bytes@) == finish(bytes@, start as int, point as int));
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
    #[cfg(inventory_verus)]
    proof! {
        nonnegative(bytes@, start as int, point as int);
        if valid(bytes@) {
            assert(digits(bytes@, start as int, point as int) <= u128::MAX as int);
        }
        if point < bytes.len() {
            nonnegative(bytes@, after as int, bytes@.len() as int);
        }
    }
    let whole = parse_digits(bytes, start, point)?;
    let fraction = if point == bytes.len() {
        0
    } else {
        #[cfg(inventory_verus)]
        proof! {
            if valid(bytes@) {
                let f = digits(bytes@, after as int, bytes@.len() as int);
                let factor = fraction_factor(places as int);
                assert(0 <= f * factor < 10000000000);
                assert(1 <= factor);
                assert(f <= u128::MAX as int) by (nonlinear_arith)
                    requires 0 <= f, 1 <= factor, f * factor < 10000000000;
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

#[cfg(inventory_verus)]
verus! {
    pub(crate) proof fn equal_digits_have_equal_bytes(
        left: Seq<u8>, right: Seq<u8>, start: int, end: int,
    )
        requires
            decimal_digits(left, start, end),
            decimal_digits(right, start, end),
            digits(left, start, end) == digits(right, start, end),
        ensures
            forall|i: int| start <= i < end ==> left[i] == right[i],
        decreases end - start,
    {
        if start < end {
            assert(48 <= left[end - 1] <= 57);
            assert(48 <= right[end - 1] <= 57);
            reveal_with_fuel(digits, 2);
            assert(digits(left, start, end)
                == 10 * digits(left, start, end - 1) + left[end - 1] as int - 48);
            assert(digits(right, start, end)
                == 10 * digits(right, start, end - 1) + right[end - 1] as int - 48);
            assert(left[end - 1] == right[end - 1]);
            assert(digits(left, start, end - 1) == digits(right, start, end - 1));
            assert(decimal_digits(left, start, end - 1));
            assert(decimal_digits(right, start, end - 1));
            equal_digits_have_equal_bytes(left, right, start, end - 1);
            assert forall|i: int| start <= i < end implies left[i] == right[i] by {
                if i < end - 1 {
                    assert(left[i] == right[i]);
                }
            }
        }
    }
}
