use thiserror::Error;
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

pub const MONEY_SCALE: u32 = 10;
pub(crate) mod decision;
pub mod tiers;
use decision::decimal::{DecimalError, parse_digits, parse_units};

#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_DECIMAL_BYTES: usize = 128;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Currency([u8; 3]);

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct DecimalScaled(i128);

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Money {
    minor: i128,
    currency: Currency,
}

mod date;
pub use date::PriceDate;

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
    unit: Unit,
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
    MonthlyIOPS,
    Throughput,
    MonthlyThroughput,
    FixedFee,
    Bytes,
    VcpuHours,
}

pub(crate) fn indexed_unit(unit: &str) -> Option<Unit> {
    match unit {
        "Hrs" | "Hours" | "hours" => Some(Unit::Hours),
        "GB-Mo" => Some(Unit::GBMonth),
        "Requests" => Some(Unit::Requests),
        "Concurrency" => Some(Unit::ProvisionedConcurrency),
        "Cache" => Some(Unit::CacheUnits),
        "Inference" => Some(Unit::InferenceUnits),
        "DatabaseThroughput" => Some(Unit::DatabaseThroughputUnits),
        "IOPS" => Some(Unit::IOPS),
        "IOPS-Mo" => Some(Unit::MonthlyIOPS),
        "Throughput" => Some(Unit::Throughput),
        "MBps-Mo" => Some(Unit::MonthlyThroughput),
        "Bytes" => Some(Unit::Bytes),
        "vCPU-hour" => Some(Unit::VcpuHours),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct UsageQuantity {
    unit: Unit,
    amount: DecimalScaled,
}

#[cfg_attr(inventory_verus, verus_verify)]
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
    #[error("each individual charge, including each tier, must be exact at scale 10")]
    InexactAmount,
    #[error("rate date is not a valid Gregorian date")]
    InvalidDate,
    #[error("price tiers must be contiguous, increasing and cover all usage")]
    InvalidTiers,
    #[error("price tiers have different rate dates")]
    RateDateMismatch,
}

#[cfg(inventory_verus)]
verus! {
    impl Currency {
        pub closed spec fn code_view(&self) -> Seq<u8> {
            self.0@
        }

        pub open spec fn valid_text(value: &str) -> bool {
            let bytes = value.spec_bytes();
            bytes.len() == 3 && 65 <= bytes[0] <= 90
                && 65 <= bytes[1] <= 90 && 65 <= bytes[2] <= 90
        }

        pub(crate) closed spec fn parsed_text(value: &str) -> Result<Self, PriceError> {
            let bytes = value.spec_bytes();
            if Self::valid_text(value) {
                Ok(Self([bytes[0], bytes[1], bytes[2]]))
            } else {
                Err(PriceError::InvalidCurrency)
            }
        }

        #[cfg_attr(inventory_verus, verus_verify)]
        #[cfg_attr(inventory_verus, verifier::when_used_as_spec(parsed_text))]
        pub fn parse(value: &str) -> Result<Self, PriceError> {
            let bytes = value.as_bytes();
            match bytes {
                &[first @ b'A'..=b'Z', second @ b'A'..=b'Z', third @ b'A'..=b'Z'] => {
                    Ok(Self([first, second, third]))
                }
                _ => Err(PriceError::InvalidCurrency),
            }
        }
    }

    impl DecimalScaled {
        pub closed spec fn units(self) -> i128 {
            self.0
        }

        pub(crate) proof fn from_scaled_projections(value: i128)
            ensures from_scaled(value).units() == value,
        {
            reveal(Self::units);
        }
    }

    pub(crate) closed spec fn decimal_result(value: &str) -> Result<DecimalScaled, PriceError> {
        if value.len() > MAX_DECIMAL_BYTES {
            Err(PriceError::DecimalTooLong)
        } else {
            match decision::decimal::units_result(value.spec_bytes()) {
                Ok(units) => Ok(DecimalScaled(units)),
                Err(error) => Err(decimal_error(error)),
            }
        }
    }

    pub(crate) open spec fn valid_decimal_text(value: &str) -> bool {
        value.len() <= MAX_DECIMAL_BYTES && decision::decimal::valid(value.spec_bytes())
    }

    spec fn decimal_error(error: DecimalError) -> PriceError {
        match error {
            DecimalError::Invalid => PriceError::InvalidDecimal,
            DecimalError::TooPrecise => PriceError::TooPrecise,
            DecimalError::Overflow => PriceError::Overflow,
        }
    }
}

impl Currency {
    #[cfg_attr(inventory_verus, verus_verify)]
    pub fn parse(value: &str) -> Result<Self, PriceError> {
        let bytes = value.as_bytes();
        match bytes {
            &[
                first @ b'A'..=b'Z',
                second @ b'A'..=b'Z',
                third @ b'A'..=b'Z',
            ] => Ok(Self([first, second, third])),
            _ => Err(PriceError::InvalidCurrency),
        }
    }

    pub const USD: Self = Self(*b"USD");
    pub const EUR: Self = Self(*b"EUR");

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(code => ensures code@ == self.code_view()))]
    pub const fn code(self) -> [u8; 3] {
        self.0
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (self == other),))]
    pub(super) fn same_code(self, other: Self) -> bool {
        let equal = self.0[0] == other.0[0] && self.0[1] == other.0[1] && self.0[2] == other.0[2];
        #[cfg(inventory_verus)]
        proof! {
            if equal {
                assert(self.0@ =~= other.0@) by {
                    assert forall|i: int| 0 <= i < 3 implies self.0@[i] == other.0@[i] by {
                        assert(i == 0 || i == 1 || i == 2);
                    }
                }
                assert(self.0 == other.0);
            }
        }
        equal
    }
}

