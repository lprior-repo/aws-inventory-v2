use super::DecodeError;
use serde_json::Number;
use std::io::Write;

const LIMB_BASE: u64 = 1_000_000_000;
const LIMB_DIGITS: usize = 9;
const DECIMAL_LIMBS: usize = 86;
const DECIMAL_TOKEN_BYTES: usize = 784;

pub(super) fn parse(input: &mut &[u8]) -> Result<Option<Number>, DecodeError> {
    Lexeme::read(input).map(Lexeme::exact)
}

struct Lexeme<'a> {
    token: &'a [u8],
    mantissa: &'a [u8],
    whole_len: usize,
    negative: bool,
    integer_syntax: bool,
    exponent: Option<i64>,
}

impl<'a> Lexeme<'a> {
    fn read(input: &mut &'a [u8]) -> Result<Self, DecodeError> {
        let original = *input;
        let negative = consume(input, b'-');
        let unsigned = *input;
        let whole = take_digits(input)?;
        if whole.first() == Some(&b'0') && whole.len() > 1 {
            return Err(DecodeError::Malformed);
        }
        let has_fraction = consume(input, b'.');
        if has_fraction {
            take_digits(input)?;
        }
        let mantissa = consumed(unsigned, input)?;
        let has_exponent = consume(input, b'e') || consume(input, b'E');
        let exponent = if has_exponent {
            read_exponent(input)?
        } else {
            Some(0)
        };
        Ok(Self {
            token: consumed(original, input)?,
            mantissa,
            whole_len: whole.len(),
            negative,
            integer_syntax: !has_fraction && !has_exponent,
            exponent,
        })
    }

    fn exact(self) -> Option<Number> {
        if let Some(integer) = self.exact_integer() {
            return Some(integer);
        }
        let Some(first) = self.mantissa.iter().position(nonzero_digit) else {
            return Number::from_f64(if self.negative { -0.0 } else { 0.0 });
        };
        let decimal = self.significant(first)?;
        let value = if self.token.len() <= DECIMAL_TOKEN_BYTES {
            parse_float(self.token)?
        } else {
            decimal.parse_normalized(self.negative)?
        };
        if value.is_sign_negative() != self.negative {
            return None;
        }
        let binary = BinaryDecimal::from_float(value)?;
        (decimal.scale == binary.scale && binary.matches(decimal))
            .then_some(value)
            .and_then(Number::from_f64)
    }

    fn exact_integer(&self) -> Option<Number> {
        if !self.integer_syntax || self.token.len() > 20 || self.token == b"-0" {
            return None;
        }
        let text = std::str::from_utf8(self.token).ok()?;
        if self.negative {
            text.parse::<i64>().ok().map(Number::from)
        } else {
            text.parse::<u64>().ok().map(Number::from)
        }
    }

    fn significant(&self, first: usize) -> Option<Decimal<'a>> {
        let last = self.mantissa.iter().rposition(nonzero_digit)?;
        let digits = self.mantissa.get(first..=last)?;
        let includes_dot = first < self.whole_len && self.whole_len < last;
        let len = digits.len().checked_sub(usize::from(includes_dot))?;
        if len > LIMB_DIGITS.checked_mul(DECIMAL_LIMBS)? {
            return None;
        }
        let offset = i64::try_from(self.whole_len)
            .ok()?
            .checked_sub(i64::try_from(last).ok()?)?
            .checked_sub(i64::from(last < self.whole_len))?;
        let scale = self.exponent?.checked_add(offset)?;
        let magnitude = scale
            .checked_add(i64::try_from(len).ok()?)?
            .checked_sub(1)?;
        (-324..=308)
            .contains(&magnitude)
            .then_some(Decimal { digits, scale })
    }
}

fn nonzero_digit(byte: &u8) -> bool {
    matches!(byte, b'1'..=b'9')
}

fn consume(input: &mut &[u8], expected: u8) -> bool {
    match *input {
        [byte, rest @ ..] if *byte == expected => {
            *input = rest;
            true
        }
        _ => false,
    }
}

fn take_digits<'a>(input: &mut &'a [u8]) -> Result<&'a [u8], DecodeError> {
    let len = input
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    if len == 0 {
        return Err(DecodeError::Malformed);
    }
    let (digits, rest) = (*input)
        .split_at_checked(len)
        .ok_or(DecodeError::Malformed)?;
    *input = rest;
    Ok(digits)
}

fn consumed<'a>(before: &'a [u8], after: &[u8]) -> Result<&'a [u8], DecodeError> {
    let len = before
        .len()
        .checked_sub(after.len())
        .ok_or(DecodeError::Malformed)?;
    before.get(..len).ok_or(DecodeError::Malformed)
}

fn read_exponent(input: &mut &[u8]) -> Result<Option<i64>, DecodeError> {
    let negative = consume(input, b'-');
    if !negative {
        consume(input, b'+');
    }
    let exponent = take_digits(input)?.iter().try_fold(0_i64, |value, byte| {
        value
            .checked_mul(10)?
            .checked_add(i64::from(byte.checked_sub(b'0')?))
    });
    Ok(if negative {
        exponent.and_then(i64::checked_neg)
    } else {
        exponent
    })
}

