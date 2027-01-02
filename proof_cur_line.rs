use crate::prices::p01::{Currency, Money, PriceError, add_money};
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[path = "crates/assessment/src/finance/cur_line/decision.rs"]
mod decision;
#[path = "crates/assessment/src/finance/cur_line/identity.rs"]
mod identity;

#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_AMOUNT_BYTES: usize = 128;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_IDENTITY_BYTES: usize = 4096;

pub use decision::{MAX_CUR_BATCH_ROWS, RawCurLine};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CurLine<'a>(decision::Row<'a, BillingPeriod<'a>, Currency>);

#[cfg(inventory_verus)]
verus! {
    impl<'a> CurLine<'a> {
        pub closed spec fn parsed_amount_matches(&self, raw: &RawCurLine<'a>) -> bool {
            raw.amount.is_some()
                && decision::decimal::exact(raw.amount->Some_0.spec_bytes(), self.0.units)
                && Currency::parsed_text(raw.currency) == Ok(self.0.currency)
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct BillingPeriod<'a> {
    pub raw: &'a str,
    pub year: u16,
    pub month: u8,
}

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg(inventory_verus)]
verus! {
    pub open spec fn field_disc(field: CurField) -> u8 {
        match field {
            CurField::PayerAccount => 0,
            CurField::UsageAccount => 1,
            CurField::Region => 2,
            CurField::Service => 3,
            CurField::Usage => 4,
            CurField::Period => 5,
            CurField::Amount => 6,
            CurField::ResourceId => 7,
        }
    }
    impl CurField {
        pub open spec fn is_region(self) -> bool {
            field_disc(self) == 2
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CurParseError {
    MissingField(CurField),
    EmptyField(CurField),
    FieldTooLong(CurField),
    InvalidIdentity(CurField),
    InvalidCurrency,
    InvalidPeriod,
    BatchTooLarge,
    DimensionMismatch(CurField),
    InvalidAmount(PriceError),
}

impl From<PriceError> for CurParseError {
    fn from(error: PriceError) -> Self {
        CurParseError::InvalidAmount(error)
    }
}

#[cfg(inventory_verus)]
verus! {
    impl<'a> CurLine<'a> {
        pub closed spec fn resource_projection(&self) -> Option<&'a str> { self.0.resource_id }
        pub closed spec fn payer_projection(&self) -> &'a str { self.0.payer_account }
        pub closed spec fn usage_account_projection(&self) -> Option<&'a str> { self.0.usage_account }
        pub closed spec fn region_projection(&self) -> &'a str { self.0.region }
        pub closed spec fn service_projection(&self) -> &'a str { self.0.service }
        pub closed spec fn usage_projection(&self) -> &'a str { self.0.usage }
        pub closed spec fn period_projection(&self) -> &'a str { self.0.period.raw }
        pub closed spec fn billing_period_model(&self) -> BillingPeriod<'a> { self.0.period }
        #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.billing_period_model()))]
        #[cfg_attr(inventory_verus, verifier::when_used_as_spec(billing_period_model))]
        pub const fn billing_period(&self) -> BillingPeriod<'a> {
            self.0.period
        }
        pub closed spec fn amount_projection(&self) -> Money {
            Money { minor: self.0.units, currency: self.0.currency }
        }
    }

    pub(crate) open spec fn valid_identity(text: &str) -> bool {
        0 < text.len() <= MAX_IDENTITY_BYTES && identity::visible_identity(text)
    }

    pub(crate) closed spec fn valid_period(text: &str) -> bool {
        period_result(text).is_ok()
    }

    pub(crate) closed spec fn valid_amount(text: Option<&str>) -> bool {
        match text {
            None => false,
            Some(value) => 0 < value.len() <= MAX_AMOUNT_BYTES
                && decision::decimal::valid(value.spec_bytes()),
        }
    }

    pub(crate) open spec fn valid_normalization(raw: &RawCurLine<'_>) -> bool {
        valid_identity(raw.payer_account)
            && (raw.usage_account.is_none() || valid_identity(raw.usage_account->Some_0))
            && (raw.region.len() == 0 || valid_identity(raw.region))
            && valid_identity(raw.service) && valid_identity(raw.usage)
            && valid_period(raw.period)
            && (raw.resource_id.is_some() ==> valid_identity(raw.resource_id->Some_0))
            && Currency::valid_text(raw.currency) && valid_amount(raw.amount)
    }

    pub(crate) closed spec fn normalized_result<'a>(raw: &RawCurLine<'a>) -> Result<CurLine<'a>, CurParseError> {
        match identity_fault(raw) {
            Some(error) => Err(error),
            None => match period_result(raw.period) {
                Err(error) => Err(error),
                Ok(period) => match optional_identity_result(raw.resource_id, CurField::ResourceId) {
                    Err(error) => Err(error),
                    Ok(()) => match Currency::parsed_text(raw.currency) {
                        Err(_) => Err(CurParseError::InvalidCurrency),
                        Ok(currency) => match decision::projected_row(raw, period, currency, MAX_AMOUNT_BYTES) {
                            Err(error) => Err(amount_fault(error)),
                            Ok(row) => Ok(CurLine(row)),
                        },
                    },
                },
            },
        }
    }

    spec fn identity_fault(raw: &RawCurLine<'_>) -> Option<CurParseError> {
        match identity_result(raw.payer_account, CurField::PayerAccount) {
            Err(error) => Some(error),
            Ok(()) => match optional_identity_result(raw.usage_account, CurField::UsageAccount) {
                Err(error) => Some(error),
                Ok(()) => match identity_result(raw.region, CurField::Region) {
                    Err(error) => Some(error),
                    Ok(()) => match identity_result(raw.service, CurField::Service) {
                        Err(error) => Some(error),
                        Ok(()) => match identity_result(raw.usage, CurField::Usage) {
                            Err(error) => Some(error),
                            Ok(()) => None,
                        },
                    },
                },
            },
        }
    }

    pub(crate) open spec fn identity_result(value: &str, field: CurField) -> Result<(), CurParseError> {
        if value.len() == 0 {
            if field.is_region() { Ok(()) } else { Err(CurParseError::EmptyField(field)) }
        } else if value.len() > MAX_IDENTITY_BYTES {
            Err(CurParseError::FieldTooLong(field))
        } else if !identity::visible_identity(value) {
            Err(CurParseError::InvalidIdentity(field))
        } else {
            Ok(())
        }
    }

    pub(crate) open spec fn optional_identity_result(value: Option<&str>, field: CurField) -> Result<(), CurParseError> {
        match value { None => Ok(()), Some(text) => identity_result(text, field) }
    }

    spec fn amount_fault(error: decision::AmountError) -> CurParseError {
        match error {
            decision::AmountError::Missing => CurParseError::MissingField(CurField::Amount),
            decision::AmountError::Empty => CurParseError::EmptyField(CurField::Amount),
            decision::AmountError::TooLong => CurParseError::FieldTooLong(CurField::Amount),
            decision::AmountError::Invalid(error) => CurParseError::InvalidAmount(match error {
                decision::decimal::DecimalError::Invalid => PriceError::InvalidDecimal,
                decision::decimal::DecimalError::TooPrecise => PriceError::TooPrecise,
                decision::decimal::DecimalError::Overflow => PriceError::Overflow,
            }),
        }
    }

    pub(crate) closed spec fn period_spec_result(value: &str) -> Result<BillingPeriod<'_>, CurParseError> {
        let bytes = value.spec_bytes();
        let year = decision::decimal::digits(bytes, 0, 4);
        let month = decision::decimal::digits(bytes, 5, 7);
        if bytes.len() == 0 {
            Err(CurParseError::EmptyField(CurField::Period))
        } else if bytes.len() == 7 && bytes[4] == 45
            && decision::decimal::decimal_digits(bytes, 0, 4)
            && decision::decimal::decimal_digits(bytes, 5, 7)
            && 1 <= year <= 9999 && 1 <= month <= 12 {
            Ok(BillingPeriod { raw: value, year: year as u16, month: month as u8 })
        } else {
            Err(CurParseError::InvalidPeriod)
        }
    }

    spec fn period_result(value: &str) -> Result<BillingPeriod<'_>, CurParseError> {
        period_spec_result(value)
    }
}