impl DecimalScaled {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result.0 == value,))]
    pub const fn from_scaled(value: i128) -> Self {
        Self(value)
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.units(),))]
    pub const fn scaled_units(self) -> i128 {
        self.0
    }

    pub fn parse(value: &str) -> Result<Self, PriceError> {
        parse_decimal(value)
    }
}

pub(crate) fn decimal_units(value: &str) -> Result<i128, PriceError> {
    DecimalScaled::parse(value).map(DecimalScaled::scaled_units)
}

#[cfg(inventory_verus)]
verus! {
    impl Money {
        pub closed spec fn from_parts(minor: i128, currency: Currency) -> Self {
            Self { minor, currency }
        }

        pub closed spec fn units(self) -> i128 {
            self.minor
        }

        pub closed spec fn denomination(self) -> Currency {
            self.currency
        }

        pub(crate) proof fn from_parts_projections(minor: i128, currency: Currency)
            ensures Self::from_parts(minor, currency).units() == minor,
                Self::from_parts(minor, currency).denomination() == currency,
        {
            reveal(Self::from_parts);
            reveal(Self::units);
            reveal(Self::denomination);
        }
    }
}

impl Money {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == Self::from_parts(minor, currency),))]
    pub const fn new(minor: i128, currency: Currency) -> Self {
        Self { minor, currency }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.minor,))]
    pub const fn scaled_units(self) -> i128 {
        self.minor
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.denomination(),))]
    pub const fn currency(self) -> Currency {
        self.currency
    }

    pub fn checked_add(self, other: Self) -> Result<Self, PriceError> {
        if self.currency != other.currency {
            return Err(PriceError::CurrencyMismatch);
        }
        decision::checked_sum(self.minor, other.minor, PriceError::Overflow)
            .map(|minor| Self::new(minor, self.currency))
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
        let number =
            |s: &str| parse_digits(s.as_bytes(), 0, s.len()).map_err(|_| PriceError::InvalidDate);
        let year = number(year)?;
        let month = number(month)?;
        let day = number(day)?;
        Self::new(
            u16::try_from(year).map_err(|_| PriceError::InvalidDate)?,
            u8::try_from(month).map_err(|_| PriceError::InvalidDate)?,
            u8::try_from(day).map_err(|_| PriceError::InvalidDate)?,
        )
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
    pub const fn unit(self) -> Unit {
        self.unit
    }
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
        unit: rate.unit,
        rate_date,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == decimal_result(value),
    valid_decimal_text(value) ==> result.is_ok(),
    result.is_ok() ==> decision::decimal::exact(value.spec_bytes(), result->Ok_0.units()),
))]
pub fn parse_decimal(value: &str) -> Result<DecimalScaled, PriceError> {
    if value.len() > MAX_DECIMAL_BYTES {
        return Err(PriceError::DecimalTooLong);
    }
    match parse_units(value.as_bytes()) {
        Ok(units) => Ok(DecimalScaled(units)),
        Err(error) => Err(price_decimal_error(error)),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == decimal_error(error),))]
