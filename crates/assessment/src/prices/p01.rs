use thiserror::Error;

pub const MONEY_SCALE: u32 = 10;
mod decision;

const FRACTION_DIGITS: usize = 10;
pub const MAX_DECIMAL_BYTES: usize = 128;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub struct PriceDate {
    year: u16,
    month: u8,
    day: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Rate {
    amount: Money,
    unit: Unit,
    rate_date: PriceDate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PricedAmount {
    amount: Money,
    rate_date: PriceDate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
    #[error("decimal text exceeds the supported byte limit")]
    DecimalTooLong,
    #[error("decimal value exceeds the supported range")]
    Overflow,
    #[error("currency must contain exactly three uppercase ASCII letters")]
    InvalidCurrency,
    #[error("money values have different currencies")]
    CurrencyMismatch,
    #[error("usage quantity cannot be negative")]
    NegativeQuantity,
    #[error("rate and usage quantity have different units")]
    UnitMismatch,
    #[error("price multiplication cannot be represented exactly at scale 10")]
    InexactAmount,
    #[error("rate date is not a valid Gregorian date")]
    InvalidDate,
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
impl PriceDate {
    pub fn new(year: u16, month: u8, day: u8) -> Result<Self, PriceError> {
        if !decision::date_valid(year, month, day) {
            return Err(PriceError::InvalidDate);
        }
        Ok(Self { year, month, day })
    }

    pub fn parse(value: &str) -> Result<Self, PriceError> {
        if value.len() != 10 {
            return Err(PriceError::InvalidDate);
        }
        let (year, remainder) = value.split_once('-').ok_or(PriceError::InvalidDate)?;
        let (month, day) = remainder.split_once('-').ok_or(PriceError::InvalidDate)?;
        if year.len() != 4 || month.len() != 2 || day.len() != 2 || day.contains('-') {
            return Err(PriceError::InvalidDate);
        }
        let year =
            parse_digits(year.as_bytes().iter().copied()).map_err(|_| PriceError::InvalidDate)?;
        let month =
            parse_digits(month.as_bytes().iter().copied()).map_err(|_| PriceError::InvalidDate)?;
        let day =
            parse_digits(day.as_bytes().iter().copied()).map_err(|_| PriceError::InvalidDate)?;
        Self::new(
            u16::try_from(year).map_err(|_| PriceError::InvalidDate)?,
            u8::try_from(month).map_err(|_| PriceError::InvalidDate)?,
            u8::try_from(day).map_err(|_| PriceError::InvalidDate)?,
        )
    }

    pub const fn year(self) -> u16 {
        self.year
    }

    pub const fn month(self) -> u8 {
        self.month
    }

    pub const fn day(self) -> u8 {
        self.day
    }
}

impl Rate {
    pub const fn new(amount: Money, unit: Unit, rate_date: PriceDate) -> Self {
        Self {
            amount,
            unit,
            rate_date,
        }
    }

    pub const fn amount(self) -> Money {
        self.amount
    }

    pub const fn unit(self) -> Unit {
        self.unit
    }

    pub const fn rate_date(self) -> PriceDate {
        self.rate_date
    }
}

impl PricedAmount {
    pub const fn amount(self) -> Money {
        self.amount
    }

    pub const fn rate_date(self) -> PriceDate {
        self.rate_date
    }
}

pub fn new_money(minor: i128, currency: Currency) -> Result<Money, PriceError> {
    Ok(Money::new(minor, currency))
}

pub fn add_money(left: Money, right: Money) -> Result<Money, PriceError> {
    left.checked_add(right)
}
pub fn price_quantity(rate: Rate, quantity: UsageQuantity) -> Result<PricedAmount, PriceError> {
    use decision::CalculationError;
    let (amount, currency, rate_date) = decision::checked_price_amount(
        rate.amount.scaled_units(),
        quantity.amount.scaled_units(),
        rate.unit == quantity.unit,
        rate.amount.currency(),
        rate.rate_date,
    )
    .map_err(|error| match error {
        CalculationError::UnitMismatch => PriceError::UnitMismatch,
        CalculationError::Overflow => PriceError::Overflow,
        CalculationError::Inexact => PriceError::InexactAmount,
    })?;
    Ok(PricedAmount {
        amount: Money::new(amount, currency),
        rate_date,
    })
}

pub fn parse_decimal(value: &str) -> Result<DecimalScaled, PriceError> {
    if value.len() > MAX_DECIMAL_BYTES {
        return Err(PriceError::DecimalTooLong);
    }
    let (negative, unsigned) = split_sign(value)?;
    let (integral, fractional) = split_decimal(unsigned)?;
    let integral_value = parse_digits(integral.iter().copied())?;
    let fractional_value = parse_fraction(fractional)?;
    let magnitude = decision::checked_decimal_magnitude(integral_value, fractional_value)
        .ok_or(PriceError::Overflow)?;
    decision::signed_decimal(magnitude, negative)
        .map(DecimalScaled::from_scaled)
        .ok_or(PriceError::Overflow)
}

fn split_sign(value: &str) -> Result<(bool, &str), PriceError> {
    match value.as_bytes().first() {
        Some(b'-') => Ok((true, value.get(1..).ok_or(PriceError::InvalidDecimal)?)),
        Some(b'+') => Ok((false, value.get(1..).ok_or(PriceError::InvalidDecimal)?)),
        Some(_) => Ok((false, value)),
        None => Err(PriceError::InvalidDecimal),
    }
}

fn split_decimal(value: &str) -> Result<(&[u8], Option<&[u8]>), PriceError> {
    let (integral, fractional) = match value.split_once('.') {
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
        None => (value.as_bytes(), None),
    };
    if integral.is_empty() {
        return Err(PriceError::InvalidDecimal);
    }
    Ok((integral, fractional))
}

fn parse_fraction(fractional: Option<&[u8]>) -> Result<u128, PriceError> {
    match fractional {
        Some(digits) => {
            if digits.is_empty() {
                return Err(PriceError::InvalidDecimal);
            }
            let unpadded = parse_digits(digits.iter().copied())?;
            decision::pad_fraction(unpadded, digits.len()).ok_or(PriceError::Overflow)
        }
        None => Ok(0),
    }
}

fn parse_digits(mut digits: impl Iterator<Item = u8>) -> Result<u128, PriceError> {
    digits.try_fold(0_u128, |value, digit| {
        if !decision::is_ascii_digit(digit) {
            return Err(PriceError::InvalidDecimal);
        }
        let numeric = digit.checked_sub(b'0').ok_or(PriceError::InvalidDecimal)?;
        decision::checked_decimal_step(value, numeric).ok_or(PriceError::Overflow)
    })
}

#[cfg(kani)]
mod kani_proofs {
    use super::{
        Currency, DecimalScaled, Money, PriceDate, PriceError, Rate, Unit, UsageQuantity,
        MAX_DECIMAL_BYTES, add_money, parse_decimal, price_quantity,
    };

    #[kani::proof]
    #[kani::unwind(16)]
    fn symbolic_signed_amounts_preserve_checked_sum_and_currency() {
        let left: i128 = kani::any();
        let right: i128 = kani::any();
        let same_currency: bool = kani::any();
        let left_currency = Currency::USD;
        let right_currency = if same_currency {
            Currency::USD
        } else {
            Currency::EUR
        };
        let actual = add_money(
            Money::new(left, left_currency),
            Money::new(right, right_currency),
        );
        let expected = if same_currency {
            match left.checked_add(right) {
                Some(sum) => Ok(Money::new(sum, left_currency)),
                None => Err(PriceError::Overflow),
            }
        } else {
            Err(PriceError::CurrencyMismatch)
        };
        assert_eq!(actual, expected);
        kani::cover!(
            same_currency && left == 1_000_000_000 && right == 2_000_000_000,
            "0.1 plus 0.2 in ten-place units"
        );
        kani::cover!(!same_currency, "currency mismatch rejected");
        kani::cover!(
            same_currency && left == i128::MAX && right == 1,
            "positive overflow rejected"
        );
        kani::cover!(
            same_currency && left == i128::MIN && right == -1,
            "negative overflow rejected"
        );
        kani::cover!(
            left >= -1_000_000_000_000_000_000
                && left <= 1_000_000_000_000_000_000
                && right >= -1_000_000_000_000_000_000
                && right <= 1_000_000_000_000_000_000,
            "bounded billing amount domain reachable"
        );
    }

    #[kani::proof]
    fn production_add_money_rejects_adjacent_positive_overflow() {
        assert_eq!(
            add_money(
                Money::new(i128::MAX, Currency::USD),
                Money::new(1, Currency::USD),
            ),
            Err(PriceError::Overflow),
        );
    }

    #[kani::proof]
    fn production_add_money_rejects_adjacent_negative_overflow() {
        assert_eq!(
            add_money(
                Money::new(i128::MIN, Currency::USD),
                Money::new(-1, Currency::USD),
            ),
            Err(PriceError::Overflow),
        );
    }

    #[kani::proof]
    #[kani::unwind(43)]
    fn symbolic_decimal_selector_checks_actual_signed_parser_boundaries() {
        let case: u8 = kani::any();
        let parsed = match case {
            0 => parse_decimal("0.1"),
            1 => parse_decimal("-0.1"),
            2 => parse_decimal("17014118346046923173168730371.5884105727"),
            3 => parse_decimal("-17014118346046923173168730371.5884105728"),
            4 => parse_decimal("17014118346046923173168730371.5884105728"),
            5 => parse_decimal("-17014118346046923173168730371.5884105729"),
            _ => parse_decimal("-"),
        };
        let expected = match case {
            0 => Ok(1_000_000_000),
            1 => Ok(-1_000_000_000),
            2 => Ok(i128::MAX),
            3 => Ok(i128::MIN),
            4 | 5 => Err(PriceError::Overflow),
            _ => Err(PriceError::InvalidDecimal),
        };
        assert_eq!(parsed.map(DecimalScaled::scaled_units), expected);
        kani::cover!(case == 1, "negative decimal is parsed");
        kani::cover!(case == 2, "positive i128 edge is parsed");
        kani::cover!(case == 3, "negative i128 edge is parsed");
        kani::cover!(case == 4, "positive adjacent signed overflow is rejected");
        kani::cover!(case == 5, "negative adjacent signed overflow is rejected");
    }

    #[kani::proof]
    fn production_pricing_matches_small_integer_oracle() {
        let rate_units: i32 = kani::any();
        let quantity_units: i16 = kani::any();
        kani::assume(quantity_units >= 0);
        let date = match PriceDate::new(2026, 1, 31) {
            Ok(value) => value,
            Err(error) => panic!("fixed valid date was rejected: {error:?}"),
        };
        let rate = Rate::new(
            Money::new(i128::from(rate_units), Currency::USD),
            Unit::Hours,
            date,
        );
        let quantity = match UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::from_scaled(i128::from(quantity_units)),
        ) {
            Ok(value) => value,
            Err(error) => panic!("nonnegative quantity was rejected: {error:?}"),
        };
        let product = i128::from(rate_units) * i128::from(quantity_units);
        let expected = if product % 10_000_000_000 != 0 {
            Err(PriceError::InexactAmount)
        } else {
            Ok((Money::new(product / 10_000_000_000, Currency::USD), date))
        };
        assert_eq!(
            price_quantity(rate, quantity).map(|priced| (priced.amount(), priced.rate_date())),
            expected
        );
        kani::cover!(
            rate_units == -10_000_000 && quantity_units == 1000,
            "negative credit priced"
        );
        kani::cover!(
            rate_units == 1 && quantity_units == 1,
            "inexact result rejected"
        );
    }

    #[kani::proof]
    fn production_pricing_rejects_real_rescaled_overflow() {
        let date = match PriceDate::new(2026, 1, 31) {
            Ok(value) => value,
            Err(error) => panic!("fixed valid date was rejected: {error:?}"),
        };
        let rate = Rate::new(Money::new(i128::MAX, Currency::USD), Unit::Hours, date);
        let quantity = match UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::from_scaled(20_000_000_000),
        ) {
            Ok(value) => value,
            Err(error) => panic!("fixed nonnegative quantity was rejected: {error:?}"),
        };
        assert_eq!(price_quantity(rate, quantity), Err(PriceError::Overflow));
        let one = match UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::from_scaled(10_000_000_000),
        ) {
            Ok(value) => value,
            Err(error) => panic!("fixed unit quantity was rejected: {error:?}"),
        };
        assert_eq!(
            price_quantity(rate, one).map(|priced| priced.amount()),
            Ok(Money::new(i128::MAX, Currency::USD)),
        );
    }

    #[kani::proof]
    fn production_pricing_matches_bounded_wide_integer_oracle() {
        let rate: i64 = kani::any();
        let quantity: i64 = kani::any();
        let rate_wide = i128::from(rate);
        let quantity_wide = i128::from(quantity);
        let expected = match rate_wide.checked_mul(quantity_wide) {
            None => Err(super::decision::CalculationError::Overflow),
            Some(product) if product % 10_000_000_000 != 0 => {
                Err(super::decision::CalculationError::Inexact)
            }
            Some(product) => Ok((product / 10_000_000_000, 37u8, 1999u16)),
        };
        assert_eq!(
            super::decision::checked_price_amount(rate_wide, quantity_wide, true, 37u8, 1999u16),
            expected
        );
        kani::cover!(rate == 0 && quantity == 0, "zero inputs reached");
        kani::cover!(rate == -10 && quantity == 1_000_000_000, "negative credit accepted");
        kani::cover!(rate == 1 && quantity == 1, "inexact result rejected");
    }

    #[kani::proof]
    fn production_pricing_preserves_full_signed_range_at_one_unit() {
        let rate_units: i128 = kani::any();
        let date = match PriceDate::new(2026, 1, 31) {
            Ok(value) => value,
            Err(error) => panic!("fixed valid date was rejected: {error:?}"),
        };
        let rate = Rate::new(Money::new(rate_units, Currency::USD), Unit::Hours, date);
        let quantity = match UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::from_scaled(10_000_000_000),
        ) {
            Ok(value) => value,
            Err(error) => panic!("fixed nonnegative quantity was rejected: {error:?}"),
        };
        assert_eq!(
            price_quantity(rate, quantity).map(|priced| (priced.amount(), priced.rate_date())),
            Ok((Money::new(rate_units, Currency::USD), date))
        );
        kani::cover!(rate_units == i128::MAX, "maximum signed rate preserved");
        kani::cover!(rate_units == i128::MIN, "minimum signed rate preserved");
    }

    #[kani::proof]
    fn production_pricing_rejects_positive_rescaled_overflow() {
        let date = match PriceDate::new(2026, 1, 31) {
            Ok(value) => value,
            Err(error) => panic!("fixed valid date was rejected: {error:?}"),
        };
        let rate = Rate::new(Money::new(i128::MAX, Currency::USD), Unit::Hours, date);
        let one = match UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::from_scaled(10_000_000_000),
        ) {
            Ok(value) => value,
            Err(error) => panic!("fixed unit quantity was rejected: {error:?}"),
        };
        assert_eq!(
            price_quantity(rate, one).map(|priced| priced.amount()),
            Ok(Money::new(i128::MAX, Currency::USD)),
        );
        let quantity = match UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::from_scaled(20_000_000_000),
        ) {
            Ok(value) => value,
            Err(error) => panic!("fixed nonnegative quantity was rejected: {error:?}"),
        };
        assert_eq!(price_quantity(rate, quantity), Err(PriceError::Overflow));
    }

    #[kani::proof]
    fn production_pricing_rejects_negative_rescaled_overflow() {
        let date = match PriceDate::new(2026, 1, 31) {
            Ok(value) => value,
            Err(error) => panic!("fixed valid date was rejected: {error:?}"),
        };
        let rate = Rate::new(Money::new(i128::MIN, Currency::USD), Unit::Hours, date);
        let quantity = match UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::from_scaled(20_000_000_000),
        ) {
            Ok(value) => value,
            Err(error) => panic!("fixed nonnegative quantity was rejected: {error:?}"),
        };
        assert_eq!(price_quantity(rate, quantity), Err(PriceError::Overflow));
    }

    #[kani::proof]
    fn production_pricing_accepts_minimum_rate_at_one_unit() {
        let date = match PriceDate::new(2026, 1, 31) {
            Ok(value) => value,
            Err(error) => panic!("fixed valid date was rejected: {error:?}"),
        };
        let rate = Rate::new(Money::new(i128::MIN, Currency::USD), Unit::Hours, date);
        let one = match UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::from_scaled(10_000_000_000),
        ) {
            Ok(value) => value,
            Err(error) => panic!("fixed unit quantity was rejected: {error:?}"),
        };
        assert_eq!(
            price_quantity(rate, one).map(|priced| priced.amount()),
            Ok(Money::new(i128::MIN, Currency::USD)),
        );
    }

    #[kani::proof]
    fn production_pricing_rescales_symbolic_signed_rates_exactly_at_half_unit() {
        let rate_units: i128 = kani::any();
        let date = match PriceDate::new(2026, 1, 31) {
            Ok(value) => value,
            Err(error) => panic!("fixed valid date was rejected: {error:?}"),
        };
        let rate = Rate::new(Money::new(rate_units, Currency::USD), Unit::Hours, date);
        let quantity = match UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::from_scaled(5_000_000_000),
        ) {
            Ok(value) => value,
            Err(error) => panic!("fixed nonnegative quantity was rejected: {error:?}"),
        };
        let expected = if rate_units % 2 == 0 {
            rate_units.checked_div(2).map(|amount| (Money::new(amount, Currency::USD), date))
        } else {
            None
        };
        assert_eq!(
            price_quantity(rate, quantity)
                .map(|priced| (priced.amount(), priced.rate_date())),
            expected.ok_or(PriceError::InexactAmount),
        );
        kani::cover!(rate_units == i128::MIN, "minimum rate rescales exactly");
        kani::cover!(rate_units == i128::MAX - 1, "largest even rate rescales");
        kani::cover!(rate_units == i128::MAX, "odd rate remains inexact");
    }

    #[kani::proof]
    #[kani::unwind(140)]
    fn decimal_parser_accepts_limit_and_rejects_one_byte_over() {
        let at_limit = [b'0'; MAX_DECIMAL_BYTES];
        let at_limit = match core::str::from_utf8(&at_limit) {
            Ok(value) => value,
            Err(error) => panic!("ASCII fixture was not UTF-8: {error:?}"),
        };
        assert_eq!(
            parse_decimal(at_limit).map(DecimalScaled::scaled_units),
            Ok(0)
        );
        let over_limit = [b'0'; MAX_DECIMAL_BYTES + 1];
        let over_limit = match core::str::from_utf8(&over_limit) {
            Ok(value) => value,
            Err(error) => panic!("ASCII fixture was not UTF-8: {error:?}"),
        };
        assert_eq!(parse_decimal(over_limit), Err(PriceError::DecimalTooLong));
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn symbolic_decimal_cases_preserve_exactness_and_rejection() {
        let case: u8 = kani::any();
        if case == 0 {
            assert_eq!(
                parse_decimal("0.1").map(|amount| amount.scaled_units()),
                Ok(1_000_000_000)
            );
        } else if case == 1 {
            assert_eq!(
                parse_decimal("-1.0000000000").map(|amount| amount.scaled_units()),
                Ok(-10_000_000_000)
            );
        } else if case == 2 {
            assert_eq!(parse_decimal("0.12345678901"), Err(PriceError::TooPrecise));
        } else {
            assert_eq!(parse_decimal("1.2.3"), Err(PriceError::InvalidDecimal));
        }
        kani::cover!(case == 0, "exact decimal accepted");
        kani::cover!(case == 1, "negative credit retained");
        kani::cover!(case == 2, "overprecision rejected");
        kani::cover!(case == 3, "malformed decimal rejected");
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn symbolic_calendar_date_matches_validated_date_constructor() {
        let year: u16 = kani::any();
        let month: u8 = kani::any();
        let day: u8 = kani::any();
        let valid = super::decision::date_valid(year, month, day);
        assert_eq!(PriceDate::new(year, month, day).is_ok(), valid);
        kani::cover!(valid, "valid Gregorian date");
        kani::cover!(
            !valid && month == 2 && day == 29,
            "invalid leap day rejected"
        );
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn symbolic_rate_pricing_preserves_units_and_exact_scale() {
        let rate_units: i64 = kani::any();
        let quantity_units: i64 = kani::any();
        let same_unit: bool = kani::any();
        let date = match PriceDate::new(2026, 1, 1) {
            Ok(date) => date,
            Err(error) => panic!("fixed valid date was rejected: {error:?}"),
        };
        let rate = Rate::new(
            Money::new(i128::from(rate_units), Currency::USD),
            Unit::Hours,
            date,
        );
        let quantity_unit = if same_unit { Unit::Hours } else { Unit::Bytes };
        let quantity = UsageQuantity::new(
            quantity_unit,
            DecimalScaled::from_scaled(i128::from(quantity_units)),
        );
        if quantity_units < 0 {
            assert_eq!(quantity, Err(PriceError::NegativeQuantity));
            return;
        }
        let quantity = match quantity {
            Ok(value) => value,
            Err(error) => panic!("nonnegative quantity was rejected: {error:?}"),
        };
        let expected = if !same_unit {
            Err(PriceError::UnitMismatch)
        } else {
            match i128::from(rate_units).checked_mul(i128::from(quantity_units)) {
                None => Err(PriceError::Overflow),
                Some(product) if product % 10_000_000_000 != 0 => Err(PriceError::InexactAmount),
                Some(product) => Ok((Money::new(product / 10_000_000_000, Currency::USD), date)),
            }
        };
        assert_eq!(
            price_quantity(rate, quantity).map(|priced| (priced.amount(), priced.rate_date())),
            expected,
        );
        kani::cover!(
            same_unit && rate_units == 1_000_000_000 && quantity_units == 30_000_000_000,
            "exact scale-ten price"
        );
        kani::cover!(!same_unit && quantity_units >= 0, "unit mismatch rejected");
        kani::cover!(
            same_unit && quantity_units >= 0 && rate_units == 1 && quantity_units == 1,
            "inexact product rejected"
        );
    }
}