impl<'a> CurLine<'a> {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.payer_projection(),))]
    pub const fn payer_account(&self) -> &'a str {
        self.0.payer_account
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.usage_account_projection(),))]
    pub const fn usage_account(&self) -> Option<&'a str> {
        self.0.usage_account
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.region_projection(),))]
    pub const fn region(&self) -> &'a str {
        self.0.region
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.service_projection(),))]
    pub const fn service(&self) -> &'a str {
        self.0.service
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.usage_projection(),))]
    pub const fn usage(&self) -> &'a str {
        self.0.usage
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.period_projection(),))]
    pub const fn period(&self) -> &'a str {
        self.0.period.raw
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.amount_projection(),))]
    pub const fn amount(&self) -> Money {
        Money {
            minor: self.0.units,
            currency: self.0.currency,
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.resource_projection(),))]
    pub const fn resource_id(&self) -> Option<&'a str> {
        self.0.resource_id
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == period_spec_result(value),
))]
pub(crate) fn billing_period_parse<'a>(value: &'a str) -> Result<BillingPeriod<'a>, CurParseError> {
    let bytes = value.as_bytes();
    if bytes.is_empty() {
        return Err(CurParseError::EmptyField(CurField::Period));
    }
    let error = CurParseError::InvalidPeriod;
    let separator = *bytes.get(4).ok_or(error)?;
    if !decision::period_syntax_valid(bytes.len(), separator) {
        return Err(error);
    }
    let year = decision::period_number(bytes, 0, 4).ok_or(error)?;
    let month = decision::period_number(bytes, 5, 7).ok_or(error)?;
    let Ok(month) = u8::try_from(month) else {
        return Err(error);
    };
    if !decision::month_valid(year, month) {
        return Err(CurParseError::InvalidPeriod);
    }
    Ok(BillingPeriod {
        raw: value,
        year,
        month,
    })
}

