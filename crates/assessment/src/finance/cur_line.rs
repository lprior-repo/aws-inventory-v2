use crate::prices::p01::{Currency, Money, PriceError, add_money};
use thiserror::Error;

mod decision;

pub const MAX_AMOUNT_BYTES: usize = 128;
pub const MAX_IDENTITY_BYTES: usize = 4096;

pub use decision::{MAX_CUR_BATCH_ROWS, RawCurLine};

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
    #[error("CUR identity is blank or contains a control character: {0:?}")]
    InvalidIdentity(CurField),
    #[error("currency code is invalid")]
    InvalidCurrency,
    #[error("billing period must be a valid YYYY-MM month")]
    InvalidPeriod,
    #[error("CUR batch exceeds the row limit")]
    BatchTooLarge,
    #[error("CUR batch mixes values for {0:?}")]
    DimensionMismatch(CurField),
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

pub fn sum_cur_amounts(rows: &[RawCurLine<'_>]) -> Result<Option<Money>, CurParseError> {
    if !decision::batch_within_limit(rows.len()) {
        return Err(CurParseError::BatchTooLarge);
    }
    let Some((first, rest)) = rows.split_first() else {
        return Ok(None);
    };
    let mut total = parse_cur_line(first)?.amount();
    for row in rest {
        let amount = parse_cur_line(row)?.amount();
        for (expected, actual, field) in [
            (first.period, row.period, CurField::Period),
            (
                first.payer_account,
                row.payer_account,
                CurField::PayerAccount,
            ),
            (
                first.usage_account,
                row.usage_account,
                CurField::UsageAccount,
            ),
            (first.region, row.region, CurField::Region),
            (first.service, row.service, CurField::Service),
            (first.usage, row.usage, CurField::Usage),
        ] {
            if actual != expected {
                return Err(CurParseError::DimensionMismatch(field));
            }
        }
        if first.resource_id != row.resource_id {
            return Err(CurParseError::DimensionMismatch(CurField::ResourceId));
        }
        total = add_money(total, amount)?;
    }
    Ok(Some(total))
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

fn printable_ascii(block: &[u8; 16]) -> bool {
    const HIGH: u128 = u128::from_le_bytes([0x80; 16]);
    const SPACES: u128 = u128::from_le_bytes([b' '; 16]);
    const ONES: u128 = u128::from_le_bytes([1; 16]);
    let word = u128::from_le_bytes(*block);
    word & HIGH == 0 && word.wrapping_sub(SPACES) & HIGH == 0 && word.wrapping_add(ONES) & HIGH == 0
}

fn validate_identity(value: &str, field: CurField) -> Result<(), CurParseError> {
    match decision::field_admission(value.len(), MAX_IDENTITY_BYTES) {
        decision::FieldAdmission::Accepted => {}
        decision::FieldAdmission::Empty => return Err(CurParseError::EmptyField(field)),
        decision::FieldAdmission::TooLong => return Err(CurParseError::FieldTooLong(field)),
    }
    let mut visible = false;
    let mut tail = value;
    while let Some(block) = tail.as_bytes().first_chunk::<16>() {
        if !printable_ascii(block) {
            break;
        }
        visible |= block != &[b' '; 16];
        tail = tail
            .get(16..)
            .ok_or(CurParseError::InvalidIdentity(field))?;
    }
    for character in tail.chars() {
        if character.is_control() {
            return Err(CurParseError::InvalidIdentity(field));
        }
        visible |= !character.is_whitespace();
    }
    if visible {
        Ok(())
    } else {
        Err(CurParseError::InvalidIdentity(field))
    }
}

fn validate_optional_identity(value: Option<&str>, field: CurField) -> Result<(), CurParseError> {
    value.map_or(Ok(()), |value| validate_identity(value, field))
}

#[cfg(kani)]
mod kani_proofs {
    use super::{
        CurField, CurParseError, MAX_AMOUNT_BYTES, MAX_IDENTITY_BYTES, RawCurLine, parse_cur_line,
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

    #[kani::proof]
    #[kani::unwind(16)]
    fn valid_cur_row_projects_each_independent_field() {
        let december = kani::any::<bool>();
        let credit = kani::any::<bool>();
        let euro = kani::any::<bool>();
        let raw = RawCurLine {
            payer_account: if kani::any() { "P" } else { "Q" },
            usage_account: if kani::any() { "U" } else { "V" },
            region: if kani::any() { "east" } else { "west" },
            service: if kani::any() { "EC2" } else { "S3" },
            usage: if kani::any() { "box" } else { "net" },
            period: if december { "2025-12" } else { "2026-01" },
            currency: if euro { "EUR" } else { "USD" },
            amount: Some(if credit { "-0.25" } else { "1.5" }),
            resource_id: match kani::any::<u8>() {
                0 => None,
                1 => Some("r1"),
                _ => Some("r2"),
            },
        };
        let Ok(line) = parse_cur_line(&raw) else {
            panic!("bounded valid row rejected");
        };
        assert_eq!(line.payer_account(), raw.payer_account);
        assert_eq!(line.usage_account(), raw.usage_account);
        assert_eq!(line.region(), raw.region);
        assert_eq!(line.service(), raw.service);
        assert_eq!(line.usage(), raw.usage);
        assert_eq!(line.period(), raw.period);
        assert_eq!(
            line.billing_period().year(),
            if december { 2025 } else { 2026 }
        );
        assert_eq!(line.billing_period().month(), if december { 12 } else { 1 });
        assert_eq!(line.resource_id(), raw.resource_id);
        let units = if credit {
            -2_500_000_000
        } else {
            15_000_000_000
        };
        let currency = if euro { Currency::EUR } else { Currency::USD };
        assert_eq!(line.amount(), Money::new(units, currency));
        kani::cover!(line.resource_id().is_none() && credit && euro);
        kani::cover!(line.resource_id() == Some("r1") && !credit && !euro);
        kani::cover!(line.resource_id() == Some("r2") && december);
    }

    fn or_empty(missing: bool, value: &'static str) -> &'static str {
        if missing { "" } else { value }
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn symbolic_identity_fields_reject_first_missing_field_in_parse_order() {
        let missing_payer: bool = kani::any();
        let missing_usage_account: bool = kani::any();
        let missing_region: bool = kani::any();
        let missing_service: bool = kani::any();
        let missing_usage =
            !(missing_payer || missing_usage_account || missing_region || missing_service)
                || kani::any::<bool>();
        let raw = RawCurLine {
            payer_account: or_empty(missing_payer, "P"),
            usage_account: or_empty(missing_usage_account, "U"),
            region: or_empty(missing_region, "us-east-1"),
            service: or_empty(missing_service, "EC2"),
            usage: or_empty(missing_usage, "BoxUsage"),
            period: or_empty(kani::any(), "2026-01"),
            currency: or_empty(kani::any(), "USD"),
            ..valid_raw(None)
        };
        let expected = if missing_payer {
            CurField::PayerAccount
        } else if missing_usage_account {
            CurField::UsageAccount
        } else if missing_region {
            CurField::Region
        } else if missing_service {
            CurField::Service
        } else {
            CurField::Usage
        };
        let result = parse_cur_line(&raw);
        assert!(matches!(result, Err(CurParseError::EmptyField(field)) if field == expected));
        kani::cover!(expected == CurField::PayerAccount, "missing payer rejected");
        kani::cover!(
            expected == CurField::UsageAccount,
            "missing usage account rejected"
        );
        kani::cover!(expected == CurField::Region, "missing region rejected");
        kani::cover!(expected == CurField::Service, "missing service rejected");
        kani::cover!(expected == CurField::Usage, "missing usage rejected");
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn symbolic_period_and_currency_after_complete_identity() {
        let missing_period: bool = kani::any();
        let missing_currency: bool = kani::any();
        let raw = RawCurLine {
            period: or_empty(missing_period, "2026-01"),
            currency: or_empty(missing_currency, "USD"),
            ..valid_raw(None)
        };
        let expected = if missing_period {
            Some(CurParseError::EmptyField(CurField::Period))
        } else if missing_currency {
            Some(CurParseError::InvalidCurrency)
        } else {
            None
        };
        assert!(parse_cur_line(&raw).err() == expected);
        kani::cover!(missing_period, "missing period rejected");
        kani::cover!(
            !missing_period && missing_currency,
            "missing currency rejected"
        );
        kani::cover!(expected.is_none(), "all identities present");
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
        use super::decision::{FieldAdmission, field_admission};
        let bytes: usize = kani::any();
        let limit = if kani::any() {
            MAX_IDENTITY_BYTES
        } else {
            MAX_AMOUNT_BYTES
        };
        let actual = field_admission(bytes, limit);
        assert_eq!(actual == FieldAdmission::Empty, bytes == 0);
        assert_eq!(actual == FieldAdmission::TooLong, bytes > limit);
        assert_eq!(
            actual == FieldAdmission::Accepted,
            (1..=limit).contains(&bytes)
        );
        kani::cover!(bytes == 0 && actual == FieldAdmission::Empty);
        kani::cover!(bytes == 128 && actual == FieldAdmission::Accepted && limit == 128);
        kani::cover!(bytes == 129 && actual == FieldAdmission::TooLong);
        kani::cover!(bytes == 4096 && actual == FieldAdmission::Accepted);
        kani::cover!(bytes == 4097 && actual == FieldAdmission::TooLong && limit == 4096);
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn symbolic_resource_id_absent_empty_and_non_ascii_parse_as_specified() {
        let choice: u8 = kani::any();
        let resource = match choice {
            0 => None,
            1 => Some(""),
            2 => Some("i-é"),
            3 => Some(" \u{2003}"),
            4 => Some("x\0"),
            _ => Some("i-0123"),
        };
        let raw = valid_raw(resource);
        let actual = parse_cur_line(&raw).map(|line| line.resource_id());
        let expected = match choice {
            1 => Err(CurParseError::EmptyField(CurField::ResourceId)),
            3 | 4 => Err(CurParseError::InvalidIdentity(CurField::ResourceId)),
            _ => Ok(resource),
        };
        assert_eq!(actual, expected);
        kani::cover!(choice == 0, "absent resource retained as None");
        kani::cover!(choice == 1, "empty resource rejected");
        kani::cover!(choice == 2, "non-ASCII resource retained");
        kani::cover!(choice == 3, "blank resource rejected");
        kani::cover!(choice == 4, "control-bearing resource rejected");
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
    #[kani::unwind(17)]
    fn printable_block_matches_all_sixteen_scalar_checks() {
        let bytes: [u8; 16] = kani::any();
        let actual = super::printable_ascii(&bytes);
        let expected = bytes.iter().all(|byte| (b' '..=b'~').contains(byte));
        assert_eq!(actual, expected);
        kani::cover!(actual && bytes != [b' '; 16]);
        kani::cover!(!actual && bytes.last() == Some(&0x7f));
    }

    #[kani::proof]
    #[kani::unwind(4097)]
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

    #[kani::proof]
    #[kani::unwind(16)]
    fn sum_cur_amounts_checks_signed_rows_and_error_precedence() {
        use super::sum_cur_amounts;

        let positive = valid_raw(None);
        let negative = RawCurLine {
            amount: Some("-2.0000000000"),
            ..valid_raw(None)
        };
        let fractional = RawCurLine {
            amount: Some("0.5000000000"),
            ..valid_raw(None)
        };
        let signed_rows = [positive, negative, fractional];
        let signed_total = sum_cur_amounts(&signed_rows);
        assert_eq!(
            signed_total,
            Ok(Some(Money::new(-2_700_000_000, Currency::USD)))
        );
        kani::cover!(
            signed_total == Ok(Some(Money::new(-2_700_000_000, Currency::USD))),
            "three concrete signed rows sum exactly"
        );

        let changed_region_and_currency = RawCurLine {
            region: "eu-west-1",
            currency: "EUR",
            ..valid_raw(None)
        };
        let changed_rows = [positive, changed_region_and_currency];
        let changed_result = sum_cur_amounts(&changed_rows);
        assert_eq!(
            changed_result,
            Err(CurParseError::DimensionMismatch(CurField::Region))
        );
        kani::cover!(
            changed_result == Err(CurParseError::DimensionMismatch(CurField::Region)),
            "region dimension error precedes currency mismatch"
        );

        let missing_after_success = RawCurLine {
            amount: None,
            ..changed_region_and_currency
        };
        let missing_rows = [positive, negative, missing_after_success];
        let missing_result = sum_cur_amounts(&missing_rows);
        assert_eq!(
            missing_result,
            Err(CurParseError::MissingField(CurField::Amount))
        );
        kani::cover!(
            missing_result == Err(CurParseError::MissingField(CurField::Amount)),
            "missing amount precedes changed dimensions after a signed subtotal"
        );

        let recovered_total = sum_cur_amounts(&signed_rows);
        assert_eq!(
            recovered_total,
            Ok(Some(Money::new(-2_700_000_000, Currency::USD)))
        );
        kani::cover!(
            recovered_total == Ok(Some(Money::new(-2_700_000_000, Currency::USD))),
            "valid signed total is unchanged after rejected batches"
        );
    }
}
