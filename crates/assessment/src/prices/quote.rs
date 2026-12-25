use self::decision::{CandidateSelection, item_candidate_selection, item_unit_candidate_selection};
use super::p01::{
    Currency, DecimalScaled, PriceError, PricedAmount, Unit, UsageQuantity, price_quantity,
};
use super::p02::{IndexedRate, PriceIndex, PriceInstant, SkuOffer};
use super::p03::{TieredPrice, TieredPriceError, price_tiered_usage};
use super::rate::{
    RateQuery, RateResolveError, RateUnpricedReason, ResolvedRate, classify_unpriced, resolve_rate,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use thiserror::Error;

mod decision;

pub const MAX_RATE_CANDIDATES: usize = 3;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateCandidate<'a> {
    pub sku: &'a str,
    pub dimension_code: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemRateQuery<'a> {
    pub partition: Partition,
    pub region: &'a Region,
    pub service_code: &'a str,
    pub dimensions: &'a [(&'a str, &'a str)],
    pub candidates: &'a [RateCandidate<'a>],
    pub term_attributes: &'a [(&'a str, &'a str)],
    pub applicable_to: &'a [&'a str],
    pub term_type: &'a str,
    pub currency: Currency,
    pub at: PriceInstant,
    pub tier: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum UnpricedReason {
    #[error("no candidate SKU is present in the regional price index")]
    SkuAbsent,
    #[error("candidate SKU dimensions or rate dimension do not match")]
    UnknownDimension,
    #[error("candidate SKU has no rate for the requested term type")]
    TermAbsent,
    #[error("candidate SKU has no rate in the requested currency")]
    CurrencyAbsent,
    #[error("candidate SKU has no rate effective at the requested instant")]
    EffectiveDateAbsent,
    #[error("candidate SKU has no rate covering the requested tier")]
    TierAbsent,
    #[error("the exact candidate did not resolve to a rate")]
    NoMatchingRate,
    #[error("more than one distinct SKU matches the item request")]
    AmbiguousSku,
    #[error("more than one dimension candidate matches the item request")]
    AmbiguousDimension,
    #[error("more than one indexed rate matches the exact candidate")]
    AmbiguousRate,
    #[error("no candidate matches the requested item attributes")]
    UnmatchedDimensions,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum ItemRateError {
    #[error("the price index partition does not match the item request")]
    PartitionMismatch,
    #[error("the price index has no price source for the requested region")]
    RegionAbsent,
    #[error("the bounded candidate set exceeds its supported limit")]
    TooManyCandidates,
    #[error("matching rates use units incompatible with the requested quantity")]
    UnitMismatch,
    #[error("the item request is unpriced: {0}")]
    Unpriced(UnpricedReason),
}

#[derive(Clone, Copy, Debug)]
pub struct ResolvedItemRate<'index, 'query> {
    candidate: RateCandidate<'query>,
    resolved: ResolvedRate<'index>,
}

impl<'index, 'query> ResolvedItemRate<'index, 'query> {
    pub const fn candidate(self) -> RateCandidate<'query> {
        self.candidate
    }

    pub const fn resolved(self) -> ResolvedRate<'index> {
        self.resolved
    }

    pub const fn source(self) -> &'index PriceIndex {
        self.resolved.source()
    }

    pub const fn offer(self) -> &'index SkuOffer {
        self.resolved.offer()
    }

    pub const fn rate(self) -> &'index IndexedRate {
        self.resolved.rate()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum ItemPricingError {
    #[error("item price selection failed: {0}")]
    Selection(#[from] ItemRateError),
    #[error("the selected rate is a tier segment; total pricing requires all progressive tiers")]
    ProgressiveTierTotalRequired,
    #[error("item tier pricing failed: {0}")]
    Tiered(#[from] TieredPriceError),
    #[error("the selected offer cannot be represented as a scalar rate")]
    UnsupportedRate,
    #[error("item quantity pricing failed: {0}")]
    Calculation(#[from] PriceError),
}

#[derive(Clone, Copy, Debug)]
pub struct PricedItemRate<'index, 'query> {
    selected: ResolvedItemRate<'index, 'query>,
    priced: PricedAmount,
}

impl<'index, 'query> PricedItemRate<'index, 'query> {
    pub const fn selected(self) -> ResolvedItemRate<'index, 'query> {
        self.selected
    }

    pub const fn source(self) -> &'index PriceIndex {
        self.selected.source()
    }

    pub const fn priced(self) -> PricedAmount {
        self.priced
    }
}

pub fn price_item_quantity<'index, 'query>(
    index: &'index PriceIndex,
    query: ItemRateQuery<'query>,
    quantity: UsageQuantity,
) -> Result<PricedItemRate<'index, 'query>, ItemPricingError> {
    let selected = resolve_item_rate_for_quantity(index, query, quantity.unit())?;
    if selected.rate().begin_range().is_empty()
        || !selected
            .rate()
            .begin_range()
            .bytes()
            .all(|byte| byte == b'0')
        || selected.rate().end_range() != "Inf"
    {
        return Err(ItemPricingError::ProgressiveTierTotalRequired);
    }
    let rate = selected
        .rate()
        .as_rate()
        .ok_or(ItemPricingError::UnsupportedRate)?;
    let priced = price_quantity(rate, quantity)?;
    Ok(PricedItemRate { selected, priced })
}

#[derive(Debug)]
pub struct PricedItemTiers<'index, 'query> {
    selected: ResolvedItemRate<'index, 'query>,
    priced: TieredPrice<'index>,
}

impl<'index, 'query> PricedItemTiers<'index, 'query> {
    pub const fn selected(&self) -> ResolvedItemRate<'index, 'query> {
        self.selected
    }

    pub const fn source(&self) -> &'index PriceIndex {
        self.selected.source()
    }

    pub const fn priced(&self) -> &TieredPrice<'index> {
        &self.priced
    }
}

