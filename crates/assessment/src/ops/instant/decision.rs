#[cfg(inventory_verus)]
use vstd::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
pub(super) enum EpochConversionError {
    #[cfg_attr(flux, flux::variant(EpochConversionError[0]))]
    Submillisecond,
    #[cfg_attr(flux, flux::variant(EpochConversionError[1]))]
    BeforeEpoch,
    #[cfg_attr(flux, flux::variant(EpochConversionError[2]))]
    OutOfRange,
}

#[cfg_attr(flux, flux::sig(
    fn(nanoseconds: i128) -> Result<i64, EpochConversionError>[
        if nanoseconds % 1_000_000 != 0 {
            result is Err && result->Err_0 is EpochConversionError[0]
        } else if nanoseconds / 1_000_000 < -9_223_372_036_854_775_808 {
            result is Err && result->Err_0 is EpochConversionError[2]
        } else if nanoseconds / 1_000_000 > 9_223_372_036_854_775_807 {
            result is Err && result->Err_0 is EpochConversionError[2]
        } else if nanoseconds / 1_000_000 < 0 {
            result is Err && result->Err_0 is EpochConversionError[1]
        } else {
            result is Ok && result->Ok_0 == nanoseconds / 1_000_000
        }
    ]
))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    if nanoseconds % 1_000_000 != 0 {
        result == Err(EpochConversionError::Submillisecond)
    } else if nanoseconds / 1_000_000 < -9_223_372_036_854_775_808 {
        result == Err(EpochConversionError::OutOfRange)
    } else if nanoseconds / 1_000_000 > 9_223_372_036_854_775_807 {
        result == Err(EpochConversionError::OutOfRange)
    } else if nanoseconds / 1_000_000 < 0 {
        result == Err(EpochConversionError::BeforeEpoch)
    } else {
        match result {
            Ok(milliseconds) => milliseconds as int == nanoseconds / 1_000_000,
            Err(_) => false,
        }
    },
))]
pub fn checked_epoch_nanos_to_millis(nanoseconds: i128) -> Result<i64, EpochConversionError> {
    const NANOS_PER_MILLI: i128 = 1_000_000;

    let remainder = match nanoseconds.checked_rem(NANOS_PER_MILLI) {
        Some(remainder) => remainder,
        None => return Err(EpochConversionError::OutOfRange),
    };
    if remainder != 0 {
        return Err(EpochConversionError::Submillisecond);
    }
    let milliseconds = match nanoseconds.checked_div(NANOS_PER_MILLI) {
        Some(milliseconds) => milliseconds,
        None => return Err(EpochConversionError::OutOfRange),
    };
    let converted_milliseconds = match i64::try_from(milliseconds) {
        Ok(resolved_milliseconds) => resolved_milliseconds,
        Err(_) => return Err(EpochConversionError::OutOfRange),
    };
    if converted_milliseconds < 0 {
        return Err(EpochConversionError::BeforeEpoch);
    }
    Ok(converted_milliseconds)
}

#[cfg_attr(flux, flux::sig(fn(byte_len: usize) -> bool[byte_len <= 256]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (byte_len <= 256),
))]
pub fn within_input_bound(byte_len: usize) -> bool {
    byte_len <= 256
}

#[cfg_attr(flux, flux::sig(fn(fraction_digits: usize) -> bool[fraction_digits <= 3]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (fraction_digits <= 3),
))]
pub fn has_millisecond_precision(fraction_digits: usize) -> bool {
    fraction_digits <= 3
}

#[cfg(kani)]
mod verification {
    use super::{
        EpochConversionError, checked_epoch_nanos_to_millis, has_millisecond_precision,
        within_input_bound,
    };

    #[kani::proof]
    fn epoch_conversion_checks_exact_millisecond_boundaries() {
        let nanoseconds: i128 = kani::any();
        kani::cover!(nanoseconds == -9_223_372_036_854_775_809_000_000_i128);
        kani::cover!(nanoseconds == -9_223_372_036_854_775_808_000_000_i128);
        kani::cover!(nanoseconds == -1_000_000);
        kani::cover!(nanoseconds == -1);
        kani::cover!(nanoseconds == 0);
        kani::cover!(nanoseconds == 999_999);
        kani::cover!(nanoseconds == 1_000_000);
        kani::cover!(nanoseconds == 9_223_372_036_854_775_807_000_000_i128);
        kani::cover!(nanoseconds == 9_223_372_036_854_775_808_000_000_i128);
        let expected = match nanoseconds.checked_rem(1_000_000) {
            Some(remainder) if remainder != 0 => Err(EpochConversionError::Submillisecond),
            Some(_) => match nanoseconds.checked_div(1_000_000) {
                Some(milliseconds) => match i64::try_from(milliseconds) {
                    Ok(milliseconds) if milliseconds < 0 => Err(EpochConversionError::BeforeEpoch),
                    Ok(milliseconds) => Ok(milliseconds),
                    Err(_) => Err(EpochConversionError::OutOfRange),
                },
                None => Err(EpochConversionError::OutOfRange),
            },
            None => Err(EpochConversionError::OutOfRange),
        };
        assert_eq!(checked_epoch_nanos_to_millis(nanoseconds), expected);
    }

    #[kani::proof]
    fn input_bound_accepts_inclusive_max_and_rejects_adjacent_value() {
        let byte_len: usize = kani::any();
        kani::cover!(byte_len == 256, "maximum timestamp size reachable");
        kani::cover!(byte_len == 257, "first oversized timestamp reachable");
        assert_eq!(within_input_bound(byte_len), byte_len <= 256);
    }

    #[kani::proof]
    fn precision_limit_accepts_three_digits_and_rejects_four() {
        let fraction_digits: usize = kani::any();
        kani::cover!(fraction_digits == 3, "millisecond precision reachable");
        kani::cover!(fraction_digits == 4, "submillisecond precision reachable");
        assert_eq!(
            has_millisecond_precision(fraction_digits),
            fraction_digits <= 3
        );
    }
}
