#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;
use crate::prices::p01::PriceError;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int + right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int + right as int,
))]
pub fn checked_add(left: i128, right: i128) -> Option<i128> {
    left.checked_add(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int + right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int + right as int,
))]
pub fn checked_signed_sum(charges: i128, credits: i128) -> Result<i128, PriceError> {
    charges.checked_add(credits).ok_or(PriceError::Overflow)
}

#[cfg_attr(inventory_verus, verus_verify)]
pub fn accumulate_signed(charges: i128, credits: i128, amount: i128) -> Option<(i128, i128)> {
    if amount > 0 {
        Some((checked_add(charges, amount)?, credits))
    } else if amount < 0 {
        Some((charges, checked_add(credits, amount)?))
    } else {
        Some((charges, credits))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(ordered_ids: &[(usize, &str)], index: usize) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (index > 0 && index < ordered_ids.len()
        && ordered_ids@[index as int - 1].1@ == ordered_ids@[index as int].1@),
))]
pub fn adjacent_duplicate_id(ordered_ids: &[(usize, &str)], index: usize) -> bool {
    let Some(previous) = index.checked_sub(1) else {
        return false;
    };
    let (Some((_, previous_id)), Some((_, current_id))) =
        (ordered_ids.get(previous), ordered_ids.get(index))
    else {
        return false;
    };
    previous_id == current_id
}
