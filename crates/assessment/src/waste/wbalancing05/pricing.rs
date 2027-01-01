use inventory_core::inventory::Region;
use thiserror::Error;

use crate::prices::p01::{
    Currency, DecimalScaled, PriceDate, PriceError, Unit, UsageQuantity, price_quantity,
};
use crate::prices::p02::{PriceIndex, PriceInstant, SkuOffer};
use crate::prices::rate::{RateQuery, RateResolveError, resolve_rate};

#[cfg(not(any(inventory_verus, flux)))]
use super::core::{BalancingReport, BatchError, assess_report};
use super::core::{
    CheckId, Interval, Observation, Price, PriceSource, PriceUnit, RateDate, RateProvenance,
    RateVerification, RegionBinding, interval_dates,
};
#[cfg(not(any(inventory_verus, flux)))]
use std::vec::Vec;

const AWS_ELB_SERVICE: &str = "AWSELB";
const LOAD_BALANCER_USAGE: &str = "LoadBalancerUsage";

#[derive(Clone, Copy, Debug, Error, Eq, PartialEq)]
pub enum ProvenPriceError {
    #[error("observation has no complete pricing interval")]
    MissingInterval,
    #[error("observation pricing interval is invalid")]
    InvalidInterval,
    #[error("observation has no billable quantity")]
    InvalidQuantity,
    #[error("rate region does not match the observation region")]
    RegionMismatch,
    #[error("rate product does not match the assessed ELB usage")]
    ProductMismatch,
    #[error("only USD AWS Price List rates are supported")]
    CurrencyMismatch,
    #[error("rate is not an on-demand hourly ELB rate")]
    InvalidRate,
    #[error("rate could not be verified in the AWS Price List index")]
    UnverifiedRate,
    #[error("rate selection is ambiguous")]
    AmbiguousRate,
    #[error("rate is stale for the observation date or interval")]
    StaleRate,
    #[error("listener references have no independently evidenced avoidable charge")]
    NoAvoidableCharge,
    #[error("billable hours have no independent resource-hours evidence")]
    MissingQuantityEvidence,
    #[error("AWS price calculation failed: {0}")]
    Price(#[from] PriceError),
}

fn date_parts(date: PriceDate) -> RateDate {
    RateDate::new(date.year(), date.month(), date.day())
}

fn expected_product(id: CheckId) -> Option<(PriceUnit, &'static str)> {
    match id {
        CheckId::UnreferencedSharedListener => None,
        CheckId::DuplicateOverlappingLoadBalancer => {
            Some((PriceUnit::LoadBalancerHours, LOAD_BALANCER_USAGE))
        }
    }
}

fn has_dimension(offer: &SkuOffer, key: &str, value: &str) -> bool {
    offer
        .dimensions()
        .iter()
        .any(|(candidate_key, candidate_value)| {
            candidate_key.as_str() == key && candidate_value.as_str() == value
        })
}

fn query_product_matches(query: &RateQuery<'_>, usage: &str, region: &Region) -> bool {
    !query.dimension_code.is_empty()
        && query.term_type == "OnDemand"
        && query.dimensions.contains(&("servicecode", AWS_ELB_SERVICE))
        && query.dimensions.contains(&("usagetype", usage))
        && query.dimensions.contains(&("regionCode", region.as_str()))
}

fn offer_matches(offer: &SkuOffer, usage: &str, matches_region: impl Fn(&str) -> bool) -> bool {
    has_dimension(offer, "servicecode", AWS_ELB_SERVICE)
        && has_dimension(offer, "usagetype", usage)
        && offer
            .dimensions()
            .iter()
            .any(|(key, value)| key == "regionCode" && matches_region(value))
}

fn has_ineffective_candidate(index: &PriceIndex, query: &RateQuery<'_>) -> bool {
    let Some(offer) = index.sku(query.sku, query.dimensions) else {
        return false;
    };
    offer.rates().iter().any(|rate| {
        rate.dimension_code() == query.dimension_code
            && rate.term_type() == query.term_type
            && rate.amount().currency() == query.currency
            && !rate.effective_interval().contains_instant(query.at)
    })
}

fn pricing_interval<S: Copy>(
    observation: &Observation<S>,
) -> Result<(Interval, RateDate), ProvenPriceError> {
    let interval = observation
        .interval
        .ok_or(ProvenPriceError::MissingInterval)?;
    if !interval.complete || interval.end_ms <= interval.start_ms {
        return Err(ProvenPriceError::InvalidInterval);
    }
    if observation.id == CheckId::UnreferencedSharedListener {
        return Err(ProvenPriceError::NoAvoidableCharge);
    }
    let (observation_date, interval_end_date) =
        interval_dates(&interval).ok_or(ProvenPriceError::InvalidInterval)?;
    if interval.date != observation_date {
        return Err(ProvenPriceError::InvalidInterval);
    }
    Ok((interval, interval_end_date))
}

fn validate_query<S: Copy>(
    observation: &Observation<S>,
    index: &PriceIndex,
    query: &RateQuery<'_>,
    observation_date: RateDate,
) -> Result<(PriceUnit, &'static str), ProvenPriceError> {
    if !observation.region.matches(index.region().as_str())
        || !observation.region.matches(query.region.as_str())
    {
        return Err(ProvenPriceError::RegionMismatch);
    }
    let (product, usage) =
        expected_product(observation.id).ok_or(ProvenPriceError::ProductMismatch)?;
    if query.currency != Currency::USD {
        return Err(ProvenPriceError::CurrencyMismatch);
    }
    if !query_product_matches(query, usage, index.region()) {
        return Err(ProvenPriceError::ProductMismatch);
    }
    if date_parts(query.at.date()) != observation_date || query.at.second_of_day() != 0 {
        return Err(ProvenPriceError::StaleRate);
    }
    Ok((product, usage))
}

fn resolution_error(
    error: RateResolveError,
    index: &PriceIndex,
    query: &RateQuery<'_>,
) -> ProvenPriceError {
    match error {
        RateResolveError::RegionMismatch => ProvenPriceError::RegionMismatch,
        RateResolveError::Ambiguous => ProvenPriceError::AmbiguousRate,
        RateResolveError::Unpriced if has_ineffective_candidate(index, query) => {
            ProvenPriceError::StaleRate
        }
        RateResolveError::Unpriced => ProvenPriceError::UnverifiedRate,
    }
}

fn billable_quantity<S: Copy>(
    observation: &Observation<S>,
    interval: Interval,
) -> Result<i128, ProvenPriceError> {
    let quantity_scaled = observation
        .signal
        .and_then(|signal| signal.billable_quantity_scaled)
        .ok_or(ProvenPriceError::InvalidQuantity)?;
    if !super::core::quantity_within_interval(interval, quantity_scaled) {
        return Err(ProvenPriceError::InvalidQuantity);
    }
    if observation.id == CheckId::DuplicateOverlappingLoadBalancer {
        return Err(ProvenPriceError::MissingQuantityEvidence);
    }
    Ok(quantity_scaled)
}

pub fn proven_price<S: Copy>(
    observation: &Observation<S>,
    index: &PriceIndex,
    query: RateQuery<'_>,
) -> Result<Price<S>, ProvenPriceError> {
    let (interval, interval_end_date) = pricing_interval(observation)?;
    let observation_date = interval.date;
    let (product, usage) = validate_query(observation, index, &query, observation_date)?;
    let resolved =
        resolve_rate(index, query).map_err(|error| resolution_error(error, index, &query))?;
    let offer = resolved.offer();
    let indexed_rate = resolved.rate();
    if !offer_matches(offer, usage, |value| observation.region.matches(value))
        || indexed_rate.dimension_code() != query.dimension_code
        || indexed_rate.term_type() != "OnDemand"
    {
        return Err(ProvenPriceError::ProductMismatch);
    }
    let effective = indexed_rate.effective_interval();
    if !effective.contains_instant(query.at) {
        return Err(ProvenPriceError::StaleRate);
    }
    let effective_start = date_parts(effective.starts_on());
    let effective_end = effective.ends_before().map(date_parts);
    if effective_start > observation_date
        || effective_end.is_some_and(|end| end <= interval_end_date)
    {
        return Err(ProvenPriceError::StaleRate);
    }
    let rate = indexed_rate
        .as_rate()
        .ok_or(ProvenPriceError::InvalidRate)?;
    if rate.unit() != Unit::Hours {
        return Err(ProvenPriceError::InvalidRate);
    }
    if rate.amount().currency() != Currency::USD {
        return Err(ProvenPriceError::CurrencyMismatch);
    }
    let quantity_scaled = billable_quantity(observation, interval)?;
    let quantity = UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(quantity_scaled))?;
    let priced = price_quantity(rate, quantity)?;
    if priced.amount().currency() != Currency::USD {
        return Err(ProvenPriceError::CurrencyMismatch);
    }