impl<'a> BillingPeriod<'a> {
    pub fn parse(value: &'a str) -> Result<Self, CurParseError> {
        billing_period_parse(value)
    }

    pub const fn year(self) -> u16 {
        self.year
    }

    pub const fn month(self) -> u8 {
        self.month
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == normalized_result(raw),
    valid_normalization(raw) ==> result.is_ok(),
    result.is_ok() ==> result->Ok_0.resource_projection() == raw.resource_id,
    result.is_ok() ==> result->Ok_0.payer_projection() == raw.payer_account,
    result.is_ok() ==> result->Ok_0.usage_account_projection() == raw.usage_account,
    result.is_ok() ==> result->Ok_0.region_projection() == raw.region,
    result.is_ok() ==> result->Ok_0.service_projection() == raw.service,
    result.is_ok() ==> result->Ok_0.usage_projection() == raw.usage,
    result.is_ok() ==> result->Ok_0.period_projection() == raw.period,
        result.is_ok() ==> result->Ok_0.parsed_amount_matches(raw),
))]
pub(crate) fn parse_cur_line<'a>(raw: &RawCurLine<'a>) -> Result<CurLine<'a>, CurParseError> {
    validate_identity(raw.payer_account, CurField::PayerAccount)?;
    validate_optional_identity(raw.usage_account, CurField::UsageAccount)?;
    validate_identity(raw.region, CurField::Region)?;
    validate_identity(raw.service, CurField::Service)?;
    validate_identity(raw.usage, CurField::Usage)?;
    let period = billing_period_parse(raw.period)?;
    #[cfg(inventory_verus)]
    proof! {
        assert(period.raw == raw.period);
        assert(raw.amount.is_some() ==> (valid_amount(raw.amount) == (
            0 < raw.amount->Some_0.len() <= MAX_AMOUNT_BYTES
                && decision::decimal::valid(raw.amount->Some_0.spec_bytes())
        )));
    }
    validate_optional_identity(raw.resource_id, CurField::ResourceId)?;
    let parse_result = crate::prices::p01::currency_parse(raw.currency);
    let currency = match parse_result {
        Ok(currency) => currency,
        Err(_) => return Err(CurParseError::InvalidCurrency),
    };
    #[cfg(inventory_verus)]
    proof! {
        let sb = raw.currency.spec_bytes();
        assert(parse_result == Ok(currency));
        assert(Currency::parsed_text(raw.currency) == parse_result);
        assert(Currency::parsed_text(raw.currency) == Ok(currency));
        assert(Currency::valid_text(raw.currency));
        assert(sb.len() == 3);
        assert(65 <= sb[0] && sb[0] <= 90);
        assert(65 <= sb[1] && sb[1] <= 90);
        assert(65 <= sb[2] && sb[2] <= 90);
        assert(currency == Currency([sb[0], sb[1], sb[2]]));
    }
    match decision::publish_row(raw, period, currency, MAX_AMOUNT_BYTES) {
        Ok(row) => {
            #[cfg(inventory_verus)]
            proof! {
                Money::from_parts_projections(row.units, row.currency);
                assert(decision::decimal::exact(
                    raw.amount->Some_0.spec_bytes(), row.units,
                ));
                assert(Currency::parsed_text(raw.currency) == Ok(row.currency));
            }
            Ok(CurLine(row))
        }
        Err(error) => Err(map_amount_fault(error)),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == amount_fault(error),))]