struct Decimal<'a> {
    digits: &'a [u8],
    scale: i64,
}

impl Decimal<'_> {
    fn parse_normalized(&self, negative: bool) -> Option<f64> {
        let mut bytes = [0; DECIMAL_TOKEN_BYTES];
        let mut output = bytes.as_mut_slice();
        if negative {
            output.write_all(b"-").ok()?;
        }
        for digits in self.digits.split(|byte| *byte == b'.') {
            output.write_all(digits).ok()?;
        }
        write!(output, "e{}", self.scale).ok()?;
        let len = DECIMAL_TOKEN_BYTES.checked_sub(output.len())?;
        parse_float(bytes.get(..len)?)
    }
}

fn parse_float(bytes: &[u8]) -> Option<f64> {
    std::str::from_utf8(bytes).ok()?.parse().ok()
}

struct BinaryDecimal {
    coefficient: u64,
    power: u32,
    factor: u64,
    chunk: u32,
    scale: i64,
}

impl BinaryDecimal {
    fn from_float(value: f64) -> Option<Self> {
        if !value.is_finite() || value == 0.0 {
            return None;
        }
        let bits = value.to_bits();
        let exponent_bits = i32::try_from((bits >> 52) & 0x7ff).ok()?;
        let fraction = bits & ((1_u64 << 52) - 1);
        let (significand, exponent) = if exponent_bits == 0 {
            (fraction, -1074)
        } else {
            (fraction | (1_u64 << 52), exponent_bits.checked_sub(1075)?)
        };
        let twos = significand.trailing_zeros();
        let coefficient = significand.checked_shr(twos)?;
        let converted_exponent = exponent.checked_add(i32::try_from(twos).ok()?)?;
        if converted_exponent < 0 {
            return Some(Self {
                coefficient,
                power: converted_exponent.unsigned_abs(),
                factor: 5,
                chunk: 12,
                scale: i64::from(converted_exponent),
            });
        }
        Self::from_integer(coefficient, u32::try_from(converted_exponent).ok()?)
    }

    fn from_integer(mut coefficient: u64, mut power: u32) -> Option<Self> {
        let mut scale = 0_i64;
        while power > 0 {
            if !coefficient.is_multiple_of(5) {
                break;
            }
            coefficient = coefficient.checked_div(5)?;
            power = power.checked_sub(1)?;
            scale = scale.checked_add(1)?;
        }
        Some(Self {
            coefficient,
            power,
            factor: 2,
            chunk: 29,
            scale,
        })
    }

    fn matches(self, decimal: Decimal<'_>) -> bool {
        let Some(digits) = self.expand() else {
            return false;
        };
        digits.matches(decimal)
    }

    fn expand(self) -> Option<Limbs> {
        let mut digits = Limbs {
            digits: [0; DECIMAL_LIMBS],
            len: 0,
        };
        digits.append(self.coefficient)?;
        let chunk_factor = self.factor.checked_pow(self.chunk)?;
        for _ in 0..self.power.checked_div(self.chunk)? {
            digits.multiply(chunk_factor)?;
        }
        let tail = self.power.checked_rem(self.chunk)?;
        if tail > 0 {
            digits.multiply(self.factor.checked_pow(tail)?)?;
        }
        Some(digits)
    }
}

struct Limbs {
    digits: [u64; DECIMAL_LIMBS],
    len: usize,
}

impl Limbs {
    fn append(&mut self, mut carry: u64) -> Option<()> {
        while carry != 0 {
            *self.digits.get_mut(self.len)? = carry.checked_rem(LIMB_BASE)?;
            self.len = self.len.checked_add(1)?;
            carry = carry.checked_div(LIMB_BASE)?;
        }
        Some(())
    }

    fn multiply(&mut self, factor: u64) -> Option<()> {
        let mut carry = 0_u64;
        for limb in self.digits.get_mut(..self.len)? {
            let product = limb.checked_mul(factor)?.checked_add(carry)?;
            *limb = product.checked_rem(LIMB_BASE)?;
            carry = product.checked_div(LIMB_BASE)?;
        }
        self.append(carry)
    }

    fn matches(&self, decimal: Decimal<'_>) -> bool {
        let Some((last, lower)) = self
            .digits
            .get(..self.len)
            .and_then(|limbs| limbs.split_last())
        else {
            return false;
        };
        let mut input = decimal
            .digits
            .iter()
            .rev()
            .copied()
            .filter(|byte| *byte != b'.');
        for limb in lower {
            if read_limb(&mut input, LIMB_DIGITS) != Some(*limb) {
                return false;
            }
        }
        let Some(len) = last
            .checked_ilog10()
            .and_then(|n| usize::try_from(n).ok())
            .and_then(|n| n.checked_add(1))
        else {
            return false;
        };
        read_limb(&mut input, len) == Some(*last) && input.next().is_none()
    }
}

fn read_limb(input: &mut impl Iterator<Item = u8>, len: usize) -> Option<u64> {
    let mut limb = 0_u64;
    let mut place = 1_u64;
    for _ in 0..len {
        let digit = u64::from(input.next()?.checked_sub(b'0')?);
        limb = limb.checked_add(digit.checked_mul(place)?)?;
        place = place.checked_mul(10)?;
    }
    Some(limb)
}
