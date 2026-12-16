use thiserror::Error;

pub const MONEY_SCALE: u32 = 10;
mod decision;

const SCALE_FACTOR: u128 = 10_000_000_000;
const FRACTION_DIGITS: usize = 10;
const ZERO_PADDING: &[u8] = b"0000000000";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Currency([u8; 3]);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct DecimalScaled(i128);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Money {
    minor: i128,
    currency: Currency,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unit {
    Hours,
    GBMonth,
    Requests,
    ProvisionedConcurrency,
    CacheUnits,
    InferenceUnits,
    DatabaseThroughputUnits,
    IOPS,
    Throughput,
    FixedFee,
    Bytes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct UsageQuantity {
    unit: Unit,
    amount: DecimalScaled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum PriceError {
    #[error("invalid decimal syntax")]
    InvalidDecimal,
    #[error("decimal has more than ten fractional digits")]
    TooPrecise,
    #[error("decimal value exceeds the supported range")]
    Overflow,
    #[error("currency must contain exactly three uppercase ASCII letters")]
    InvalidCurrency,
    #[error("money values have different currencies")]
    CurrencyMismatch,
    #[error("usage quantity cannot be negative")]
    NegativeQuantity,
}

impl Currency {
    pub fn parse(value: &str) -> Result<Self, PriceError> {
        let bytes = value.as_bytes();
        if bytes.len() != 3 || !bytes.iter().all(u8::is_ascii_uppercase) {
            return Err(PriceError::InvalidCurrency);
        }
        let code = <[u8; 3]>::try_from(bytes).map_err(|_| PriceError::InvalidCurrency)?;
        Ok(Self(code))
    }

    pub const USD: Self = Self(*b"USD");
    pub const EUR: Self = Self(*b"EUR");

    pub const fn code(self) -> [u8; 3] {
        self.0
    }
}

impl DecimalScaled {
    pub const fn from_scaled(value: i128) -> Self {
        Self(value)
    }

    pub const fn scaled_units(self) -> i128 {
        self.0
    }

    pub fn parse(value: &str) -> Result<Self, PriceError> {
        parse_decimal(value)
    }
}

impl Money {
    pub const fn new(minor: i128, currency: Currency) -> Self {
        Self { minor, currency }
    }

    pub const fn scaled_units(self) -> i128 {
        self.minor
    }

    pub const fn currency(self) -> Currency {
        self.currency
    }

    pub fn checked_add(self, other: Self) -> Result<Self, PriceError> {
        if self.currency != other.currency {
            return Err(PriceError::CurrencyMismatch);
        }
        decision::checked_sum(self.minor, other.minor)
            .map(|minor| Self::new(minor, self.currency))
            .ok_or(PriceError::Overflow)
    }
}

impl UsageQuantity {
    pub fn new(unit: Unit, amount: DecimalScaled) -> Result<Self, PriceError> {
        if amount.scaled_units() < 0 {
            return Err(PriceError::NegativeQuantity);
        }
        Ok(Self { unit, amount })
    }

    pub const fn unit(self) -> Unit {
        self.unit
    }

    pub const fn amount(self) -> DecimalScaled {
        self.amount
    }
}

pub fn new_money(minor: i128, currency: Currency) -> Result<Money, PriceError> {
    Ok(Money::new(minor, currency))
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result.as_ref().map_or(false, |sum| {
        left.currency == right.currency
            && left.minor.checked_add(right.minor) == Some(sum.minor)
            && sum.currency == left.currency
    }),
))]
#[cfg_attr(flux, flux::sig(fn(left: Money, right: Money) -> Result<Money, PriceError>))]
pub fn add_money(left: Money, right: Money) -> Result<Money, PriceError> {
    left.checked_add(right)
}

pub fn parse_decimal(value: &str) -> Result<DecimalScaled, PriceError> {
    let (negative, unsigned) = match value.as_bytes().first() {
        Some(b'-') => (true, value.get(1..).ok_or(PriceError::InvalidDecimal)?),
        Some(b'+') => (false, value.get(1..).ok_or(PriceError::InvalidDecimal)?),
        Some(_) => (false, value),
        None => return Err(PriceError::InvalidDecimal),
    };
    let (integral, fractional) = match unsigned.split_once('.') {
        Some((integral, fractional)) => {
            if fractional.contains('.') {
                return Err(PriceError::InvalidDecimal);
            }
            if fractional.len() > FRACTION_DIGITS {
                return Err(PriceError::TooPrecise);
            }
            if fractional.is_empty() {
                return Err(PriceError::InvalidDecimal);
            }
            (integral.as_bytes(), Some(fractional.as_bytes()))
        }
        None => (unsigned.as_bytes(), None),
    };
    if integral.is_empty() {
        return Err(PriceError::InvalidDecimal);
    }
    let integral_value = parse_digits(integral)?;
    let fractional_value = match fractional {
        Some(digits) => {
            let padding = FRACTION_DIGITS
                .checked_sub(digits.len())
                .ok_or(PriceError::TooPrecise)?;
            parse_digits(
                digits
                    .iter()
                    .copied()
                    .chain(ZERO_PADDING.iter().copied().take(padding)),
            )?
        }
        None => 0,
    };
    let magnitude = integral_value
        .checked_mul(SCALE_FACTOR)
        .and_then(|scaled| scaled.checked_add(fractional_value))
        .ok_or(PriceError::Overflow)?;
    let maximum = u128::try_from(i128::MAX).map_err(|_| PriceError::Overflow)?;
    let signed = if negative {
        let minimum_magnitude = maximum.checked_add(1).ok_or(PriceError::Overflow)?;
        if magnitude > minimum_magnitude {
            return Err(PriceError::Overflow);
        }
        if magnitude == minimum_magnitude {
            i128::MIN
        } else {
            i128::try_from(magnitude)
                .map_err(|_| PriceError::Overflow)?
                .checked_neg()
                .ok_or(PriceError::Overflow)?
        }
    } else {
        i128::try_from(magnitude).map_err(|_| PriceError::Overflow)?
    };
    Ok(DecimalScaled::from_scaled(signed))
}

fn parse_digits(digits: impl Iterator<Item = u8>) -> Result<u128, PriceError> {
    digits.try_fold(0_u128, |value, digit| {
        if !decision::is_ascii_digit(digit) {
            return Err(PriceError::InvalidDecimal);
        }
        let numeric = digit.checked_sub(b'0').ok_or(PriceError::InvalidDecimal)?;
        value
            .checked_mul(10)
            .and_then(|value| value.checked_add(u128::from(numeric)))
            .ok_or(PriceError::Overflow)
    })
}

#[cfg(kani)]
mod kani_proofs {
    use super::{Currency, Money, PriceError, add_money, parse_decimal};

    #[kani::proof]
    fn bounded_money_addition_is_checked() {
        let left: i32 = kani::any();
        let right: i32 = kani::any();
        let currency = match Currency::parse("USD") {
            Ok(currency) => currency,
            Err(_) => return,
        };
        let result = add_money(
            Money::new(i128::from(left), currency),
            Money::new(i128::from(right), currency),
        );
        let expected = match i128::from(left).checked_add(i128::from(right)) {
            Some(sum) => Ok(sum),
            None => Err(PriceError::Overflow),
        };
        assert_eq!(result.map(Money::scaled_units), expected);
        kani::cover!(left == 1 && right == 2, "positive exact addition");
        kani::cover!(left < 0 && right < 0, "negative credits retained");
    }

    #[kani::proof]
    fn maximum_value_plus_one_is_rejected() {
        let currency = match Currency::parse("USD") {
            Ok(currency) => currency,
            Err(_) => return,
        };
        assert_eq!(
            add_money(Money::new(i128::MAX, currency), Money::new(1, currency)),
            Err(PriceError::Overflow),
        );
    }

    #[kani::proof]
    fn decimal_boundary_and_negative_credit_are_exact() {
        assert_eq!(
            parse_decimal("0.1").map(|value| value.scaled_units()),
            Ok(1_000_000_000)
        );
        assert_eq!(
            parse_decimal("0.2").map(|value| value.scaled_units()),
            Ok(2_000_000_000)
        );
        let currency = match Currency::parse("USD") {
            Ok(currency) => currency,
            Err(_) => return,
        };
        assert_eq!(
            add_money(
                Money::new(1_000_000_000, currency),
                Money::new(2_000_000_000, currency),
            ),
            Ok(Money::new(3_000_000_000, currency)),
        );
        assert_eq!(
            parse_decimal("-1.0000000000").map(|value| value.scaled_units()),
            Ok(-10_000_000_000)
        );
        kani::cover!(parse_decimal("0.1").is_ok(), "accepted decimal witness");
        kani::cover!(
            parse_decimal("-1.0000000000").is_ok(),
            "negative credit witness"
        );
        assert_eq!(parse_decimal("0.12345678901"), Err(PriceError::TooPrecise));
    }
}
