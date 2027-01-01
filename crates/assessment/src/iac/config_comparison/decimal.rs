use std::fmt::{self, Display, Write};

const TEXT_BYTES: usize = 384;

pub(super) fn equal_display(left: &impl Display, right: &impl Display) -> Option<bool> {
    let mut left_text = DecimalText::new();
    let mut right_text = DecimalText::new();
    write!(&mut left_text, "{left}").ok()?;
    write!(&mut right_text, "{right}").ok()?;
    let parsed_left = Decimal::parse(left_text.as_str()?)?;
    let parsed_right = Decimal::parse(right_text.as_str()?)?;
    if parsed_left.zero || parsed_right.zero {
        return Some(parsed_left.zero && parsed_right.zero);
    }
    Some(
        parsed_left.negative == parsed_right.negative
            && parsed_left.exponent == parsed_right.exponent
            && parsed_left
                .significant_digits()
                .eq(parsed_right.significant_digits()),
    )
}

pub(super) fn float_matches_i64(value: f64, expected: i64) -> bool {
    let Some((negative, magnitude)) = exact_float_integer(value) else {
        return false;
    };
    let actual = if negative {
        if magnitude == 1_u64 << 63 {
            Some(i64::MIN)
        } else {
            i64::try_from(magnitude).ok().and_then(i64::checked_neg)
        }
    } else {
        i64::try_from(magnitude).ok()
    };
    actual == Some(expected)
}

pub(super) fn float_matches_u64(value: f64, expected: u64) -> bool {
    exact_float_integer(value)
        .is_some_and(|(negative, magnitude)| !negative && magnitude == expected)
}

fn exact_float_integer(value: f64) -> Option<(bool, u64)> {
    if !value.is_finite() || value.fract() != 0.0 {
        return None;
    }
    if value == 0.0 {
        return Some((false, 0));
    }

    let bits = value.to_bits();
    let negative = bits >> 63 != 0;
    let exponent_bits = u16::try_from((bits >> 52) & 0x7ff).ok()?;
    let exponent = i32::from(exponent_bits).checked_sub(1023)?;
    let shift = exponent.checked_sub(52)?;
    let significand = (bits & ((1_u64 << 52) - 1)) | (1_u64 << 52);
    let magnitude = if shift >= 0 {
        let converted_shift = u32::try_from(shift).ok()?;
        let magnitude = significand.checked_shl(converted_shift)?;
        (magnitude.checked_shr(converted_shift)? == significand).then_some(magnitude)?
    } else {
        let converted_shift = u32::try_from(shift.checked_neg()?).ok()?;
        if converted_shift >= 64 {
            return None;
        }
        let mask = (1_u64.checked_shl(converted_shift)?).checked_sub(1)?;
        if significand & mask != 0 {
            return None;
        }
        significand.checked_shr(converted_shift)?
    };
    Some((negative, magnitude))
}

struct DecimalText {
    bytes: [u8; TEXT_BYTES],
    len: usize,
}

impl DecimalText {
    fn new() -> Self {
        Self {
            bytes: [0; TEXT_BYTES],
            len: 0,
        }
    }

    fn as_str(&self) -> Option<&str> {
        std::str::from_utf8(self.bytes.get(..self.len)?).ok()
    }
}

impl Write for DecimalText {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let end = self.len.checked_add(text.len()).ok_or(fmt::Error)?;
        let destination = self.bytes.get_mut(self.len..end).ok_or(fmt::Error)?;
        destination.copy_from_slice(text.as_bytes());
        self.len = end;
        Ok(())
    }
}

struct Decimal<'a> {
    negative: bool,
    zero: bool,
    mantissa: &'a [u8],
    first_digit: usize,
    end_digit: usize,
    exponent: i64,
}

impl<'a> Decimal<'a> {
    fn parse(value: &'a str) -> Option<Self> {
        let bytes = value.as_bytes();
        let exponent_index = bytes
            .iter()
            .position(|byte| matches!(byte, b'e' | b'E'))
            .unwrap_or(bytes.len());
        let exponent: i64 = match bytes.get(exponent_index..) {
            Some([]) => 0,
            Some([_, digits @ ..]) => std::str::from_utf8(digits).ok()?.parse().ok()?,
            _ => return None,
        };
        let (negative, mantissa_start) = match bytes.first() {
            Some(b'-') => (true, 1),
            Some(b'+') => (false, 1),
            Some(_) => (false, 0),
            None => return None,
        };
        let mantissa = bytes.get(mantissa_start..exponent_index)?;
        let mut decimal_point = false;
        let mut fractional_digits = 0_usize;
        let mut first_digit = None;
        let mut last_digit = None;
        for (index, byte) in mantissa.iter().enumerate() {
            if *byte == b'.' {
                if decimal_point {
                    return None;
                }
                decimal_point = true;
            } else if byte.is_ascii_digit() {
                if decimal_point {
                    fractional_digits = fractional_digits.checked_add(1)?;
                }
                if *byte != b'0' {
                    first_digit.get_or_insert(index);
                    last_digit = Some(index);
                }
            } else {
                return None;
            }
        }
        let Some(present_first_digit) = first_digit else {
            return Some(Self {
                negative: false,
                zero: true,
                mantissa,
                first_digit: 0,
                end_digit: 0,
                exponent: 0,
            });
        };
        let resolved_last_digit = last_digit?;
        let end_digit = resolved_last_digit.checked_add(1)?;
        let trailing_zeros = mantissa
            .get(end_digit..)?
            .iter()
            .filter(|byte| byte.is_ascii_digit())
            .count();
        let inner_exponent = exponent
            .checked_sub(i64::try_from(fractional_digits).ok()?)?
            .checked_add(i64::try_from(trailing_zeros).ok()?)?;
        Some(Self {
            negative,
            zero: false,
            mantissa,
            first_digit: present_first_digit,
            end_digit,
            exponent: inner_exponent,
        })
    }

    fn significant_digits(&self) -> impl Iterator<Item = u8> + '_ {
        self.mantissa
            .get(self.first_digit..self.end_digit)
            .into_iter()
            .flatten()
            .copied()
            .filter(u8::is_ascii_digit)
    }
}
