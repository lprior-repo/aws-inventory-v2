#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(any(inventory_verus, flux))]
#[path = "../../prices/p01/decision.rs"]
mod pricing;
#[cfg(not(any(inventory_verus, flux)))]
use crate::prices::p01::decision as pricing;
use pricing::decimal;
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Row<'a, P, C> {
    pub(crate) payer_account: &'a str,
    pub(crate) usage_account: &'a str,
    pub(crate) region: &'a str,
    pub(crate) service: &'a str,
    pub(crate) usage: &'a str,
    pub(crate) period: P,
    pub(crate) units: i128,
    pub(crate) currency: C,
    pub(crate) resource_id: Option<&'a str>,
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == Err(AmountError::Missing)) == raw.amount.is_none(),
    raw.amount.is_some() && 0 < raw.amount.unwrap().len() <= maximum
        && decimal::valid(raw.amount.unwrap().spec_bytes()) ==> result.is_ok(),
    result.is_ok() ==> raw.amount.is_some() && 0 < raw.amount.unwrap().len() <= maximum,
    result.is_ok() ==> decimal::exact(raw.amount.unwrap().spec_bytes(), result.unwrap().units),
    result.is_ok() ==> result.unwrap().payer_account == raw.payer_account,
    result.is_ok() ==> result.unwrap().usage_account == raw.usage_account,
    result.is_ok() ==> result.unwrap().region == raw.region,
    result.is_ok() ==> result.unwrap().service == raw.service,
    result.is_ok() ==> result.unwrap().usage == raw.usage,
    result.is_ok() ==> result.unwrap().resource_id == raw.resource_id,
    result.is_ok() ==> result.unwrap().period == period,
    result.is_ok() ==> result.unwrap().currency == currency,
))]
pub(crate) fn publish_row<'a, P, C>(
    raw: &RawCurLine<'a>,
    period: P,
    currency: C,
    maximum: usize,
) -> Result<Row<'a, P, C>, AmountError> {
    let text = required_amount(raw.amount, maximum)?;
    let units = match decimal::parse_units(text.as_bytes()) {
        Ok(value) => value,
        Err(error) => return Err(AmountError::Invalid(error)),
    };
    Ok(Row {
        payer_account: raw.payer_account,
        usage_account: raw.usage_account,
        region: raw.region,
        service: raw.service,
        usage: raw.usage,
        period,
        units,
        currency,
        resource_id: raw.resource_id,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FieldFault {
    Empty,
    TooLong,
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == Some(FieldFault::Empty)) == empty,
    (result == Some(FieldFault::TooLong)) == (!empty && bytes > maximum),
    (result is None) == (!empty && bytes <= maximum),
))]
pub(crate) fn bounded_field_fault(empty: bool, bytes: usize, maximum: usize) -> Option<FieldFault> {
    if empty {
        Some(FieldFault::Empty)
    } else if bytes > maximum {
        Some(FieldFault::TooLong)
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AmountError {
    Missing,
    Empty,
    TooLong,
    Invalid(decimal::DecimalError),
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == Err(AmountError::Missing)) == value.is_none(),
    result.is_ok() ==> value == Some(result.unwrap()),
    value.is_some() ==> (result.is_ok() == (0 < value.unwrap().len() <= maximum)),
))]
pub(crate) fn required_amount(value: Option<&str>, maximum: usize) -> Result<&str, AmountError> {
    let Some(text) = value else {
        return Err(AmountError::Missing);
    };
    let bytes = text.len();
    match bounded_field_fault(bytes == 0, bytes, maximum) {
        None => Ok(text),
        Some(FieldFault::Empty) => Err(AmountError::Empty),
        Some(FieldFault::TooLong) => Err(AmountError::TooLong),
    }
}

#[cfg_attr(flux, flux::sig(fn(len: usize, year_len: usize, month_len: usize, year_digits: bool, month_digits: bool) -> bool[len == 7 && year_len == 4 && month_len == 2 && year_digits && month_digits]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (len == 7 && year_len == 4 && month_len == 2 && year_digits && month_digits),
))]
pub(crate) fn period_syntax_valid(
    len: usize,
    year_len: usize,
    month_len: usize,
    year_digits: bool,
    month_digits: bool,
) -> bool {
    len == 7 && year_len == 4 && month_len == 2 && year_digits && month_digits
}

#[cfg_attr(flux, flux::sig(fn(year: u16, month: u8) -> bool[year != 0 && year <= 9999 && month != 0 && month <= 12]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (year != 0 && year <= 9999 && month != 0 && month <= 12),
))]
pub(crate) fn month_valid(year: u16, month: u8) -> bool {
    year != 0 && year <= 9999 && month != 0 && month <= 12
}

#[cfg(kani)]
mod kani_proofs {
    use super::month_valid;

    #[kani::proof]
    fn symbolic_month_domain_matches_calendar_bounds() {
        let year: u16 = kani::any();
        let month: u8 = kani::any();
        let valid = year >= 1 && year <= 9999 && month >= 1 && month <= 12;
        assert_eq!(month_valid(year, month), valid);
        kani::cover!(valid, "valid month domain");
        kani::cover!(!valid && month == 13, "invalid month rejected");
    }
}
