use super::p01::Currency;
use super::p02::{IndexedRate, PriceIndex, PriceInstant, SkuOffer};
use inventory_core::inventory::Region;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RateResolveError {
    RegionMismatch,
    Unpriced,
    Ambiguous,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateQuery<'a> {
    pub region: &'a Region,
    pub sku: &'a str,
    pub dimensions: &'a [(&'a str, &'a str)],
    pub term_type: &'a str,
    pub dimension_code: &'a str,
    pub currency: Currency,
    pub at: PriceInstant,
    pub tier: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct ResolvedRate<'a> {
    source: &'a PriceIndex,
    offer: &'a SkuOffer,
    rate: &'a IndexedRate,
}

impl<'a> ResolvedRate<'a> {
    pub const fn source(self) -> &'a PriceIndex {
        self.source
    }

    pub const fn offer(self) -> &'a SkuOffer {
        self.offer
    }

    pub const fn rate(self) -> &'a IndexedRate {
        self.rate
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(outcome => ensures
    match outcome {
        Ok(resolved) => {
            index.region() == query.region
                && index.sku(query.sku, query.dimensions).is_some()
                && resolved.source == index
                && resolved.offer == index.sku(query.sku, query.dimensions).unwrap()
                && rate_matches(resolved.rate, query)
                && exists|selected: int| {
                    0 <= selected < resolved.offer.rates()@.len()
                        && resolved.offer.rates()@[selected] == *resolved.rate
                        && forall|position: int|
                            0 <= position < resolved.offer.rates()@.len()
                                && rate_matches(&resolved.offer.rates()@[position], query)
                                ==> position == selected
                }
        },
        Err(RateResolveError::RegionMismatch) => index.region() != query.region,
        Err(RateResolveError::Unpriced) => {
            index.region() == query.region
                && match index.sku(query.sku, query.dimensions) {
                    None => true,
                    Some(offer) => forall|position: int|
                        0 <= position < offer.rates()@.len()
                            ==> !rate_matches(&offer.rates()@[position], query),
                }
        },
        Err(RateResolveError::Ambiguous) => {
            index.region() == query.region
                && match index.sku(query.sku, query.dimensions) {
                    None => false,
                    Some(offer) => exists|left: int, right: int|
                        0 <= left < right < offer.rates()@.len()
                            && rate_matches(&offer.rates()@[left], query)
                            && rate_matches(&offer.rates()@[right], query),
                }
        },
    }
))]
pub fn resolve_rate<'a>(
    index: &'a PriceIndex,
    query: RateQuery<'_>,
) -> Result<ResolvedRate<'a>, RateResolveError> {
    if index.region() != query.region {
        return Err(RateResolveError::RegionMismatch);
    }
    let offer = index
        .sku(query.sku, query.dimensions)
        .ok_or(RateResolveError::Unpriced)?;
    let rates = offer.rates();
    let mut position = 0usize;
    let mut selected = None;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            position <= rates.len(),
            selected.is_some() ==> selected.unwrap() < position,
            selected.is_some() ==> rate_matches(&rates@[selected.unwrap() as int], query),
            forall|candidate: int| 0 <= candidate < position
                && rate_matches(&rates@[candidate], query)
                ==> selected == Some(candidate as usize),
            selected.is_none() ==> forall|candidate: int| 0 <= candidate < position
                ==> !rate_matches(&rates@[candidate], query),
        decreases rates.len() - position,
    ))]
    while position < rates.len() {
        let Some(rate) = rates.get(position) else {
            return Err(RateResolveError::Unpriced);
        };
        let matches = rate_matches(rate, query);
        if candidate_conflicts(selected.is_some(), matches) {
            return Err(RateResolveError::Ambiguous);
        }
        if matches {
            selected = Some(position);
        }
        position = position.saturating_add(1);
    }
    let Some(position) = selected else {
        return Err(RateResolveError::Unpriced);
    };
    let Some(rate) = rates.get(position) else {
        return Err(RateResolveError::Unpriced);
    };
    Ok(ResolvedRate {
        source: index,
        offer,
        rate,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == (
        rate.term_type() == query.term_type
            && rate.dimension_code() == query.dimension_code
            && rate.amount().currency() == query.currency
            && effective_window_contains(
                rate.effective_interval().starts_at(),
                rate.effective_interval().ends_at(),
                query.at,
            )
            && tier_range_contains(rate.begin_range(), rate.end_range(), query.tier)
    ),
))]
fn rate_matches(rate: &IndexedRate, query: RateQuery<'_>) -> bool {
    if rate.term_type() != query.term_type
        || rate.dimension_code() != query.dimension_code
        || rate.amount().currency() != query.currency
        || !effective_window_contains(
            rate.effective_interval().starts_at(),
            rate.effective_interval().ends_at(),
            query.at,
        )
    {
        return false;
    }
    tier_range_contains(rate.begin_range(), rate.end_range(), query.tier)
}

#[cfg_attr(flux, flux::sig(fn(begin: u64, end_is_infinite: bool, end: u64, tier: u64) -> bool[begin <= tier && (end_is_infinite || tier < end)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(contains => ensures
    contains == (begin <= tier && (end_is_infinite || tier < end)),
))]
fn tier_bounds_contain(begin: u64, end_is_infinite: bool, end: u64, tier: u64) -> bool {
    if tier < begin {
        return false;
    }
    end_is_infinite || tier < end
}

#[cfg_attr(inventory_verus, verus_verify)]
fn tier_range_contains(begin: &str, end: &str, tier: u64) -> bool {
    let Ok(begin) = begin.parse::<u64>() else {
        return false;
    };
    if end == "Inf" {
        return tier_bounds_contain(begin, true, 0, tier);
    }
    let Ok(end) = end.parse::<u64>() else {
        return false;
    };
    tier_bounds_contain(begin, false, end, tier)
}

#[cfg_attr(flux, flux::sig(fn(already_selected: bool, candidate_matches: bool) -> bool[already_selected && candidate_matches]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(conflict => ensures
    conflict == (already_selected && candidate_matches),
))]
fn candidate_conflicts(already_selected: bool, candidate_matches: bool) -> bool {
    already_selected && candidate_matches
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(contains => ensures
    contains == (at >= starts_on && match ends_before {
        Some(end) => at < end,
        None => true,
    }),
))]
fn effective_window_contains(
    starts_on: PriceInstant,
    ends_before: Option<PriceInstant>,
    at: PriceInstant,
) -> bool {
    if at < starts_on {
        return false;
    }
    match ends_before {
        Some(end) => at < end,
        None => true,
    }
}

#[cfg(kani)]
mod kani_proofs;