#[derive(Clone, Copy)]
struct ItemTier<'a> {
    resolved: ResolvedRate<'a>,
    begin: i128,
    end: Option<i128>,
}

impl ItemTier<'_> {
    fn currency(&self) -> Currency {
        self.resolved.rate().amount().currency()
    }

    fn range(&self) -> (i128, Option<i128>) {
        (self.begin, self.end)
    }
}

struct ItemTierSchedule<'a> {
    requested: Vec<ItemTier<'a>>,
    foreign: Vec<ItemTier<'a>>,
    skipped_foreign_unit: bool,
}

fn tier_end(rate: &IndexedRate) -> Result<Option<i128>, PriceError> {
    if rate.end_range() == "Inf" {
        Ok(None)
    } else {
        Ok(Some(DecimalScaled::parse(rate.end_range())?.scaled_units()))
    }
}

pub fn price_item_tiered_quantity<'index, 'query>(
    index: &'index PriceIndex,
    query: ItemRateQuery<'query>,
    quantity: UsageQuantity,
) -> Result<PricedItemTiers<'index, 'query>, ItemPricingError> {
    let selected = resolve_item_rate_for_quantity(index, query, quantity.unit())?;
    let priced = price_selected_tiers(selected, query, quantity)?;
    Ok(PricedItemTiers { selected, priced })
}

fn price_selected_tiers<'index>(
    selected: ResolvedItemRate<'index, '_>,
    query: ItemRateQuery<'_>,
    quantity: UsageQuantity,
) -> Result<TieredPrice<'index>, ItemPricingError> {
    let mut schedule = collect_item_tiers(selected, query, quantity.unit())?;
    validate_parallel_currencies(&mut schedule)?;
    let skipped_foreign_unit = schedule.skipped_foreign_unit;
    let mut resolved_tiers = Vec::new();
    resolved_tiers
        .try_reserve_exact(schedule.requested.len())
        .map_err(|_| TieredPriceError::AllocationFailed)?;
    resolved_tiers.extend(schedule.requested.into_iter().map(|tier| tier.resolved));
    price_tiered_usage(&resolved_tiers, quantity)
        .map_err(|error| match error {
            TieredPriceError::NoApplicableTier if skipped_foreign_unit => {
                TieredPriceError::UnitMismatch
            }
            other => other,
        })
        .map_err(ItemPricingError::from)
}

