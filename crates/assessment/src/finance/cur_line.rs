use crate::prices::p01::{Currency, Money, PriceError};
use thiserror::Error;

mod decision;

pub const MAX_AMOUNT_BYTES: usize = 128;
pub const MAX_IDENTITY_BYTES: usize = 4096;

pub use decision::RawCurLine;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CurLine<'a>(decision::Row<'a, BillingPeriod<'a>, Currency>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct BillingPeriod<'a> {
    raw: &'a str,
    year: u16,
    month: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CurField {
    PayerAccount,
    UsageAccount,
    Region,
    Service,
    Usage,
    Period,
    Amount,
    ResourceId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum CurParseError {
    #[error("required CUR field is absent: {0:?}")]
    MissingField(CurField),
    #[error("required CUR field is empty: {0:?}")]
    EmptyField(CurField),
    #[error("CUR field exceeds its byte limit: {0:?}")]
    FieldTooLong(CurField),
    #[error("currency code is invalid")]
    InvalidCurrency,
    #[error("billing period must be a valid YYYY-MM month")]
    InvalidPeriod,
    #[error(transparent)]
    InvalidAmount(#[from] PriceError),
}

impl<'a> CurLine<'a> {
    pub const fn payer_account(&self) -> &'a str {
        self.0.payer_account
    }

    pub const fn usage_account(&self) -> &'a str {
        self.0.usage_account
    }

    pub const fn region(&self) -> &'a str {
        self.0.region
    }

    pub const fn service(&self) -> &'a str {
        self.0.service
    }

    pub const fn usage(&self) -> &'a str {
        self.0.usage
    }

    pub const fn period(&self) -> &'a str {
        self.0.period.raw
    }

    pub const fn billing_period(&self) -> BillingPeriod<'a> {
        self.0.period
    }

    pub const fn amount(&self) -> Money {
        Money::new(self.0.units, self.0.currency)
    }

    pub const fn resource_id(&self) -> Option<&'a str> {
        self.0.resource_id
    }
}

impl<'a> BillingPeriod<'a> {
    pub fn parse(value: &'a str) -> Result<Self, CurParseError> {
        if value.is_empty() {
            return Err(CurParseError::EmptyField(CurField::Period));
        }
        if value.len() != 7 {
            return Err(CurParseError::InvalidPeriod);
        }
        let (year, month) = value.split_once('-').ok_or(CurParseError::InvalidPeriod)?;
        let year_value = period_number(year.as_bytes());
        let month_value = period_number(month.as_bytes());
        if !decision::period_syntax_valid(
            value.len(),
            year.len(),
            month.len(),
            year_value.is_some(),
            month_value.is_some(),
        ) {
            return Err(CurParseError::InvalidPeriod);
        }
        let year = year_value.ok_or(CurParseError::InvalidPeriod)?;
        let month = month_value
            .and_then(|value| u8::try_from(value).ok())
            .ok_or(CurParseError::InvalidPeriod)?;
        if !decision::month_valid(year, month) {
            return Err(CurParseError::InvalidPeriod);
        }
        Ok(Self {
            raw: value,
            year,
            month,
        })
    }

    pub const fn year(self) -> u16 {
        self.year
    }

    pub const fn month(self) -> u8 {
        self.month
    }
}

pub fn parse_cur_line<'a>(raw: &RawCurLine<'a>) -> Result<CurLine<'a>, CurParseError> {
    validate_identity(raw.payer_account, CurField::PayerAccount)?;
    validate_identity(raw.usage_account, CurField::UsageAccount)?;
    validate_identity(raw.region, CurField::Region)?;
    validate_identity(raw.service, CurField::Service)?;
    validate_identity(raw.usage, CurField::Usage)?;
    let period = BillingPeriod::parse(raw.period)?;
    validate_optional_identity(raw.resource_id, CurField::ResourceId)?;
    let currency = Currency::parse(raw.currency).map_err(|_| CurParseError::InvalidCurrency)?;
    decision::publish_row(raw, period, currency, MAX_AMOUNT_BYTES)
        .map(CurLine)
        .map_err(|error| match error {
            decision::AmountError::Missing => CurParseError::MissingField(CurField::Amount),
            decision::AmountError::Empty => CurParseError::EmptyField(CurField::Amount),
            decision::AmountError::TooLong => CurParseError::FieldTooLong(CurField::Amount),
            decision::AmountError::Invalid(error) => CurParseError::InvalidAmount(error.into()),
        })
}

