#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(any(inventory_verus, flux))]
#[path = "../../prices/p01/decision.rs"]
mod pricing;
#[cfg(not(any(inventory_verus, flux)))]
use crate::prices::p01::decision as pricing;
pub(super) use pricing::decimal;
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_CUR_BATCH_ROWS: usize = 4096;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawCurLine<'a> {
    pub payer_account: &'a str,
    pub usage_account: Option<&'a str>,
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
    pub(crate) usage_account: Option<&'a str>,
    pub(crate) region: &'a str,
    pub(crate) service: &'a str,
    pub(crate) usage: &'a str,
    pub(crate) period: P,
    pub(crate) units: i128,
    pub(crate) currency: C,
    pub(crate) resource_id: Option<&'a str>,
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) closed spec fn projected_row<'a, P, C>(
        raw: &RawCurLine<'a>, period: P, currency: C, maximum: usize,
    ) -> Result<Row<'a, P, C>, AmountError> {
        match required_amount_result(raw.amount, maximum) {
            Err(error) => Err(error),
            Ok(text) => match decimal::units_result(text.spec_bytes()) {
                Err(error) => Err(AmountError::Invalid(error)),
                Ok(units) => Ok(Row {
                    payer_account: raw.payer_account,
                    usage_account: raw.usage_account,
                    region: raw.region,
                    service: raw.service,
                    usage: raw.usage,
                    period,
                    units,
                    currency,
                    resource_id: raw.resource_id,
                }),
            },
        }
    }

    pub(crate) closed spec fn required_amount_result(text: Option<&str>, maximum: usize) -> Result<&str, AmountError> {
        match text {
            None => Err(AmountError::Missing),
            Some(value) if value.len() == 0 => Err(AmountError::Empty),
            Some(value) if value.len() > maximum => Err(AmountError::TooLong),
            Some(value) => Ok(value),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == projected_row(raw, period, currency, maximum),
    (result == Err(AmountError::Missing)) == raw.amount.is_none(),
    raw.amount.is_some() ==> (
        (result == Err(AmountError::Empty)) == (raw.amount.unwrap().len() == 0)
        && (result == Err(AmountError::TooLong)) == (raw.amount.unwrap().len() > maximum)
    ),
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

#[cfg_attr(flux, flux::sig(fn(batch_size: usize) -> bool[batch_size <= 4096]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (batch_size <= 4096),))]
pub(crate) fn batch_within_limit(batch_size: usize) -> bool {
    batch_size <= MAX_CUR_BATCH_ROWS
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FieldAdmission {
    #[cfg_attr(flux, flux::variant(FieldAdmission[0]))]
    Empty,
    #[cfg_attr(flux, flux::variant(FieldAdmission[1]))]
    TooLong,
    #[cfg_attr(flux, flux::variant(FieldAdmission[2]))]
    Accepted,
}

#[cfg_attr(flux, flux::sig(fn(bytes: usize, maximum: usize) -> FieldAdmission{v:
    (v == 0 && bytes == 0) || (v == 1 && bytes > maximum) ||
    (v == 2 && bytes > 0 && bytes <= maximum)
}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == FieldAdmission::Empty) == (bytes == 0),
    (result == FieldAdmission::TooLong) == (bytes > maximum),
    (result == FieldAdmission::Accepted) == (0 < bytes <= maximum),
))]
pub(crate) fn field_admission(bytes: usize, maximum: usize) -> FieldAdmission {
    if bytes == 0 {
        FieldAdmission::Empty
    } else if bytes > maximum {
        FieldAdmission::TooLong
    } else {
        FieldAdmission::Accepted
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == required_amount_result(value, maximum),
    (result == Err(AmountError::Missing)) == value.is_none(),
    result.is_ok() ==> value == Some(result.unwrap()),
    value.is_some() ==> (
        (result.is_ok() == (0 < value.unwrap().len() <= maximum))
        && ((result == Err(AmountError::Empty)) == (value.unwrap().len() == 0))
        && ((result == Err(AmountError::TooLong)) == (value.unwrap().len() > maximum))
    ),
))]
pub(crate) fn required_amount(value: Option<&str>, maximum: usize) -> Result<&str, AmountError> {
    let Some(text) = value else {
        return Err(AmountError::Missing);
    };
    match field_admission(text.len(), maximum) {
        FieldAdmission::Accepted => Ok(text),
        FieldAdmission::Empty => Err(AmountError::Empty),
        FieldAdmission::TooLong => Err(AmountError::TooLong),
    }
}

#[cfg_attr(flux, flux::sig(fn(len: usize, separator: u8) -> bool[len == 7 && separator == 45]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == (len == 7 && separator == 45),))]
pub(crate) fn period_syntax_valid(len: usize, separator: u8) -> bool {
    len == 7 && separator == b'-'
}

#[cfg(inventory_verus)]
verus! {
    spec fn period_prefix_bound(width: int) -> int {
        if width == 0 { 0 } else if width == 1 { 9 } else if width == 2 { 99 }
        else if width == 3 { 999 } else { 9999 }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires start < end <= bytes.len(), end - start <= 4,
    ensures
        result.is_some() == decimal::decimal_digits(bytes@, start as int, end as int),
        result.is_some() ==> result->Some_0 as int == decimal::digits(bytes@, start as int, end as int)
            && result->Some_0 <= 9999,
        result.is_some() && end - start == 2 ==> result->Some_0 <= 99,
))]
pub(super) fn period_number(bytes: &[u8], start: usize, end: usize) -> Option<u16> {
    let mut i = start;
    let mut number = 0u16;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            start <= i <= end <= bytes.len(), end - start <= 4,
            decimal::decimal_digits(bytes@, start as int, i as int),
            number as int == decimal::digits(bytes@, start as int, i as int),
            number <= period_prefix_bound(i as int - start as int),
        decreases end - i,
    ))]
    while i < end {
        let byte = *bytes.get(i)?;
        if !pricing::is_ascii_digit(byte) {
            #[cfg(inventory_verus)]
            proof! { assert(!decimal::decimal_digits(bytes@, start as int, end as int)); }
            return None;
        }
        let digit = byte.checked_sub(b'0')?;
        #[cfg(inventory_verus)]
        proof! {
            assert forall|j: int| start <= j < i as int + 1 implies 48 <= #[trigger] bytes@[j] <= 57 by {
                if j < i {
                    assert(decimal::decimal_digits(bytes@, start as int, i as int));
                }
            }
            assert(10 * period_prefix_bound(i as int - start as int) + 9
                == period_prefix_bound(i as int + 1 - start as int));
            assert(decimal::digits(bytes@, start as int, i as int + 1) == number as int * 10 + digit as int);
        }
        number = number.checked_mul(10)?.checked_add(u16::from(digit))?;
        i = i.saturating_add(1);
    }
    Some(number)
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
    use super::{batch_within_limit, month_valid};

    #[kani::proof]
    fn symbolic_batch_size_gate_matches_production_limit() {
        let batch_size: usize = kani::any();
        let accepted = batch_within_limit(batch_size);
        assert_eq!(accepted, batch_size <= 4096);
        kani::cover!(
            batch_size == 4096 && accepted,
            "maximum batch size admitted"
        );
        kani::cover!(
            batch_size == 4097 && !accepted,
            "first oversized batch rejected"
        );
    }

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