fn collect_item_tiers<'index>(
    selected: ResolvedItemRate<'index, '_>,
    query: ItemRateQuery<'_>,
    unit: Unit,
) -> Result<ItemTierSchedule<'index>, ItemPricingError> {
    let anchor = selected.resolved();
    let first = selected.rate();
    let metadata = anchor.metadata();
    let mut schedule = ItemTierSchedule {
        requested: Vec::new(),
        foreign: Vec::new(),
        skipped_foreign_unit: false,
    };
    schedule
        .requested
        .try_reserve_exact(selected.offer().rates().len())
        .map_err(|_| TieredPriceError::AllocationFailed)?;
    schedule
        .foreign
        .try_reserve_exact(selected.offer().rates().len())
        .map_err(|_| TieredPriceError::AllocationFailed)?;
    for (position, rate) in selected.offer().rates().iter().enumerate() {
        if rate.tier_identity() != first.tier_identity()
            || rate.term_type() != first.term_type()
            || rate.effective_interval() != first.effective_interval()
            || !rate.effective_interval().contains_instant(query.at)
        {
            continue;
        }
        let candidate_metadata = selected
            .offer()
            .rate_metadata(position)
            .ok_or(TieredPriceError::MixedOffers)?;
        if candidate_metadata.term_attributes() != metadata.term_attributes()
            || candidate_metadata.applies_to() != metadata.applies_to()
        {
            continue;
        }
        let requested_currency = rate.amount().currency() == first.amount().currency();
        if !item_rate_unit_matches(rate.unit(), unit) {
            if requested_currency {
                schedule.skipped_foreign_unit = true;
            }
            continue;
        }
        let tier = ItemTier {
            resolved: ResolvedRate::sibling_at(anchor, position)
                .ok_or(TieredPriceError::MixedOffers)?,
            begin: DecimalScaled::parse(rate.begin_range())?.scaled_units(),
            end: tier_end(rate)?,
        };
        if requested_currency {
            schedule.requested.push(tier);
        } else {
            schedule.foreign.push(tier);
        }
    }
    Ok(schedule)
}

fn validate_parallel_currencies(
    schedule: &mut ItemTierSchedule<'_>,
) -> Result<(), ItemPricingError> {
    schedule.requested.sort_unstable_by_key(|tier| tier.range());
    schedule
        .foreign
        .sort_unstable_by_key(|tier| (tier.currency().code(), tier.range()));
    // Each currency must independently duplicate the complete requested
    // range set; unioning foreign ranges can hide a missing tier.
    for foreign in schedule
        .foreign
        .chunk_by(|left, right| left.currency() == right.currency())
    {
        if !same_tier_ranges(&schedule.requested, foreign) {
            return Err(ItemPricingError::Tiered(TieredPriceError::MixedCurrencies));
        }
    }
    Ok(())
}

fn same_tier_ranges(requested: &[ItemTier<'_>], foreign: &[ItemTier<'_>]) -> bool {
    requested.len() == foreign.len()
        && requested
            .iter()
            .zip(foreign)
            .all(|(left, right)| left.range() == right.range())
}
pub fn resolve_item_rate_for_quantity<'index, 'query>(
    index: &'index PriceIndex,
    query: ItemRateQuery<'query>,
    quantity_unit: Unit,
) -> Result<ResolvedItemRate<'index, 'query>, ItemRateError> {
    validate_item_query(index, query)?;
    let mut selected: Option<ResolvedItemRate<'index, 'query>> = None;
    let mut missing_reason = UnpricedReason::SkuAbsent;
    let mut missing_depth = reason_depth(missing_reason);
    let mut has_resolved_candidate = false;
    for (position, candidate) in query.candidates.iter().enumerate() {
        if query
            .candidates
            .iter()
            .take(position)
            .any(|previous| same_candidate(*previous, *candidate))
        {
            continue;
        }
        match resolve_candidate(index, query, *candidate) {
            Ok(resolved) => {
                has_resolved_candidate = true;
                let unit_matches = item_rate_unit_matches(resolved.rate().unit(), quantity_unit);
                let decision = item_unit_candidate_selection(
                    selected.is_some(),
                    true,
                    unit_matches,
                    selected.is_some_and(|previous: ResolvedItemRate<'index, 'query>| {
                        previous.candidate.sku == candidate.sku
                    }),
                );
                match decision {
                    CandidateSelection::NoMatch => continue,
                    CandidateSelection::FirstMatch => selected = Some(resolved),
                    CandidateSelection::AmbiguousSku => {
                        return Err(ItemRateError::Unpriced(UnpricedReason::AmbiguousSku));
                    }
                    CandidateSelection::AmbiguousDimension => {
                        return Err(ItemRateError::Unpriced(UnpricedReason::AmbiguousDimension));
                    }
                }
            }
            Err(ItemRateError::Unpriced(UnpricedReason::AmbiguousRate)) => {
                return Err(ItemRateError::Unpriced(UnpricedReason::AmbiguousRate));
            }
            Err(ItemRateError::Unpriced(reason)) => {
                (missing_reason, missing_depth) =
                    remember_missing(missing_reason, missing_depth, reason);
            }
            Err(error) => return Err(error),
        }
    }
    if let Some(resolved) = selected {
        return Ok(resolved);
    }
    if has_resolved_candidate {
        Err(ItemRateError::UnitMismatch)
    } else {
        Err(ItemRateError::Unpriced(missing_reason))
    }
}

