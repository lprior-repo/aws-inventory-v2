use super::super::p01::PriceDate;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(total: usize, amount: usize, limit: usize) -> Option<usize{v: v == total + amount && v <= limit}>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(next => ensures
    next == if total + amount <= limit { Some((total + amount) as usize) } else { None },
))]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Strict Flux and Verus prove total <= limit before subtraction and total + amount <= limit before addition"
)]
pub(crate) fn charge_within(total: usize, amount: usize, limit: usize) -> Option<usize> {
    if total > limit || amount > limit - total {
        None
    } else {
        Some(total + amount)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PriceInstant {
    pub(super) date: PriceDate,
    pub(super) second: u32,
}

#[cfg(inventory_verus)]
verus! {
    impl PriceInstant {
        pub closed spec fn parts(&self) -> ((u16, u8, u8), u32) {
            (self.date.parts(), self.second)
        }
        pub closed spec fn ordered_key(&self) -> int {
            self.date.ordered_key() * 86400 + self.second
        }
    }

    pub(super) proof fn same_instant(left: PriceInstant, right: PriceInstant)
        requires left.date.parts() == right.date.parts(), left.second == right.second,
        ensures left.parts() == right.parts(), left.ordered_key() == right.ordered_key(),
    {}
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(key => ensures key == instant.ordered_key(),))]
pub(super) fn date_key(instant: PriceInstant) -> u64 {
    let date = instant.date;
    u64::from(date.year())
        .saturating_mul(10_000)
        .saturating_add(u64::from(date.month()).saturating_mul(100))
        .saturating_add(u64::from(date.day()))
        .saturating_mul(86_400)
        .saturating_add(u64::from(instant.second))
}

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
pub(crate) struct EffectiveDates<D> {
    starts_on: D,
    ends_before: Option<D>,
}

#[cfg(inventory_verus)]
verus! {
    impl<D> EffectiveDates<D> {
        pub(crate) closed spec fn bounds(&self) -> (D, Option<D>) {
            (self.starts_on, self.ends_before)
        }
    }
}

impl<D: Copy> EffectiveDates<D> {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(date => ensures date == self.bounds().0))]
    pub(crate) const fn starts_on(&self) -> D {
        self.starts_on
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(date => ensures date == self.bounds().1))]
    pub(crate) const fn ends_before(&self) -> Option<D> {
        self.ends_before
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(dates => ensures
    dates.bounds() == (starts_on, None),
))]
pub(crate) fn retain_start<D>(starts_on: D) -> EffectiveDates<D> {
    EffectiveDates {
        starts_on,
        ends_before: None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(_ => ensures
    final(rows)@ == old(rows)@.push(row),
))]
pub(crate) fn append_exact<T>(rows: &mut Vec<T>, row: T) {
    rows.push(row);
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(outcome => ensures
    match candidate {
        Ok(index) => outcome == Ok(()) && *final(active) == Some(index),
        Err(error) => outcome == Err(error) && *final(active) == *old(active),
    },
))]
pub(crate) fn publish_validated<T, E>(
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(outcome => ensures
    match parsed {
        Ok(index) => outcome == Ok(()) && *final(active) == Some(index),
        Err(error) => outcome == Err(error) && *final(active) == *old(active),
    },
))]
pub(crate) fn publish_price_index_parse(
    active: &mut Option<super::PriceIndex>,
    parsed: Result<super::PriceIndex, super::OfferListError>,
) -> Result<(), super::OfferListError> {
    publish_validated(active, parsed)
}

#[cfg_attr(
    flux,
    flux::sig(fn(date: u64, starts_on: u64, ends_before: u64) -> bool[date >= starts_on && (ends_before == 0 || date < ends_before)])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(contains => ensures
    contains == ((starts_on <= date) && (ends_before == 0 || date < ends_before)),
))]
pub(crate) fn date_in_interval(date: u64, starts_on: u64, ends_before: u64) -> bool {
    if date < starts_on {
        return false;
    }
    ends_before == 0 || date < ends_before
}

#[cfg_attr(flux, flux::sig(fn(earlier: u64, later: u64) -> bool[earlier < later]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(ordered => ensures ordered == (earlier < later),))]
pub(crate) fn date_precedes(earlier: u64, later: u64) -> bool {
    earlier < later
}

