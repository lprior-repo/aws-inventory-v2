use crate::prices::p01::{Currency, Money, PriceError, parse_decimal};
use thiserror::Error;

pub const MAX_AMOUNT_BYTES: usize = 128;
mod decision;

pub const MAX_IDENTITY_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawCurLine<'a> {
    pub payer_account: &'a str,
    pub usage_account: &'a str,
    pub region: &'a str,
    pub service: &'a str,
    pub usage: &'a str,
    pub period: &'a str,
    pub currency: &'a str,
    pub amount: Option<&'a str>,
    pub resource_id: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CurLine<'a> {
    payer_account: &'a str,
    usage_account: &'a str,
    region: &'a str,
    service: &'a str,
    usage: &'a str,
    period: &'a str,
    amount: Money,
    resource_id: Option<&'a str>,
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
    #[error(transparent)]
    InvalidAmount(#[from] PriceError),
}

impl<'a> CurLine<'a> {
    pub const fn payer_account(&self) -> &'a str {
        self.payer_account
    }

    pub const fn usage_account(&self) -> &'a str {
        self.usage_account
    }

    pub const fn region(&self) -> &'a str {
        self.region
    }

    pub const fn service(&self) -> &'a str {
        self.service
    }

    pub const fn usage(&self) -> &'a str {
        self.usage
    }

    pub const fn period(&self) -> &'a str {
        self.period
    }

    pub const fn amount(&self) -> Money {
        self.amount
    }

    pub const fn resource_id(&self) -> Option<&'a str> {
        self.resource_id
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result.as_ref().map_or(false, |line| {
        line.payer_account == raw.payer_account
            && line.usage_account == raw.usage_account
            && line.region == raw.region
            && line.service == raw.service
            && line.usage == raw.usage
            && line.period == raw.period
            && line.resource_id == raw.resource_id
    }),
))]
#[cfg_attr(flux, flux::sig(fn(raw: &RawCurLine<'a>) -> Result<CurLine<'a>, CurParseError>))]
pub fn parse_cur_line<'a>(raw: &RawCurLine<'a>) -> Result<CurLine<'a>, CurParseError> {
    validate_identity(raw.payer_account, CurField::PayerAccount)?;
    validate_identity(raw.usage_account, CurField::UsageAccount)?;
    validate_identity(raw.region, CurField::Region)?;
    validate_identity(raw.service, CurField::Service)?;
    validate_identity(raw.usage, CurField::Usage)?;
    validate_identity(raw.period, CurField::Period)?;
    validate_optional_identity(raw.resource_id, CurField::ResourceId)?;
    let currency = Currency::parse(raw.currency).map_err(|_| CurParseError::InvalidCurrency)?;
    let amount_text = raw
        .amount
        .ok_or(CurParseError::MissingField(CurField::Amount))?;
    if amount_text.len() > MAX_AMOUNT_BYTES {
        return Err(CurParseError::FieldTooLong(CurField::Amount));
    }
    if amount_text.is_empty() {
        return Err(CurParseError::EmptyField(CurField::Amount));
    }
    let amount = Money::new(parse_decimal(amount_text)?.scaled_units(), currency);
    Ok(CurLine {
        payer_account: raw.payer_account,
        usage_account: raw.usage_account,
        region: raw.region,
        service: raw.service,
        usage: raw.usage,
        period: raw.period,
        amount,
        resource_id: raw.resource_id,
    })
}

fn validate_identity(value: &str, field: CurField) -> Result<(), CurParseError> {
    if !decision::identity_field_valid(value.is_empty(), value.len(), MAX_IDENTITY_BYTES) {
        return if value.is_empty() {
            Err(CurParseError::EmptyField(field))
        } else {
            Err(CurParseError::FieldTooLong(field))
        };
    }
    Ok(())
}

fn validate_optional_identity(value: Option<&str>, field: CurField) -> Result<(), CurParseError> {
    value.map_or(Ok(()), |value| validate_identity(value, field))
}

#[cfg(kani)]
mod kani_proofs {
    use super::{CurField, CurParseError, RawCurLine, parse_cur_line};

    #[kani::proof]
    fn absent_resource_id_is_preserved_as_none() {
        let raw = RawCurLine {
            payer_account: "P",
            usage_account: "U",
            region: "us-east-1",
            service: "EC2",
            usage: "BoxUsage",
            period: "2026-01",
            currency: "USD",
            amount: Some("1.2300000000"),
            resource_id: None,
        };
        let line = match parse_cur_line(&raw) {
            Ok(line) => line,
            Err(_) => return,
        };
        assert_eq!(line.resource_id(), None);
        assert_eq!(line.amount().scaled_units(), 12_300_000_000);
        kani::cover!(line.resource_id().is_none(), "resource identity absent");
    }

    #[kani::proof]
    fn missing_amount_is_rejected_after_valid_row() {
        let valid = RawCurLine {
            payer_account: "P",
            usage_account: "U",
            region: "us-east-1",
            service: "EC2",
            usage: "BoxUsage",
            period: "2026-01",
            currency: "USD",
            amount: Some("1.2300000000"),
            resource_id: None,
        };
        let invalid = RawCurLine {
            amount: None,
            ..valid
        };
        assert!(parse_cur_line(&valid).is_ok());
        assert_eq!(
            parse_cur_line(&invalid),
            Err(CurParseError::MissingField(CurField::Amount)),
        );
        kani::cover!(parse_cur_line(&invalid).is_err(), "missing amount rejected");
    }
}