fn item_rate_unit_matches(rate_unit: &str, quantity_unit: Unit) -> bool {
    match quantity_unit {
        Unit::Hours => matches!(rate_unit, "Hrs" | "Hours" | "hours"),
        Unit::GBMonth => rate_unit == "GB-Mo",
        Unit::Requests => rate_unit == "Requests",
        Unit::ProvisionedConcurrency => rate_unit == "Concurrency",
        Unit::CacheUnits => rate_unit == "Cache",
        Unit::InferenceUnits => rate_unit == "Inference",
        Unit::DatabaseThroughputUnits => rate_unit == "DatabaseThroughput",
        Unit::IOPS => rate_unit == "IOPS",
        Unit::MonthlyIOPS => rate_unit == "IOPS-Mo",
        Unit::Throughput => rate_unit == "Throughput",
        Unit::MonthlyThroughput => rate_unit == "MBps-Mo",
        Unit::Bytes => rate_unit == "Bytes",
        Unit::VcpuHours => rate_unit == "vCPU-hour",
        Unit::FixedFee => false,
    }
}

pub fn resolve_item_rate<'index, 'query>(
    index: &'index PriceIndex,
    query: ItemRateQuery<'query>,
) -> Result<ResolvedItemRate<'index, 'query>, ItemRateError> {
    validate_item_query(index, query)?;
    resolve_candidates(index, query)
}

fn validate_item_query(index: &PriceIndex, query: ItemRateQuery<'_>) -> Result<(), ItemRateError> {
    if query.candidates.len() > MAX_RATE_CANDIDATES {
        return Err(ItemRateError::TooManyCandidates);
    }
    if index.partition() != query.partition {
        return Err(ItemRateError::PartitionMismatch);
    }
    if index.region() != query.region {
        return Err(ItemRateError::RegionAbsent);
    }
    if !has_exact_dimension(query.dimensions, "regionCode", query.region.as_str())
        || !has_exact_dimension(query.dimensions, "servicecode", query.service_code)
    {
        return Err(ItemRateError::Unpriced(UnpricedReason::UnknownDimension));
    }
    Ok(())
}

fn resolve_candidates<'index, 'query>(
    index: &'index PriceIndex,
    query: ItemRateQuery<'query>,
) -> Result<ResolvedItemRate<'index, 'query>, ItemRateError> {
    let mut selected: Option<ResolvedItemRate<'index, 'query>> = None;
    let mut missing_reason = UnpricedReason::SkuAbsent;
    let mut missing_depth = reason_depth(missing_reason);
    for (position, candidate) in query.candidates.iter().enumerate() {
        if query
            .candidates
            .iter()
            .take(position)
            .any(|previous| same_candidate(*previous, *candidate))
        {
            continue;
        }
        let outcome = resolve_candidate(index, query, *candidate);
        let matches = outcome.is_ok();
        let decision = item_candidate_selection(
            selected.is_some(),
            matches,
            selected.is_some_and(|previous| previous.candidate.sku == candidate.sku),
        );
        match (decision, outcome) {
            (CandidateSelection::NoMatch, Err(ItemRateError::Unpriced(reason))) => {
                if selected.is_none() {
                    (missing_reason, missing_depth) =
                        remember_missing(missing_reason, missing_depth, reason);
                }
            }
            (CandidateSelection::FirstMatch, Ok(resolved)) => selected = Some(resolved),
            (CandidateSelection::AmbiguousSku, Ok(_)) => {
                return Err(ItemRateError::Unpriced(UnpricedReason::AmbiguousSku));
            }
            (CandidateSelection::AmbiguousDimension, Ok(_)) => {
                return Err(ItemRateError::Unpriced(UnpricedReason::AmbiguousDimension));
            }
            (_, Err(error)) => return Err(error),
            _ => return Err(ItemRateError::Unpriced(UnpricedReason::UnmatchedDimensions)),
        }
    }
    match selected {
        Some(resolved) => Ok(resolved),
        None => Err(ItemRateError::Unpriced(missing_reason)),
    }
}

