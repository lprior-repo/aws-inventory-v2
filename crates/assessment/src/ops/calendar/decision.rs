#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    spec fn spec_ascii_digit(byte: u8) -> bool {
        48u8 <= byte <= 57u8
    }

    spec fn spec_decimal_pair(tens: u8, ones: u8) -> int {
        10 * (tens as int - 48) + (ones as int - 48)
    }

    spec fn spec_month_days(year: int, month: int) -> int {
        if month == 2 {
            if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) {
                29
            } else {
                28
            }
        } else if month == 4 || month == 6 || month == 9 || month == 11 {
            30
        } else if 1 <= month <= 12 {
            31
        } else {
            0
        }
    }

    pub(crate) closed spec fn spec_iso_date(bytes: Seq<u8>) -> Option<(i32, u8, u8)> {
        if bytes.len() == 10
            && bytes[4] == 45u8 && bytes[7] == 45u8
            && spec_ascii_digit(bytes[0]) && spec_ascii_digit(bytes[1])
            && spec_ascii_digit(bytes[2]) && spec_ascii_digit(bytes[3])
            && spec_ascii_digit(bytes[5]) && spec_ascii_digit(bytes[6])
            && spec_ascii_digit(bytes[8]) && spec_ascii_digit(bytes[9])
        {
            let year = 100 * spec_decimal_pair(bytes[0], bytes[1])
                + spec_decimal_pair(bytes[2], bytes[3]);
            let month = spec_decimal_pair(bytes[5], bytes[6]);
            let day = spec_decimal_pair(bytes[8], bytes[9]);
            if 1 <= day <= spec_month_days(year, month) {
                Some((year as i32, month as u8, day as u8))
            } else {
                None
            }
        } else {
            None
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(digit => ensures
    digit.is_some() == spec_ascii_digit(byte),
    match digit {
        Some(value) => value as int == byte as int - 48,
        None => true,
    },
))]
fn decimal_digit(byte: u8) -> Option<u8> {
    if byte > b'9' {
        return None;
    }
    byte.checked_sub(b'0')
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(pair => ensures
    pair.is_some() == (spec_ascii_digit(tens) && spec_ascii_digit(ones)),
    match pair {
        Some(value) => value as int == spec_decimal_pair(tens, ones),
        None => true,
    },
))]
fn decimal_pair(tens: u8, ones: u8) -> Option<u8> {
    let resolved_tens = decimal_digit(tens)?;
    let resolved_ones = decimal_digit(ones)?;
    resolved_tens.checked_mul(10)?.checked_add(resolved_ones)
}

#[cfg_attr(flux, flux::sig(fn(year: u16, month: u8) -> Option<u8{v: 28 <= v && v <= 31}>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(limit => ensures
    match limit {
        Some(days) => 1 <= month <= 12 && days as int == spec_month_days(year as int, month as int),
        None => !(1 <= month <= 12),
    },
))]
fn days_in_month(year: u16, month: u8) -> Option<u8> {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => Some(31),
        4 | 6 | 9 | 11 => Some(30),
        2 => {
            let leap = year.checked_rem(4)? == 0
                && (year.checked_rem(100)? != 0 || year.checked_rem(400)? == 0);
            Some(if leap { 29 } else { 28 })
        }
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(parsed => ensures
    parsed == spec_iso_date(bytes@),
))]
pub(crate) fn parse_iso_date_components(bytes: &[u8]) -> Option<(i32, u8, u8)> {
    if bytes.len() != 10 || *bytes.get(4)? != b'-' || *bytes.get(7)? != b'-' {
        return None;
    }
    let century = decimal_pair(*bytes.first()?, *bytes.get(1)?)?;
    let year_of_century = decimal_pair(*bytes.get(2)?, *bytes.get(3)?)?;
    let month = decimal_pair(*bytes.get(5)?, *bytes.get(6)?)?;
    let day = decimal_pair(*bytes.get(8)?, *bytes.get(9)?)?;
    let year = u16::from(century)
        .checked_mul(100)?
        .checked_add(u16::from(year_of_century))?;
    let limit = days_in_month(year, month)?;
    if day == 0 || day > limit {
        return None;
    }
    Some((i32::from(year), month, day))
}
