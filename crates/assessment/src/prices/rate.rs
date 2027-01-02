use super::p01::Currency;
use super::p02::{IndexedRate, PriceIndex, PriceInstant, RateMetadata, SkuOffer};
use inventory_core::inventory::Region;

mod decision;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RateResolveError {
    RegionMismatch,
    Unpriced,
    Ambiguous,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RateUnpricedReason {
    SkuAbsent,
    UnknownDimension,
    TermAbsent,
    CurrencyAbsent,
    EffectiveDateAbsent,
    TierAbsent,
    NoMatchingRate,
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

record! {
    #[derive(Clone, Copy, Debug)]
    pub struct ResolvedRate<'a> {
        source: &'a PriceIndex => const_take,
        offer: &'a SkuOffer => const_take,
        rate: &'a IndexedRate => const_take,
        metadata: RateMetadata<'a> => const_take,
    }
}

impl<'a> ResolvedRate<'a> {
    pub(crate) fn sibling_at(anchor: Self, position: usize) -> Option<Self> {
        if !offer_is_owned(anchor.source, anchor.offer) {
            return None;
        }
        let rate = anchor.offer.rates().get(position)?;
        let metadata = anchor.offer.rate_metadata(position)?;
        Some(Self {
            source: anchor.source,
            offer: anchor.offer,
            rate,
            metadata,
        })
    }
}

fn offer_is_owned(source: &PriceIndex, offer: &SkuOffer) -> bool {
    let Ok(position) = source
        .products()
        .binary_search_by(|candidate| candidate.sku().cmp(offer.sku()))
    else {
        return false;
    };
    source
        .products()
        .get(position)
        .is_some_and(|candidate| std::ptr::eq(candidate, offer))
}

pub(crate) fn classify_unpriced(index: &PriceIndex, query: RateQuery<'_>) -> RateUnpricedReason {
    let Some(offer) = index.sku(query.sku, query.dimensions) else {
        return absent_sku_reason(index, query.sku);
    };
    let mut has_dimension = false;
    let mut has_term = false;
    let mut has_currency = false;
    let mut has_effective_date = false;
    for rate in offer.rates() {
        if rate.dimension_code() != query.dimension_code {
            continue;
        }
        has_dimension = true;
        if rate.term_type() != query.term_type {
            continue;
        }
        has_term = true;
        if rate.amount().currency() != query.currency {
            continue;
        }
        has_currency = true;
        if !effective_window_contains(
            rate.effective_interval().starts_at(),
            rate.effective_interval().ends_at(),
            query.at,
        ) {
            continue;
        }
        has_effective_date = true;
        if tier_range_contains(rate.begin_range(), rate.end_range(), query.tier) {
            return RateUnpricedReason::NoMatchingRate;
        }
    }
    if !has_dimension {
        return RateUnpricedReason::UnknownDimension;
    }
    if !has_term {
        return RateUnpricedReason::TermAbsent;
    }
    if !has_currency {
        return RateUnpricedReason::CurrencyAbsent;
    }
    if !has_effective_date {
        return RateUnpricedReason::EffectiveDateAbsent;
    }
    RateUnpricedReason::TierAbsent
}

fn absent_sku_reason(index: &PriceIndex, sku: &str) -> RateUnpricedReason {
    if index
        .products()
        .binary_search_by(|offer| offer.sku().cmp(sku))
        .is_ok()
    {
        return RateUnpricedReason::UnknownDimension;
    }
    RateUnpricedReason::SkuAbsent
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
    let local_region_matches = index.region() == query.region;
    if !local_region_matches {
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
        let matches =
            decision::local_tier_admitted(local_region_matches, rate_matches(rate, query));
        if candidate_conflicts(selected.is_some(), matches) {
            return Err(RateResolveError::Ambiguous);
        }
        if matches {
            selected = Some(position);
        }
        position = position.saturating_add(1);
    }
    let Some(present_position) = selected else {
        return Err(RateResolveError::Unpriced);
    };
    let Some(rate) = rates.get(present_position) else {
        return Err(RateResolveError::Unpriced);
    };
    let Some(metadata) = offer.rate_metadata(present_position) else {
        return Err(RateResolveError::Unpriced);
    };
    Ok(ResolvedRate {
        source: index,
        offer,
        rate,
        metadata,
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
    decision::local_tier_admitted(
        true,
        tier_range_contains(rate.begin_range(), rate.end_range(), query.tier),
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
fn tier_range_contains(begin: &str, end: &str, tier: u64) -> bool {
    let Ok(parsed_begin) = super::p01::DecimalScaled::parse(begin) else {
        return false;
    };
    let inner_begin = parsed_begin.scaled_units();
    let Some(converted_tier) = i128::from(tier).checked_mul(10_000_000_000) else {
        return false;
    };
    if end == "Inf" {
        return converted_tier >= inner_begin;
    }
    let Ok(parsed_end) = super::p01::DecimalScaled::parse(end) else {
        return false;
    };
    let inner_end = parsed_end.scaled_units();
    converted_tier >= inner_begin && converted_tier < inner_end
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
