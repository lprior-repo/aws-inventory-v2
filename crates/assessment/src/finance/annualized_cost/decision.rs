#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

pub(super) const FX_SCALE: i128 = 10_000_000_000;
#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
verus! {
    pub open spec fn window_months_spec(
        start_year: u16,
        start_month: u8,
        end_year: u16,
        end_month: u8,
        zero_duration: bool,
    ) -> Option<u8> {
        let start = start_year as int * 12 + start_month as int - 1;
        let end = end_year as int * 12 + end_month as int - 1;
        if zero_duration || start_month < 1 || start_month > 12 || end_month < 1 || end_month > 12
            || end < start || end - start > 11 {
            None
        } else {
            Some((end - start + 1) as u8)
        }
    }

    pub open spec fn accept_month_spec(
        coverage_complete: bool,
        has_value: bool,
        period_matches: bool,
    ) -> bool {
        coverage_complete && has_value && period_matches
    }

    pub open spec fn rate_is_positive_spec(rate_factor: i128) -> bool {
        rate_factor > 0
    }

    pub open spec fn period_count_matches_spec(length: usize, months: u8) -> bool {
        length == months as int && 1 <= months && months <= 12
    }

    pub open spec fn publication_candidate_spec(
        complete_months: usize,
        expected_months: u8,
        annualized_units: Option<i128>,
    ) -> Option<i128> {
        if complete_months == expected_months as int
            && 1 <= expected_months && expected_months <= 12 {
            annualized_units
        } else {
            None
        }
    }


    pub open spec fn i128_min_magnitude_spec() -> int {
        170141183460469231731687303715884105728int
    }

    pub open spec fn round_rational_spec(
        quotient: u128,
        remainder: u128,
        denominator: u128,
        negative: bool,
    ) -> Option<i128> {
        if denominator == 0 || remainder >= denominator {
            None
        } else {
            let half_complement = denominator - remainder;
            let rounds_up = remainder > half_complement
                || (remainder == half_complement && quotient % 2 == 1);
            if quotient == u128::MAX && rounds_up {
                None
            } else {
                let rounded = quotient as int + if rounds_up { 1int } else { 0int };
                if negative && rounded == i128_min_magnitude_spec() {
                    Some(i128::MIN)
                } else if negative && rounded <= i128::MAX as int {
                    Some((0 - rounded) as i128)
                } else if !negative && rounded <= i128::MAX as int {
                    Some(rounded as i128)
                } else {
                    None
                }
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(window_months_spec))]
#[cfg_attr(flux, flux::sig(fn(start_year: u16, start_month: u8, end_year: u16, end_month: u8, zero_duration: bool) -> Option<u8{v: 1 <= v && v <= 12}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == window_months_spec(start_year, start_month, end_year, end_month, zero_duration),))]
pub(super) fn window_months(
    start_year: u16,
    start_month: u8,
    end_year: u16,
    end_month: u8,
    zero_duration: bool,
) -> Option<u8> {
    if zero_duration || !(1..=12).contains(&start_month) || !(1..=12).contains(&end_month) {
        return None;
    }
    let start = u32::from(start_year)
        .checked_mul(12)?
        .checked_add(u32::from(start_month.checked_sub(1)?))?;
    let end = u32::from(end_year)
        .checked_mul(12)?
        .checked_add(u32::from(end_month.checked_sub(1)?))?;
    let span = end.checked_sub(start)?.checked_add(1)?;
    if span > 12 {
        return None;
    }
    u8::try_from(span).ok()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(accept_month_spec))]
#[cfg_attr(flux, flux::sig(fn(coverage_complete: bool, has_value: bool, period_matches: bool) -> bool[coverage_complete && has_value && period_matches]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == accept_month_spec(coverage_complete, has_value, period_matches),))]
pub(super) fn accept_month(coverage_complete: bool, has_value: bool, period_matches: bool) -> bool {
    coverage_complete && has_value && period_matches
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(rate_is_positive_spec))]
#[cfg_attr(flux, flux::sig(fn(rate_factor: i128) -> bool[rate_factor > 0]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == rate_is_positive_spec(rate_factor),))]
pub(super) fn rate_is_positive(rate_factor: i128) -> bool {
    rate_factor > 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(period_count_matches_spec)
)]
#[cfg_attr(flux, flux::sig(fn(length: usize, months: u8) -> bool[length == months as int && 1 <= months && months <= 12]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == period_count_matches_spec(length, months),))]
pub(super) fn period_count_matches(length: usize, months: u8) -> bool {
    months > 0 && months <= 12 && length == usize::from(months)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(publication_candidate_spec)
)]
#[cfg_attr(flux, flux::sig(fn(complete_months: usize, expected_months: u8, annualized_units: Option<i128>) -> Option<i128))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == publication_candidate_spec(complete_months, expected_months, annualized_units),
))]
pub(super) fn publication_candidate(
    complete_months: usize,
    expected_months: u8,
    annualized_units: Option<i128>,
) -> Option<i128> {
    if period_count_matches(complete_months, expected_months) {
        annualized_units
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(round_rational_spec))]
#[cfg_attr(flux, flux::sig(fn(quotient: u128, remainder: u128, denominator: u128, negative: bool) -> Option<i128{v: if negative { -((i128::MAX as int) + 1) <= v as int && v as int <= 0 } else { 0 <= v as int && v as int <= i128::MAX as int }}>))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == round_rational_spec(quotient, remainder, denominator, negative),))]
pub(super) fn round_rational(
    quotient: u128,
    remainder: u128,
    denominator: u128,
    negative: bool,
) -> Option<i128> {
    if denominator == 0 || remainder >= denominator {
        return None;
    }
    let half_complement = denominator.checked_sub(remainder)?;
    let round_up = remainder > half_complement
        || (remainder == half_complement && quotient.checked_rem(2)? == 1);
    let rounded = if round_up {
        if quotient == u128::MAX {
            return None;
        }
        quotient.checked_add(1)?
    } else {
        quotient
    };
    if negative {
        let min_magnitude = 170_141_183_460_469_231_731_687_303_715_884_105_728_u128;
        if rounded == min_magnitude {
            Some(i128::MIN)
        } else if rounded < min_magnitude {
            Some(0_i128.checked_sub(i128::try_from(rounded).ok()?)?)
        } else {
            None
        }
    } else {
        i128::try_from(rounded).ok()
    }
}
