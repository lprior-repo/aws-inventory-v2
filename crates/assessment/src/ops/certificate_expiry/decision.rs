#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::{prelude::*, utf8::encode_utf8};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(is_known: bool))]
pub enum Expiry<T> {
    #[cfg_attr(flux, flux::variant((T) -> Expiry<T>[true]))]
    Known(T),
    #[cfg_attr(flux, flux::variant(Expiry<T>[false]))]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
pub enum ParsedExpiry<T, E> {
    #[cfg_attr(flux, flux::variant(ParsedExpiry<T, E>[0]))]
    Missing,
    #[cfg_attr(flux, flux::variant((T) -> ParsedExpiry<T, E>[1]))]
    Valid(T),
    #[cfg_attr(flux, flux::variant((E) -> ParsedExpiry<T, E>[2]))]
    Invalid(E),
}

#[cfg_attr(flux, flux::sig(fn(length: usize, maximum: usize) -> bool[0 < length && length <= maximum]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (0 < length && length <= maximum),
))]
fn admitted_length(length: usize, maximum: usize) -> bool {
    length != 0 && length <= maximum
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    {
        let bytes = encode_utf8(identifier@).len();
        if bytes == 0 {
            result == Err(empty)
        } else if bytes > maximum {
            result == Err(too_long)
        } else {
            match result {
                Ok(value) => value@ == identifier@,
                Err(_) => false,
            }
        }
    },
))]
pub(crate) fn validate_identifier<E>(
    identifier: String,
    maximum: usize,
    empty: E,
    too_long: E,
) -> Result<String, E> {
    let text = identifier.as_str();
    let encoded = text.as_bytes();
    let bytes = encoded.len();
    if admitted_length(bytes, maximum) {
        Ok(identifier)
    } else if bytes == 0 {
        Err(empty)
    } else {
        Err(too_long)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(
        fn<T, E>(Result<T, E>[@valid]) -> ParsedExpiry<T, E>[if valid { 1 } else { 2 }]
    )
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match parsed {
        Ok(instant) => ParsedExpiry::Valid(instant),
        Err(error) => ParsedExpiry::Invalid(error),
    },
))]
pub fn classify_present<T, E>(parsed: Result<T, E>) -> ParsedExpiry<T, E> {
    match parsed {
        Ok(instant) => ParsedExpiry::Valid(instant),
        Err(error) => ParsedExpiry::Invalid(error),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn<T, E>(ParsedExpiry<T, E>[@state]) -> Result<Expiry<T>[state == 1], E>[state != 2])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match parsed {
        ParsedExpiry::Missing => Ok(Expiry::Unknown),
        ParsedExpiry::Valid(instant) => Ok(Expiry::Known(instant)),
        ParsedExpiry::Invalid(error) => Err(error),
    },
))]
pub fn resolve<T, E>(parsed: ParsedExpiry<T, E>) -> Result<Expiry<T>, E> {
    match parsed {
        ParsedExpiry::Missing => Ok(Expiry::Unknown),
        ParsedExpiry::Valid(instant) => Ok(Expiry::Known(instant)),
        ParsedExpiry::Invalid(error) => Err(error),
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn exact_epoch_millis_result(nanoseconds: i128) -> Option<i64> {
        let millis = nanoseconds as int / 1_000_000;
        if nanoseconds < 0 || nanoseconds as int % 1_000_000 != 0 || millis > i64::MAX as int {
            None
        } else {
            Some(millis as i64)
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == exact_epoch_millis_result(nanoseconds),
))]
#[cfg_attr(flux, flux::sig(fn(nanoseconds: i128) -> Option<i64>[
    0 <= nanoseconds && nanoseconds % 1_000_000 == 0
        && nanoseconds / 1_000_000 <= 9_223_372_036_854_775_807
]))]
pub(crate) fn exact_epoch_millis(nanoseconds: i128) -> Option<i64> {
    i64::try_from(exact_millisecond_quotient(nanoseconds)?).ok()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Some(value) => 0 <= value <= i64::MAX && value == nanoseconds as int / 1_000_000
            && exact_epoch_millis_result(nanoseconds) == Some(value as i64),
        None => exact_epoch_millis_result(nanoseconds) == None,
    },
))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(nanoseconds: i128) -> Option<i128{v: v == nanoseconds / 1_000_000 && 0 <= v && v <= 9_223_372_036_854_775_807}>[
    0 <= nanoseconds && nanoseconds % 1_000_000 == 0
        && nanoseconds / 1_000_000 <= 9_223_372_036_854_775_807
]))]
fn exact_millisecond_quotient(nanoseconds: i128) -> Option<i128> {
    const NANOS_PER_MILLI: i128 = 1_000_000;

    if nanoseconds < 0 || nanoseconds % NANOS_PER_MILLI != 0 {
        return None;
    }
    let millis = nanoseconds / NANOS_PER_MILLI;
    if millis > 9_223_372_036_854_775_807 {
        return None;
    }
    Some(millis)
}

#[cfg(kani)]
mod verification {
    use super::{Expiry, ParsedExpiry, classify_present, exact_epoch_millis, resolve};

    #[kani::proof]
    fn utc_nanosecond_conversion_preserves_exact_millisecond_boundaries() {
        let case: u8 = kani::any();
        let (nanos, expected) = match case {
            0 => (-1_000_000, None),
            1 => (-1, None),
            2 => (0, Some(0)),
            3 => (999_999, None),
            4 => (1_000_000, Some(1)),
            5 => (9_223_372_036_854_775_807_000_000, Some(i64::MAX)),
            6 => (9_223_372_036_854_775_807_000_001, None),
            _ => (9_223_372_036_854_775_808_000_000, None),
        };
        kani::cover!(case == 2);
        kani::cover!(case == 3);
        kani::cover!(case == 5);
        kani::cover!(case == 6);
        kani::cover!(case == 7);
        assert_eq!(exact_epoch_millis(nanos), expected);
    }

    #[kani::proof]
    fn optional_expiry_resolution_preserves_missing_value_or_rejection() {
        let parsed: Option<Result<u64, u8>> = kani::any();
        let resolved = resolve(parsed.map_or(ParsedExpiry::Missing, classify_present));
        kani::cover!(parsed.is_none());
        kani::cover!(matches!(parsed, Some(Ok(_))));
        kani::cover!(matches!(parsed, Some(Err(_))));
        match (parsed, resolved) {
            (None, Ok(Expiry::Unknown)) => {}
            (Some(Ok(value)), Ok(Expiry::Known(instant))) => assert_eq!(value, instant),
            (Some(Err(expected)), Err(actual)) => assert_eq!(expected, actual),
            _ => assert!(false),
        }
    }
}
