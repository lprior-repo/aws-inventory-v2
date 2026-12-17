#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(partition_accepts: bool, is_regional: bool) -> bool[partition_accepts && is_regional]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (partition_accepts && is_regional),
))]
pub(crate) fn scope_admitted(partition_accepts: bool, is_regional: bool) -> bool {
    partition_accepts && is_regional
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(product_matches: bool) -> bool[product_matches]))]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures matches == product_matches))]
pub(crate) fn regional_offer_matches(product_matches: bool) -> bool {
    product_matches
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct EffectiveDates<D> {
    starts_on: D,
    ends_before: Option<D>,
}

#[cfg(inventory_verus)]
verus! {
    impl<D> EffectiveDates<D> {
        pub(super) closed spec fn bounds(&self) -> (D, Option<D>) {
            (self.starts_on, self.ends_before)
        }
    }
}

impl<D: Copy> EffectiveDates<D> {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(date => ensures date == self.bounds().0))]
    pub(super) const fn starts_on(&self) -> D {
        self.starts_on
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(date => ensures date == self.bounds().1))]
    pub(super) const fn ends_before(&self) -> Option<D> {
        self.ends_before
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(dates => ensures
    dates.bounds() == (starts_on, None),
))]
pub(super) fn retain_start<D>(starts_on: D) -> EffectiveDates<D> {
    EffectiveDates {
        starts_on,
        ends_before: None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(_ => ensures
    final(rows)@ == old(rows)@.push(row),
))]
pub(super) fn append_exact<T>(rows: &mut Vec<T>, row: T) {
    rows.push(row);
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(outcome => ensures
    match candidate {
        Ok(index) => outcome == Ok(()) && *final(active) == Some(index),
        Err(error) => outcome == Err(error) && *final(active) == *old(active),
    },
))]
pub(super) fn publish_validated<T, E>(
    active: &mut Option<T>,
    candidate: Result<T, E>,
) -> Result<(), E> {
    match candidate {
        Ok(index) => {
            *active = Some(index);
            Ok(())
        }
        Err(error) => Err(error),
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(date: u32, starts_on: u32, ends_before: u32) -> bool[date >= starts_on && (ends_before == 0 || date < ends_before)])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(contains => ensures
    contains == ((starts_on <= date) && (ends_before == 0 || date < ends_before)),
))]
pub(crate) fn date_in_interval(date: u32, starts_on: u32, ends_before: u32) -> bool {
    if date < starts_on {
        return false;
    }
    ends_before == 0 || date < ends_before
}

#[cfg_attr(flux, flux::sig(fn(earlier: u32, later: u32) -> bool[earlier < later]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(ordered => ensures ordered == (earlier < later),))]
pub(crate) fn date_precedes(earlier: u32, later: u32) -> bool {
    earlier < later
}

#[cfg_attr(flux, flux::sig(fn(earlier: u32, later: u32) -> Option<u32[later]>[earlier < later]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(boundary => ensures
    boundary == if earlier < later { Some(later) } else { None },
))]
pub(crate) fn effective_interval_end(earlier: u32, later: u32) -> Option<u32> {
    if date_precedes(earlier, later) {
        Some(later)
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(updated => ensures
    updated == (earlier < later),
    final(dates).bounds() == if earlier < later {
        (old(dates).bounds().0, Some(successor))
    } else {
        old(dates).bounds()
    },
))]
pub(super) fn close_interval<D>(
    dates: &mut EffectiveDates<D>,
    earlier: u32,
    later: u32,
    successor: D,
) -> bool {
    match effective_interval_end(earlier, later) {
        Some(_) => {
            dates.ends_before = Some(successor);
            true
        }
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(begin: u64, end_is_infinite: bool, end: u64) -> bool[begin < end || end_is_infinite]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (begin < end || end_is_infinite),
))]
pub(crate) fn tier_bounds_valid(begin: u64, end_is_infinite: bool, end: u64) -> bool {
    end_is_infinite || begin < end
}

#[cfg_attr(flux, flux::sig(fn(amount: i128) -> bool[amount >= 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (amount >= 0),
))]
pub(crate) fn price_amount_valid(amount: i128) -> bool {
    amount >= 0
}