fn price_decimal_error(error: DecimalError) -> PriceError {
    match error {
        DecimalError::Invalid => PriceError::InvalidDecimal,
        DecimalError::TooPrecise => PriceError::TooPrecise,
        DecimalError::Overflow => PriceError::Overflow,
    }
}

impl From<DecimalError> for PriceError {
    fn from(error: DecimalError) -> Self {
        price_decimal_error(error)
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::tiers::{RateTier, price_tiers};
    use super::{
        Currency, DecimalScaled, MAX_DECIMAL_BYTES, Money, PriceDate, PriceError, Rate, Unit,
        UsageQuantity, add_money, parse_decimal, price_quantity,
    };
    use std::num::NonZeroU64;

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
            6 => parse_decimal("-0.0000000001"),
            7 => parse_decimal("0"),
            8 => parse_decimal("-0.00000000001"),
            _ => parse_decimal("-"),
        };
        let expected = match case {
            0 => Ok(1_000_000_000),
            1 => Ok(-1_000_000_000),
            2 => Ok(i128::MAX),
            3 => Ok(i128::MIN),
            4 | 5 => Err(PriceError::Overflow),
            6 => Ok(-1),
            7 => Ok(0),
            8 => Err(PriceError::TooPrecise),
            _ => Err(PriceError::InvalidDecimal),
        };
        assert_eq!(parsed.map(DecimalScaled::scaled_units), expected);
        kani::cover!(case == 1, "negative decimal is parsed");
        kani::cover!(case == 2, "positive i128 edge is parsed");
        kani::cover!(case == 3, "negative i128 edge is parsed");
        kani::cover!(case == 4, "positive adjacent signed overflow is rejected");
        kani::cover!(case == 5, "negative adjacent signed overflow is rejected");
        kani::cover!(case == 6 && parsed.is_ok(), "one-tick credit retained");
        kani::cover!(case == 7 && parsed.is_ok(), "zero accepted");
        kani::cover!(case == 8 && parsed.is_err(), "sub-tick credit rejected");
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
        let quantity =
            match UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(20_000_000_000)) {
                Ok(value) => value,
                Err(error) => panic!("fixed nonnegative quantity was rejected: {error:?}"),
            };
        assert_eq!(price_quantity(rate, quantity), Err(PriceError::Overflow));
        let one = match UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(10_000_000_000))
        {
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
        kani::cover!(
            rate == -10 && quantity == 1_000_000_000,
            "negative credit accepted"
        );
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
        let quantity =
            match UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(10_000_000_000)) {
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
        let one = match UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(10_000_000_000))
        {
            Ok(value) => value,
            Err(error) => panic!("fixed unit quantity was rejected: {error:?}"),
        };
        assert_eq!(
            price_quantity(rate, one).map(|priced| priced.amount()),
            Ok(Money::new(i128::MAX, Currency::USD)),
        );
        let quantity =
            match UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(20_000_000_000)) {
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
        let quantity =
            match UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(20_000_000_000)) {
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
        let one = match UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(10_000_000_000))
        {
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
        let quantity =
            match UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(5_000_000_000)) {
                Ok(value) => value,
                Err(error) => panic!("fixed nonnegative quantity was rejected: {error:?}"),
            };
        let expected = if rate_units % 2 == 0 {
            rate_units
                .checked_div(2)
                .map(|amount| (Money::new(amount, Currency::USD), date))
        } else {
            None
        };
        assert_eq!(
            price_quantity(rate, quantity).map(|priced| (priced.amount(), priced.rate_date())),
            expected.ok_or(PriceError::InexactAmount),
        );
        kani::cover!(rate_units == i128::MIN, "minimum rate rescales exactly");
        kani::cover!(rate_units == -2, "negative even credit rescales exactly");
        kani::cover!(rate_units == -1, "negative odd credit remains inexact");
        kani::cover!(rate_units == i128::MAX - 1, "largest even rate rescales");
        kani::cover!(rate_units == i128::MAX, "odd rate remains inexact");
    }

    #[kani::proof]
    fn production_usage_quantity_rejects_every_negative_scaled_credit() {
        let amount: i128 = kani::any();
        let quantity = UsageQuantity::new(Unit::Requests, DecimalScaled::from_scaled(amount));
        if amount < 0 {
            assert_eq!(quantity, Err(PriceError::NegativeQuantity));
        } else {
            let quantity = match quantity {
                Ok(quantity) => quantity,
                Err(error) => panic!("nonnegative quantity was rejected: {error:?}"),
            };
            assert_eq!(quantity.unit(), Unit::Requests);
            assert_eq!(quantity.amount().scaled_units(), amount);
        }
        kani::cover!(amount == i128::MIN, "minimum signed quantity is rejected");
        kani::cover!(amount == -1, "adjacent negative quantity is rejected");
        kani::cover!(amount == 0, "zero quantity is accepted");
        kani::cover!(
            amount == i128::MAX,
            "maximum nonnegative quantity is accepted"
        );
    }

    fn unit_for_symbolic_index(index: u8) -> Unit {
        match index {
            0 => Unit::Hours,
            1 => Unit::GBMonth,
            2 => Unit::Requests,
            3 => Unit::ProvisionedConcurrency,
            4 => Unit::CacheUnits,
            5 => Unit::InferenceUnits,
            6 => Unit::DatabaseThroughputUnits,
            7 => Unit::IOPS,
            8 => Unit::MonthlyIOPS,
            9 => Unit::Throughput,
            10 => Unit::MonthlyThroughput,
            11 => Unit::FixedFee,
            _ => Unit::Bytes,
        }
    }

    #[kani::proof]
    fn production_pricing_preserves_signed_credit_across_units_and_dates() {
        let rate_units: i128 = kani::any();
        let rate_unit_index: u8 = kani::any();
        let quantity_unit_index: u8 = kani::any();
        let leap_date: bool = kani::any();
        let rate_unit = unit_for_symbolic_index(rate_unit_index);
        let quantity_unit = unit_for_symbolic_index(quantity_unit_index);
        let date = if leap_date {
            match PriceDate::new(2024, 2, 29) {
                Ok(date) => date,
                Err(error) => panic!("fixed leap date was rejected: {error:?}"),
            }
        } else {
            match PriceDate::new(2026, 1, 1) {
                Ok(date) => date,
                Err(error) => panic!("fixed valid date was rejected: {error:?}"),
            }
        };
        let rate = Rate::new(Money::new(rate_units, Currency::USD), rate_unit, date);
        let quantity =
            match UsageQuantity::new(quantity_unit, DecimalScaled::from_scaled(5_000_000_000)) {
                Ok(quantity) => quantity,
                Err(error) => panic!("fixed nonnegative quantity was rejected: {error:?}"),
            };
        let expected = if rate_unit != quantity_unit {
            Err(PriceError::UnitMismatch)
        } else if rate_units % 2 != 0 {
            Err(PriceError::InexactAmount)
        } else {
            rate_units
                .checked_div(2)
                .map(|amount| (Money::new(amount, Currency::USD), rate_unit, date))
                .ok_or(PriceError::Overflow)
        };
        let actual = price_quantity(rate, quantity)
            .map(|priced| (priced.amount(), priced.unit(), priced.rate_date()));
        assert_eq!(actual, expected);
        kani::cover!(actual == Ok((Money::new(-1, Currency::USD), Unit::Requests, date)));
        kani::cover!(
            rate_unit_index == 7 && quantity_unit_index == 2,
            "distinct usage dimensions are rejected"
        );
        kani::cover!(
            rate_unit_index == 2 && quantity_unit_index == 2 && leap_date,
            "matching unit preserves leap-day rate date"
        );
        kani::cover!(
            rate_unit_index == 2 && quantity_unit_index == 2 && !leap_date,
            "matching unit preserves ordinary rate date"
        );
        kani::cover!(
            rate_units == i128::MIN,
            "minimum negative credit is exercised"
        );
        kani::cover!(
            rate_units == -2,
            "negative exact half-unit credit is exercised"
        );
        kani::cover!(
            rate_units == -1,
            "negative inexact half-unit credit is exercised"
        );
        kani::cover!(rate_units == 0, "zero rate is exercised");
        kani::cover!(
            rate_units == i128::MAX,
            "maximum positive rate is exercised"
        );
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn production_tier_pricing_preserves_negative_credit_across_denominators() {
        let case: u8 = kani::any();
        let (denominator, rate_units, usage_units, expected_amount) = match case {
            0 => (1, -1, 1, Ok(-1)),
            1 => (2, -1, 1, Err(PriceError::InexactAmount)),
            2 => (3, -1, 3, Ok(-1)),
            3 => (3, -3, 1, Ok(-1)),
            4 => (3, -1, 1, Err(PriceError::InexactAmount)),
            5 => (u64::MAX, -1, u64::MAX, Ok(-1)),
            _ => (1, -1, 1, Ok(-1)),
        };
        let date = match PriceDate::new(2024, 2, 29) {
            Ok(date) => date,
            Err(error) => panic!("fixed leap date was rejected: {error:?}"),
        };
        let per = match NonZeroU64::new(denominator) {
            Some(per) => per,
            None => panic!("fixed nonzero tier denominator was rejected"),
        };
        let tier = match RateTier::new(
            Rate::new(Money::new(rate_units, Currency::USD), Unit::Requests, date),
            0,
            None,
            per,
        ) {
            Ok(tier) => tier,
            Err(error) => panic!("fixed valid tier was rejected: {error:?}"),
        };
        let scaled_usage = match i128::from(usage_units).checked_mul(10_000_000_000) {
            Some(usage) => usage,
            None => panic!("fixed tier usage exceeded the scaled range"),
        };
        let quantity =
            match UsageQuantity::new(Unit::Requests, DecimalScaled::from_scaled(scaled_usage)) {
                Ok(quantity) => quantity,
                Err(error) => panic!("fixed nonnegative tier usage was rejected: {error:?}"),
            };
        let tiers = [tier];
        let expected = expected_amount.map(|amount| (Money::new(amount, Currency::USD), date, 1));
        let actual = price_tiers(&tiers, quantity)
            .map(|charge| (charge.amount(), charge.rate_date(), charge.tiers().len()));
        assert_eq!(actual, expected);
        kani::cover!(case == 0, "unit denominator preserves one negative tick");
        kani::cover!(case == 1, "two-unit denominator rejects fractional tick");
        kani::cover!(case == 2, "usage cancels a three-unit denominator");
        kani::cover!(case == 3, "rate cancels a three-unit denominator");
        kani::cover!(case == 4, "uncancelled three-unit denominator is inexact");
        kani::cover!(case == 5, "maximum tier denominator cancels exactly");
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn fractional_tier_boundary_checks_each_quote_before_combining() {
        let split_tick: bool = kani::any();
        let result = fractional_schedule(split_tick);
        let exact = Money::new(1, Currency::EUR);
        if split_tick {
            assert_eq!(result, Err(PriceError::InexactAmount));
        } else {
            assert_eq!(result, Ok(exact));
        }
        kani::cover!(split_tick && result == Err(PriceError::InexactAmount));
        kani::cover!(!split_tick && result == Ok(exact));
    }

    fn fractional_schedule(split_tick: bool) -> Result<Money, PriceError> {
        let date = PriceDate::new(2026, 1, 31)?;
        let quote = |ticks| Rate::new(Money::new(ticks, Currency::EUR), Unit::Requests, date);
        let (first, per, second, usage) = if split_tick {
            (1, 2, 1, 20_000_000_000)
        } else {
            (9, 3, -8, 15_000_000_000)
        };
        let denominator = |n| NonZeroU64::new(n).ok_or(PriceError::InvalidTiers);
        let schedule = [
            RateTier::new(quote(first), 0, Some(1), denominator(per)?)?,
            RateTier::new(quote(second), 1, None, denominator(2)?)?,
        ];
        let quantity = UsageQuantity::new(Unit::Requests, DecimalScaled::from_scaled(usage))?;
        price_tiers(&schedule, quantity).map(|charge| charge.amount())
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn production_tier_pricing_rejects_cross_unit_and_date_tiers() {
        let mismatch: u8 = kani::any();
        let first_date = match PriceDate::new(2026, 1, 1) {
            Ok(date) => date,
            Err(error) => panic!("fixed valid date was rejected: {error:?}"),
        };
        let other_date = match PriceDate::new(2024, 2, 29) {
            Ok(date) => date,
            Err(error) => panic!("fixed leap date was rejected: {error:?}"),
        };
        let second_unit = if mismatch == 1 {
            Unit::Hours
        } else {
            Unit::Bytes
        };
        let second_date = if mismatch == 0 {
            first_date
        } else {
            other_date
        };
        let per = match NonZeroU64::new(1) {
            Some(per) => per,
            None => panic!("fixed nonzero tier denominator was rejected"),
        };
        let first = match RateTier::new(
            Rate::new(Money::new(-1, Currency::USD), Unit::Hours, first_date),
            0,
            Some(1),
            per,
        ) {
            Ok(tier) => tier,
            Err(error) => panic!("fixed valid first tier was rejected: {error:?}"),
        };
        let second = match RateTier::new(
            Rate::new(Money::new(-1, Currency::USD), second_unit, second_date),
            1,
            None,
            per,
        ) {
            Ok(tier) => tier,
            Err(error) => panic!("fixed valid second tier was rejected: {error:?}"),
        };
        let quantity =
            match UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(10_000_000_000)) {
                Ok(quantity) => quantity,
                Err(error) => panic!("fixed nonnegative tier usage was rejected: {error:?}"),
            };
        let expected = if mismatch == 1 {
            PriceError::RateDateMismatch
        } else {
            PriceError::UnitMismatch
        };
        assert_eq!(price_tiers(&[first, second], quantity), Err(expected),);
        kani::cover!(mismatch == 0, "cross-unit tier rejected");
        kani::cover!(mismatch == 1, "cross-date tier rejected");
        kani::cover!(mismatch == 2, "unit mismatch precedes date mismatch");
    }

    #[kani::proof]
    #[kani::unwind(140)]
    fn decimal_parser_accepts_limit_and_rejects_one_byte_over() {
        const LIMIT: &str = concat!(
            "0000000000000000000000000000000000000000000000000000000000000000",
            "0000000000000000000000000000000000000000000000000000000000000000",
        );
        const OVER: &str = concat!(
            "0000000000000000000000000000000000000000000000000000000000000000",
            "00000000000000000000000000000000000000000000000000000000000000000",
        );
        assert_eq!(LIMIT.len(), MAX_DECIMAL_BYTES);
        assert_eq!(OVER.len(), MAX_DECIMAL_BYTES + 1);
        assert_eq!(parse_decimal(LIMIT).map(DecimalScaled::scaled_units), Ok(0));
        assert_eq!(parse_decimal(OVER), Err(PriceError::DecimalTooLong));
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