    Ok(Price {
        id: observation.id,
        subject: observation.subject,
        interval,
        unit: product,
        source: PriceSource::AwsPriceList,
        rate_provenance: Some(RateProvenance {
            source_sha256: *resolved.source().source_sha256(),
            product,
            verification: RateVerification::Verified,
            rate_minor_per_scaled_hour: rate.amount().scaled_units(),
            quantity_scaled,
            currency: rate.amount().currency().code(),
            rate_date: observation_date,
            interval,
            effective_start,
            effective_end,
            region: RegionBinding::from_region(index.region())
                .ok_or(ProvenPriceError::RegionMismatch)?,
        }),
        quantity_scaled,
        rate_minor_per_scaled_hour: rate.amount().scaled_units(),
        amount_minor: priced.amount().scaled_units(),
    })
}

#[cfg(not(any(inventory_verus, flux)))]
fn unique_offer<'a>(index: &'a PriceIndex, usage: &str) -> Option<&'a SkuOffer> {
    let mut candidate = None;
    for offer in index.products() {
        if offer_matches(offer, usage, |value| {
            RegionBinding::from_region(index.region()).is_some_and(|region| region.matches(value))
        }) {
            if candidate.is_some() {
                return None;
            }
            candidate = Some(offer);
        }
    }
    candidate
}