fn map_amount_fault(error: decision::AmountError) -> CurParseError {
    use decision::AmountError;
    use decision::decimal::DecimalError;

    match error {
        AmountError::Missing => CurParseError::MissingField(CurField::Amount),
        AmountError::Empty => CurParseError::EmptyField(CurField::Amount),
        AmountError::TooLong => CurParseError::FieldTooLong(CurField::Amount),
        AmountError::Invalid(error) => CurParseError::InvalidAmount(match error {
            DecimalError::Invalid => PriceError::InvalidDecimal,
            DecimalError::TooPrecise => PriceError::TooPrecise,
            DecimalError::Overflow => PriceError::Overflow,
        }),
    }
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
        validate_dimensions(first, row)?;
        total = add_money(total, amount)?;
    }
    Ok(Some(total))
}

fn validate_dimensions(first: &RawCurLine<'_>, row: &RawCurLine<'_>) -> Result<(), CurParseError> {
    for (expected, actual, field) in [
        (first.period, row.period, CurField::Period),
        (
            first.payer_account,
            row.payer_account,
            CurField::PayerAccount,
        ),
    ] {
        if actual != expected {
            return Err(CurParseError::DimensionMismatch(field));
        }
    }
    let usage_accounts_match = match (first.usage_account, row.usage_account) {
        (Some(expected), Some(actual)) => expected == actual,
        (None, None) => true,
        (None, Some(actual)) => actual.is_empty(),
        (Some(expected), None) => expected.is_empty(),
    };
    if !usage_accounts_match {
        return Err(CurParseError::DimensionMismatch(CurField::UsageAccount));
    }
    for (expected, actual, field) in [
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
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == identity_result(value, field),
    result.is_ok() == (field.is_region() && value.len() == 0 || valid_identity(value)),
))]
fn validate_identity(value: &str, field: CurField) -> Result<(), CurParseError> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(valid_identity);
        reveal(identity_result);
    }
    match decision::field_admission(value.len(), MAX_IDENTITY_BYTES) {
        decision::FieldAdmission::Empty => {
            #[cfg(inventory_verus)]
            assert!(value.len() == 0);
            match field {
                CurField::Region => {
                    #[cfg(inventory_verus)]
                    proof! {
                        assert(field_disc(field) == 2);
                        assert(field.is_region());
                        assert(identity_result(value, field) == Ok(()));
                    }
                    return Ok(());
                }
                _ => {
                    #[cfg(inventory_verus)]
                    proof! {
                        assert(field_disc(field) != 2);
                        assert(!field.is_region());
                        assert(valid_identity(value) == false);
                        assert(identity_result(value, field) == Err(CurParseError::EmptyField(field)));
                    }
                    return Err(CurParseError::EmptyField(field));
                }
            }
        }
        decision::FieldAdmission::TooLong => {
            #[cfg(inventory_verus)]
            proof! {
                assert(value.len() > MAX_IDENTITY_BYTES);
                assert(identity_result(value, field) == Err(CurParseError::FieldTooLong(field)));
            }
            return Err(CurParseError::FieldTooLong(field));
        }
        decision::FieldAdmission::Accepted => {}
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(0 < value.len());
        assert(value.len() <= MAX_IDENTITY_BYTES);
    }
    if identity::has_visible_identity(value) {
        Ok(())
    } else {
        Err(CurParseError::InvalidIdentity(field))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == optional_identity_result(value, field),
    result.is_ok() == (value.is_none() || (field.is_region() && value->Some_0.len() == 0) || valid_identity(value->Some_0)),
))]
fn validate_optional_identity(value: Option<&str>, field: CurField) -> Result<(), CurParseError> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(valid_identity);
    }
    match value {
        Some(text) => validate_identity(text, field),
        None => Ok(()),
    }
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
            usage_account: Some("U"),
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
            usage_account: Some(if kani::any() { "U" } else { "V" }),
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
            usage_account: Some(or_empty(missing_usage_account, "U")),
            region: or_empty(missing_region, "us-east-1"),
            service: or_empty(missing_service, "EC2"),
            usage: or_empty(missing_usage, "BoxUsage"),
            period: or_empty(kani::any(), "2026-01"),
            currency: or_empty(kani::any(), "USD"),
            ..valid_raw(None)
        };
        let expected = match (
            missing_payer,
            missing_usage_account,
            missing_service,
            missing_usage,
        ) {
            (true, _, _, _) => Some(CurField::PayerAccount),
            (false, true, _, _) => Some(CurField::UsageAccount),
            (false, false, true, _) => Some(CurField::Service),
            (false, false, false, true) => Some(CurField::Usage),
            (false, false, false, false) => None,
        };
        let result = parse_cur_line(&raw);
        match expected {
            Some(field) => assert_eq!(result.err(), Some(CurParseError::EmptyField(field))),
            None => assert!(result.is_ok()),
        }
        kani::cover!(
            expected == Some(CurField::PayerAccount),
            "missing payer rejected"
        );
        kani::cover!(
            expected == Some(CurField::UsageAccount),
            "missing usage account rejected"
        );
        kani::cover!(
            expected == Some(CurField::Service),
            "missing service rejected"
        );
        kani::cover!(expected == Some(CurField::Usage), "missing usage rejected");
        kani::cover!(
            missing_region
                && !missing_payer
                && !missing_usage_account
                && !missing_service
                && !missing_usage,
            "missing region is retained as optional evidence"
        );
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
            5 => Some("\u{00a0}\u{1680}\u{2028}\u{202f}\u{205f}\u{3000}"),
            6 => Some("x\u{0085}"),
            7 => Some("\u{2003}\u{200b}\u{3000}"),
            _ => Some("i-0123"),
        };
        let raw = valid_raw(resource);
        let actual = parse_cur_line(&raw).map(|line| line.resource_id());
        let expected = match choice {
            1 => Err(CurParseError::EmptyField(CurField::ResourceId)),
            3..=6 => Err(CurParseError::InvalidIdentity(CurField::ResourceId)),
            _ => Ok(resource),
        };
        assert_eq!(actual, expected);
        kani::cover!(choice == 0, "absent resource retained as None");
        kani::cover!(choice == 1, "empty resource rejected");
        kani::cover!(choice == 2, "non-ASCII resource retained");
        kani::cover!(choice == 3, "blank resource rejected");
        kani::cover!(choice == 4, "control-bearing resource rejected");
        kani::cover!(choice == 5, "mixed Unicode whitespace rejected");
        kani::cover!(
            choice == 6,
            "C1 control rejected even when visible content precedes it"
        );
        kani::cover!(
            choice == 7,
            "zero-width space remains distinct from whitespace"
        );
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
    fn identity_scanner_matches_sixteen_ascii_character_checks() {
        let input: [u8; 16] = kani::any();
        let bytes = input.map(|byte| byte & 0x7f);
        let Ok(text) = std::str::from_utf8(&bytes) else {
            panic!("ASCII input must be valid UTF-8");
        };
        let actual = super::identity::has_visible_identity(text);
        let expected = bytes.iter().all(|byte| (b' '..=b'~').contains(byte)) && bytes != [b' '; 16];
        assert_eq!(actual, expected);
        kani::cover!(actual);
        kani::cover!(!actual && bytes == [b' '; 16]);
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
