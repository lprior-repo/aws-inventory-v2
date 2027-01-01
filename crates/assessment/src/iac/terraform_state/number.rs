use num_bigint::BigUint;
use num_integer::Integer;
use std::cmp::Ordering;
use std::ops::{DivAssign, MulAssign};

pub(super) fn valid_cty_number(token: &str) -> bool {
    number_in_range(token) == Some(true)
}

fn number_in_range(token: &str) -> Option<bool> {
    let unsigned = token.strip_prefix(['-', '+']).unwrap_or(token);
    let (mantissa, suffix) = unsigned.split_at(
        unsigned
            .find(['e', 'E', 'p', 'P'])
            .unwrap_or(unsigned.len()),
    );
    let exponent = if suffix.is_empty() {
        0
    } else {
        suffix.get(1..)?.parse::<i64>().ok()?
    };
    let binary = suffix.starts_with(['p', 'P']);
    let mut integer_digits = None;
    let mut digits = 0_i64;
    let mut first = None;
    for byte in mantissa.bytes() {
        match byte {
            b'.' if integer_digits.is_none() => integer_digits = Some(digits),
            b'0'..=b'9' => {
                if first.is_none() && byte != b'0' {
                    first = Some(digits);
                }
                digits = digits.checked_add(1)?;
            }
            _ => return None,
        }
    }
    if digits == 0 {
        return None;
    }
    let Some(present_first) = first else {
        return Some(true);
    };
    let order = integer_digits
        .unwrap_or(digits)
        .checked_sub(present_first)?
        .checked_sub(1)?;
    let (decimal_order, binary_power) = if binary {
        (order, exponent)
    } else {
        (order.checked_add(exponent)?, 0)
    };
    Some(binary_in_range(mantissa, decimal_order, binary_power))
}

fn compare_digits(mantissa: &str, bound: &[u8]) -> Ordering {
    let mut digits = mantissa
        .bytes()
        .filter(u8::is_ascii_digit)
        .skip_while(|b| *b == b'0');
    for &digit in bound {
        let cmp = digits.next().unwrap_or(b'0').cmp(&digit);
        if !cmp.is_eq() {
            return cmp;
        }
    }
    if digits.any(|b| b != b'0') {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

fn binary_in_range(mantissa: &str, order: i64, exponent: i64) -> bool {
    let low = i64::from(i32::MIN)
        .saturating_sub(1)
        .saturating_sub(exponent);
    let high = i64::from(i32::MAX).saturating_sub(exponent);
    !compare_power(mantissa, order, low).is_lt() && compare_power(mantissa, order, high).is_lt()
}

fn compare_power(mantissa: &str, order: i64, power: i64) -> Ordering {
    let product = i128::from(power).saturating_mul(301_029_995_663_981_195);
    let scale = 1_000_000_000_000_000_000_i128;
    let approx = product.div_euclid(scale);
    let delta = i128::from(order).saturating_sub(approx);
    if delta.unsigned_abs() > 1 {
        return delta.cmp(&0);
    }
    let Ok(magnitude) = u32::try_from(power.unsigned_abs()) else {
        return 0_i64.cmp(&power);
    };
    let base = if power < 0 { 5_u8 } else { 2 };
    let offset = power.min(0);
    let compare = |value: &BigUint, shift: i64| {
        let digits = value.to_str_radix(10);
        let length = i64::try_from(digits.len()).unwrap_or(i64::MAX);
        order
            .cmp(&shift.saturating_add(length).saturating_sub(1))
            .then_with(|| compare_digits(mantissa, digits.as_bytes()))
    };
    if magnitude <= 128 {
        return compare(&BigUint::from(base).pow(magnitude), offset);
    }
    let mut precision = 32_u32;
    loop {
        let divisor = BigUint::from(10_u8).pow(precision);
        let limit = divisor.pow(2);
        let mut lower = BigUint::from(1_u8);
        let mut upper = BigUint::from(1_u8);
        let mut shift = 0_i64;
        for bit in (0..u32::BITS).rev() {
            lower = lower.pow(2);
            upper = upper.pow(2);
            shift = shift.saturating_mul(2);
            if magnitude & (1_u32 << bit) != 0 {
                lower.mul_assign(base);
                upper.mul_assign(base);
            }
            while upper >= limit {
                lower.div_assign(&divisor);
                upper = upper.div_ceil(&divisor);
                shift = shift.saturating_add(i64::from(precision));
            }
        }
        let next_scale = offset.saturating_add(shift);
        let cmp = compare(&lower, next_scale);
        if cmp.is_lt() || lower == upper {
            return cmp;
        }
        if compare(&upper, next_scale).is_gt() {
            return Ordering::Greater;
        }
        precision = precision.saturating_mul(2);
    }
}