fn resolve_candidate<'index, 'query>(
    index: &'index PriceIndex,
    item: ItemRateQuery<'query>,
    candidate: RateCandidate<'query>,
) -> Result<ResolvedItemRate<'index, 'query>, ItemRateError> {
    let exact = RateQuery {
        region: item.region,
        sku: candidate.sku,
        dimensions: item.dimensions,
        term_type: item.term_type,
        dimension_code: candidate.dimension_code,
        currency: item.currency,
        at: item.at,
        tier: item.tier,
    };
    match resolve_rate(index, exact) {
        Ok(resolved) => {
            match candidate_missing_reason(resolved, item.term_attributes, item.applicable_to) {
                Some(reason) => Err(ItemRateError::Unpriced(reason)),
                None => Ok(ResolvedItemRate {
                    candidate,
                    resolved,
                }),
            }
        }
        Err(RateResolveError::RegionMismatch) => Err(ItemRateError::RegionAbsent),
        Err(RateResolveError::Ambiguous) => {
            Err(ItemRateError::Unpriced(UnpricedReason::AmbiguousRate))
        }
        Err(RateResolveError::Unpriced) => Err(ItemRateError::Unpriced(map_unpriced_reason(
            classify_unpriced(index, exact),
        ))),
    }
}

fn remember_missing(
    current: UnpricedReason,
    current_depth: u8,
    candidate: UnpricedReason,
) -> (UnpricedReason, u8) {
    let depth = reason_depth(candidate);
    if depth > current_depth {
        (candidate, depth)
    } else {
        (current, current_depth)
    }
}

fn map_unpriced_reason(reason: RateUnpricedReason) -> UnpricedReason {
    match reason {
        RateUnpricedReason::SkuAbsent => UnpricedReason::SkuAbsent,
        RateUnpricedReason::UnknownDimension => UnpricedReason::UnknownDimension,
        RateUnpricedReason::TermAbsent => UnpricedReason::TermAbsent,
        RateUnpricedReason::CurrencyAbsent => UnpricedReason::CurrencyAbsent,
        RateUnpricedReason::EffectiveDateAbsent => UnpricedReason::EffectiveDateAbsent,
        RateUnpricedReason::TierAbsent => UnpricedReason::TierAbsent,
        RateUnpricedReason::NoMatchingRate => UnpricedReason::NoMatchingRate,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn key_value_membership_matches(key: &str, value: &str, actual: &[(String, String)]) -> bool {
    actual.iter().any(|(actual_key, actual_value)| {
        actual_key.as_str() == key && actual_value.as_str() == value
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
fn has_unique_term_keys(term_attributes: &[(&str, &str)]) -> bool {
    !term_attributes
        .iter()
        .enumerate()
        .any(|(position, (key, _))| {
            term_attributes
                .iter()
                .skip(position)
                .skip(1)
                .any(|(later_key, _)| later_key == key)
        })
}

fn candidate_missing_reason(
    resolved: ResolvedRate<'_>,
    term_attributes: &[(&str, &str)],
    applicable_to: &[&str],
) -> Option<UnpricedReason> {
    let metadata = resolved.metadata();
    if !has_unique_term_keys(term_attributes)
        || metadata.term_attributes().len() != term_attributes.len()
        || term_attributes.iter().any(|(key, value)| {
            !key_value_membership_matches(key, value, metadata.term_attributes())
        })
    {
        return Some(UnpricedReason::TermAbsent);
    }
    metadata
        .applies_to()
        .iter()
        .any(|required| !applicable_to.contains(&required.as_str()))
        .then_some(UnpricedReason::UnmatchedDimensions)
}

fn has_exact_dimension(dimensions: &[(&str, &str)], key: &str, expected: &str) -> bool {
    let mut matches = dimensions.iter().filter(|(name, _)| *name == key);
    matches
        .next()
        .is_some_and(|(_, value)| *value == expected && matches.next().is_none())
}

fn same_candidate(left: RateCandidate<'_>, right: RateCandidate<'_>) -> bool {
    left.sku == right.sku && left.dimension_code == right.dimension_code
}

fn reason_depth(reason: UnpricedReason) -> u8 {
    match reason {
        UnpricedReason::SkuAbsent => 0,
        UnpricedReason::UnknownDimension => 1,
        UnpricedReason::TermAbsent => 2,
        UnpricedReason::CurrencyAbsent => 3,
        UnpricedReason::EffectiveDateAbsent => 4,
        UnpricedReason::TierAbsent => 5,
        UnpricedReason::NoMatchingRate
        | UnpricedReason::AmbiguousSku
        | UnpricedReason::AmbiguousDimension
        | UnpricedReason::AmbiguousRate
        | UnpricedReason::UnmatchedDimensions => 6,
    }
}