fn period_number(bytes: &[u8]) -> Option<u16> {
    bytes.iter().try_fold(0_u16, |value, digit| {
        if !digit.is_ascii_digit() {
            return None;
        }
        let numeric = digit.checked_sub(b'0')?;
        value.checked_mul(10)?.checked_add(u16::from(numeric))
    })
}

fn validate_identity(value: &str, field: CurField) -> Result<(), CurParseError> {
    check_bounded_field(value.is_empty(), value.len(), MAX_IDENTITY_BYTES, field)
}

fn validate_optional_identity(value: Option<&str>, field: CurField) -> Result<(), CurParseError> {
    value.map_or(Ok(()), |value| validate_identity(value, field))
}

fn check_bounded_field(
    empty: bool,
    bytes: usize,
    maximum: usize,
    field: CurField,
) -> Result<(), CurParseError> {
    match decision::bounded_field_fault(empty, bytes, maximum) {
        None => Ok(()),
        Some(decision::FieldFault::Empty) => Err(CurParseError::EmptyField(field)),
        Some(decision::FieldFault::TooLong) => Err(CurParseError::FieldTooLong(field)),
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::{
        CurField, CurParseError, MAX_AMOUNT_BYTES, MAX_IDENTITY_BYTES, RawCurLine,
        check_bounded_field, parse_cur_line,
    };
    use crate::prices::p01::{Currency, Money, PriceError};

    macro_rules! z8 {
        () => {
            "00000000"
        };
    }
    macro_rules! z64 {
        () => {
            concat!(z8!(), z8!(), z8!(), z8!(), z8!(), z8!(), z8!(), z8!())
        };
    }
    macro_rules! z512 {
        () => {
            concat!(
                z64!(),
                z64!(),
                z64!(),
                z64!(),
                z64!(),
                z64!(),
                z64!(),
                z64!()
            )
        };
    }
    macro_rules! z4096 {
        () => {
            concat!(
                z512!(),
                z512!(),
                z512!(),
                z512!(),
                z512!(),
                z512!(),
                z512!(),
                z512!()
            )
        };
    }

    fn valid_raw<'a>(resource_id: Option<&'a str>) -> RawCurLine<'a> {
        RawCurLine {
            payer_account: "P",
            usage_account: "U",
            region: "us-east-1",
            service: "EC2",
            usage: "BoxUsage",
            period: "2026-01",
            currency: "USD",
            amount: Some("1.2300000000"),
            resource_id,
        }
    }

    fn or_empty(missing: bool, value: &'static str) -> &'static str {
        if missing { "" } else { value }
    }

    fn identity_case_raw(
        missing_payer: bool,
        missing_usage_account: bool,
        missing_region: bool,
        missing_service: bool,
        missing_usage: bool,
        missing_period: bool,
        missing_currency: bool,
    ) -> RawCurLine<'static> {
        RawCurLine {
            payer_account: or_empty(missing_payer, "P"),
            usage_account: or_empty(missing_usage_account, "U"),
            region: or_empty(missing_region, "us-east-1"),
            service: or_empty(missing_service, "EC2"),
            usage: or_empty(missing_usage, "BoxUsage"),
            period: or_empty(missing_period, "2026-01"),
            currency: or_empty(missing_currency, "USD"),
            ..valid_raw(None)
        }
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn symbolic_missing_payer_precedes_all_later_faults() {
        let missing_usage_account: bool = kani::any();
        let missing_region: bool = kani::any();
        let missing_service: bool = kani::any();
        let missing_usage: bool = kani::any();
        let missing_period: bool = kani::any();
        let missing_currency: bool = kani::any();
        let raw = identity_case_raw(
            true,
            missing_usage_account,
            missing_region,
            missing_service,
            missing_usage,
            missing_period,
            missing_currency,
        );
        let result = parse_cur_line(&raw);
        assert_eq!(
            result,
            Err(CurParseError::EmptyField(CurField::PayerAccount))
        );
        kani::cover!(
            missing_usage_account
                && missing_region
                && missing_service
                && missing_usage
                && missing_period
                && missing_currency,
            "payer fault precedes all later faults together"
        );
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn symbolic_missing_usage_account_precedes_all_later_faults() {
        let missing_region: bool = kani::any();
        let missing_service: bool = kani::any();
        let missing_usage: bool = kani::any();
        let missing_period: bool = kani::any();
        let missing_currency: bool = kani::any();
        let raw = identity_case_raw(
            false,
            true,
            missing_region,
            missing_service,
            missing_usage,
            missing_period,
            missing_currency,
        );
        let result = parse_cur_line(&raw);
        assert_eq!(
            result,
            Err(CurParseError::EmptyField(CurField::UsageAccount))
        );
        kani::cover!(
            missing_region
                && missing_service
                && missing_usage
                && missing_period
                && missing_currency,
            "usage-account fault precedes all later faults together"
        );
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn symbolic_missing_region_precedes_all_later_faults() {
        let missing_service: bool = kani::any();
        let missing_usage: bool = kani::any();
        let missing_period: bool = kani::any();
        let missing_currency: bool = kani::any();
        let raw = identity_case_raw(
            false,
            false,
            true,
            missing_service,
            missing_usage,
            missing_period,
            missing_currency,
        );
        let result = parse_cur_line(&raw);
        assert_eq!(result, Err(CurParseError::EmptyField(CurField::Region)));
        kani::cover!(
            missing_service && missing_usage && missing_period && missing_currency,
            "region fault precedes all later faults together"
        );
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn symbolic_missing_service_precedes_all_later_faults() {
        let missing_usage: bool = kani::any();
        let missing_period: bool = kani::any();
        let missing_currency: bool = kani::any();
        let raw = identity_case_raw(
            false,
            false,
            false,
            true,
            missing_usage,
            missing_period,
            missing_currency,
        );
        let result = parse_cur_line(&raw);
        assert_eq!(result, Err(CurParseError::EmptyField(CurField::Service)));
        kani::cover!(
            missing_usage && missing_period && missing_currency,
            "service fault precedes all later faults together"
        );
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn symbolic_missing_usage_precedes_period_and_currency_faults() {
        let missing_period: bool = kani::any();
        let missing_currency: bool = kani::any();
        let raw = identity_case_raw(
            false,
            false,
            false,
            false,
            true,
            missing_period,
            missing_currency,
        );
        let result = parse_cur_line(&raw);
        assert_eq!(result, Err(CurParseError::EmptyField(CurField::Usage)));
        kani::cover!(
            missing_period && missing_currency,
            "usage fault precedes both later faults together"
        );
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn symbolic_missing_period_precedes_symbolic_currency_after_complete_identity() {
        let missing_currency: bool = kani::any();
        let raw = identity_case_raw(false, false, false, false, false, true, missing_currency);
        let result = parse_cur_line(&raw);
        assert_eq!(result, Err(CurParseError::EmptyField(CurField::Period)));
        kani::cover!(missing_currency, "period fault precedes invalid currency");
        kani::cover!(!missing_currency, "period fault precedes valid currency");
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn symbolic_currency_after_complete_identity_and_valid_period() {
        let missing_currency: bool = kani::any();
        let raw = identity_case_raw(false, false, false, false, false, false, missing_currency);
        let expected = if missing_currency {
            Some(CurParseError::InvalidCurrency)
        } else {
            None
        };
        assert_eq!(parse_cur_line(&raw).err(), expected);
        kani::cover!(missing_currency, "missing currency rejected");
        kani::cover!(!missing_currency, "all identities and currency present");
    }

    fn parse_amount_case(
        period: &'static str,
        amount: Option<&'static str>,
    ) -> Result<Money, CurParseError> {
        let raw = RawCurLine {
            period,
            amount,
            ..valid_raw(None)
        };
        parse_cur_line(&raw).map(|line| line.amount())
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn valid_period_preserves_exact_values_or_rejects_invalid_amounts() {
        let actual = parse_amount_case("2026-01", Some("1.2300000000"));
        assert_eq!(actual, Ok(Money::new(12_300_000_000, Currency::USD)));
        let missing = parse_amount_case("2026-01", None);
        assert_eq!(missing, Err(CurParseError::MissingField(CurField::Amount)));
        let malformed = parse_amount_case("2026-01", Some("malformed"));
        assert_eq!(
            malformed,
            Err(CurParseError::InvalidAmount(PriceError::InvalidDecimal))
        );
        let precise = parse_amount_case("2026-01", Some("1.12345678901"));
        assert_eq!(
            precise,
            Err(CurParseError::InvalidAmount(PriceError::TooPrecise))
        );
        kani::cover!(actual.is_ok(), "exact amount published");
        kani::cover!(missing.is_err(), "missing amount rejected");
        kani::cover!(malformed.is_err(), "malformed amount rejected");
        kani::cover!(precise.is_err(), "overprecision rejected");
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn invalid_period_precedes_every_amount_case() {
        let amount = match kani::any::<u8>() {
            1 => None,
            2 => Some("malformed"),
            3 => Some("1.12345678901"),
            _ => Some("1.2300000000"),
        };
        let actual = parse_amount_case("2026-13", amount);
        assert_eq!(actual, Err(CurParseError::InvalidPeriod));
        kani::cover!(actual == Err(CurParseError::InvalidPeriod) && amount.is_none());
        kani::cover!(actual == Err(CurParseError::InvalidPeriod) && amount.is_some());
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn symbolic_identity_bound_gate_rejects_empty_and_overlong_fields_at_boundary() {
        let empty: bool = kani::any();
        let bytes: usize = kani::any();
        let actual = check_bounded_field(empty, bytes, MAX_IDENTITY_BYTES, CurField::ResourceId);
        let expected = if empty {
            Err(CurParseError::EmptyField(CurField::ResourceId))
        } else if bytes > MAX_IDENTITY_BYTES {
            Err(CurParseError::FieldTooLong(CurField::ResourceId))
        } else {
            Ok(())
        };
        assert_eq!(actual, expected);
        kani::cover!(
            !empty && bytes == MAX_IDENTITY_BYTES,
            "adjacent maximum accepted"
        );
        kani::cover!(
            !empty && bytes == MAX_IDENTITY_BYTES + 1,
            "adjacent overlong rejected"
        );
        kani::cover!(empty && bytes == 0, "empty identity rejected");
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn symbolic_resource_id_absent_empty_and_non_ascii_parse_as_specified() {
        let choice: u8 = kani::any();
        kani::assume(choice < 4);
        let resource = match choice {
            0 => None,
            1 => Some(""),
            2 => Some("i-é"),
            _ => Some("i-0123"),
        };
        let raw = valid_raw(resource);
        let actual = parse_cur_line(&raw).map(|line| line.resource_id());
        let expected = match choice {
            1 => Err(CurParseError::EmptyField(CurField::ResourceId)),
            _ => Ok(resource),
        };
        assert_eq!(actual, expected);
        kani::cover!(choice == 0, "absent resource retained as None");
        kani::cover!(choice == 1, "empty resource rejected");
        kani::cover!(choice == 2, "non-ASCII resource retained");
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn a_missing_amount_after_success_cannot_publish_stale_amount() {
        let valid = valid_raw(None);
        let parsed = parse_cur_line(&valid);
        assert_eq!(
            parsed.map(|line| line.amount()),
            Ok(Money::new(12_300_000_000, Currency::USD))
        );
        let missing = RawCurLine {
            amount: None,
            ..valid
        };
        assert_eq!(
            parse_cur_line(&missing),
            Err(CurParseError::MissingField(CurField::Amount)),
        );
        let empty_amount = RawCurLine {
            amount: Some(""),
            ..valid
        };
        assert_eq!(
            parse_cur_line(&empty_amount),
            Err(CurParseError::EmptyField(CurField::Amount)),
        );
        kani::cover!(parsed.is_ok(), "successful result precedes rejection");
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn identity_and_amount_adjacent_to_bounds_use_the_real_parser() {
        let max_resource = z4096!();
        let over_resource = concat!(z4096!(), "0");
        let oversized_amount = concat!(z64!(), z64!(), "0");
        assert_eq!(max_resource.len(), MAX_IDENTITY_BYTES);
        assert_eq!(over_resource.len(), MAX_IDENTITY_BYTES + 1);
        assert_eq!(oversized_amount.len(), MAX_AMOUNT_BYTES + 1);

        let accepted =
            parse_cur_line(&valid_raw(Some(max_resource))).map(|line| line.resource_id());
        let retained =
            matches!(accepted, Ok(Some(resource)) if std::ptr::eq(resource, max_resource));
        assert!(retained);
        let rejected = parse_cur_line(&valid_raw(Some(over_resource))).err();
        assert_eq!(
            rejected,
            Some(CurParseError::FieldTooLong(CurField::ResourceId))
        );
        assert_eq!(
            parse_cur_line(&valid_raw(Some(""))).err(),
            Some(CurParseError::EmptyField(CurField::ResourceId)),
        );
        let amount = RawCurLine {
            amount: Some(oversized_amount),
            ..valid_raw(None)
        };
        assert_eq!(
            parse_cur_line(&amount).err(),
            Some(CurParseError::FieldTooLong(CurField::Amount)),
        );
        kani::cover!(retained, "maximum resource retained by reference");
        kani::cover!(
            rejected == Some(CurParseError::FieldTooLong(CurField::ResourceId)),
            "overlong resource rejected"
        );
    }
}