#[cfg_attr(flux, flux::sig(fn(earlier: u64, later: u64) -> Option<u64{v: v == later && earlier < v}>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(boundary => ensures
    boundary == if earlier < later { Some(later) } else { None },
))]
pub(crate) fn effective_interval_end(earlier: u64, later: u64) -> Option<u64> {
    if date_precedes(earlier, later) {
        Some(later)
    } else {
        None
    }
}

#[cfg_attr(flux, flux::sig(fn(prior_begin: i128, prior_end_is_infinite: bool, prior_end: i128, next_begin: i128, next_end_is_infinite: bool, next_end: i128) -> bool[(prior_end_is_infinite || next_begin < prior_end) && (next_end_is_infinite || prior_begin < next_end)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(overlaps => ensures
    overlaps == ((prior_end_is_infinite || next_begin < prior_end)
        && (next_end_is_infinite || prior_begin < next_end)),
))]
pub(crate) fn tier_ranges_overlap(
    prior_begin: i128,
    prior_end_is_infinite: bool,
    prior_end: i128,
    next_begin: i128,
    next_end_is_infinite: bool,
    next_end: i128,
) -> bool {
    (prior_end_is_infinite || next_begin < prior_end)
        && (next_end_is_infinite || prior_begin < next_end)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct TierRange {
    pub(super) begin: i128,
    pub(super) end: Option<i128>,
}

impl TierRange {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == ((self.end.is_none() || other.begin < self.end.unwrap())
            && (other.end.is_none() || self.begin < other.end.unwrap())),
    ))]
    pub(super) fn overlaps(self, other: Self) -> bool {
        tier_ranges_overlap(
            self.begin,
            self.end.is_none(),
            self.end.unwrap_or_default(),
            other.begin,
            other.end.is_none(),
            other.end.unwrap_or_default(),
        )
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (prior_index < old(rates)@.len()),
    result == if prior_index < old(rates)@.len() {
        Some(
            (prior.end.is_none() || next.begin < prior.end.unwrap())
                && (next.end.is_none() || prior.begin < next.end.unwrap())
                && old(rates)@[prior_index as int].effective.dates.bounds().0.ordered_key()
                    < successor.ordered_key(),
        )
    } else {
        None
    },
    final(rates)@.len() == old(rates)@.len(),
    forall |index: int| 0 <= index < old(rates)@.len() && index != prior_index as int
        ==> final(rates)@[index] == old(rates)@[index],
    result == Some(true) ==> final(rates)@[prior_index as int].effective.dates.bounds()
        == (old(rates)@[prior_index as int].effective.dates.bounds().0, Some(successor)),
    result == Some(false) ==> final(rates)@[prior_index as int] == old(rates)@[prior_index as int],
))]
pub(super) fn close_rate_successor(
    rates: &mut [super::IndexedRate],
    prior_index: usize,
    prior: TierRange,
    next: TierRange,
    successor: PriceInstant,
) -> Option<bool> {
    let rate = rates.get_mut(prior_index)?;
    Some(prior.overlaps(next) && close_interval(&mut rate.effective.dates, successor))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(updated => ensures
    updated == (old(dates).bounds().0.ordered_key() < successor.ordered_key()),
    final(dates).bounds() == if old(dates).bounds().0.ordered_key() < successor.ordered_key() {
        (old(dates).bounds().0, Some(successor))
    } else {
        old(dates).bounds()
    },
))]
pub(crate) fn close_interval(
    dates: &mut EffectiveDates<PriceInstant>,
    successor: PriceInstant,
) -> bool {
    match effective_interval_end(date_key(dates.starts_on), date_key(successor)) {
        Some(_) => {
            dates.ends_before = Some(successor);
            true
        }
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(begin: i128, end_is_infinite: bool, end: i128) -> bool[begin >= 0 && (end_is_infinite || (end >= 0 && begin < end))]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (begin >= 0 && (end_is_infinite || (end >= 0 && begin < end))),
))]
pub(crate) fn tier_bounds_valid(begin: i128, end_is_infinite: bool, end: i128) -> bool {
    begin >= 0 && (end_is_infinite || (end >= 0 && begin < end))
}

#[cfg_attr(flux, flux::sig(fn(amount: i128) -> bool[amount >= 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (amount >= 0),
))]
pub(crate) fn price_amount_valid(amount: i128) -> bool {
    amount >= 0
}