#[cfg(not(any(inventory_verus, flux)))]
fn hourly_code(offer: &SkuOffer, at: PriceInstant) -> Option<&str> {
    let mut code = None;
    for rate in offer.rates() {
        if rate.term_type() != "OnDemand"
            || rate.amount().currency() != Currency::USD
            || !rate.effective_interval().contains_instant(at)
            || rate
                .as_rate()
                .is_none_or(|resolved| resolved.unit() != Unit::Hours)
        {
            continue;
        }
        if code.is_some_and(|current| current != rate.dimension_code()) {
            return None;
        }
        code = Some(rate.dimension_code());
    }
    code
}

#[cfg(not(any(inventory_verus, flux)))]
pub fn assess_priced_report<S: Copy + Ord>(
    observations: &[Observation<S>],
    index: &PriceIndex,
) -> Result<BalancingReport<S>, BatchError> {
    if observations.len() > super::core::MAX_OBSERVATIONS {
        return Err(BatchError::TooManyObservations);
    }
    let mut prices = crate::try_vec_exact(observations.len(), BatchError::AllocationFailed)?;
    for observation in observations {
        if observation.id == CheckId::UnreferencedSharedListener {
            continue;
        }
        let Some((_, usage)) = expected_product(observation.id) else {
            continue;
        };
        let Some(interval) = observation.interval else {
            continue;
        };
        let Ok(date) = PriceDate::new(
            interval.date.year(),
            interval.date.month(),
            interval.date.day(),
        ) else {
            continue;
        };
        let at = PriceInstant::midnight(date);
        let mut dimensions = Vec::new();
        let Some(offer) = unique_offer(index, usage) else {
            continue;
        };
        dimensions
            .try_reserve_exact(offer.dimensions().len())
            .map_err(|_| BatchError::AllocationFailed)?;
        dimensions.extend(
            offer
                .dimensions()
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_str())),
        );
        let Some(present_code) = hourly_code(offer, at) else {
            continue;
        };
        let query = RateQuery {
            region: index.region(),
            sku: offer.sku(),
            dimensions: &dimensions,
            term_type: "OnDemand",
            dimension_code: present_code,
            currency: Currency::USD,
            at,
            tier: 0,
        };
        if let Ok(price) = proven_price(observation, index, query) {
            prices.push(price);
        }
    }
    assess_report(observations, &prices)
}

#[allow(dead_code)]
fn _interval_type_is_public(_: Interval, _: PriceInstant) {}
