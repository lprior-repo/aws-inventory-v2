//! AWS Price List adapter for waste balancing.
//!
//! A `Price` is not trustworthy merely because its arithmetic is consistent.
//! This module resolves an actual offer-file rate and carries its source digest,
//! product dimensions, currency, observation date and effective interval into
//! the core classifier. The core rejects any subsequent rate/provenance drift.

use inventory_core::inventory::Region;
use thiserror::Error;

use crate::prices::p01::{
    Currency, DecimalScaled, PriceDate, PriceError, Unit, UsageQuantity, price_quantity,
};
use crate::prices::p02::{PriceIndex, PriceInstant, SkuOffer, ingest_offer_file};
use crate::prices::rate::{RateQuery, RateResolveError, resolve_rate};

#[cfg(not(any(inventory_verus, flux)))]
use super::core::{BalancingReport, BatchError, assess_report};
use super::core::{
    CheckId, Interval, Observation, Price, PriceSource, PriceUnit, RateDate, RateProvenance,
    RateVerification, RegionBinding, interval_dates,
};
#[cfg(not(any(inventory_verus, flux)))]
use std::vec::Vec;

#[cfg(test)]
use inventory_fleet_core::Partition;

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

fn query_product_matches<S>(
    observation: &Observation<S>,
    query: &RateQuery<'_>,
    region: &Region,
) -> bool {
    let Some((_, usage)) = expected_product(observation.id) else {
        return false;
    };
    !query.dimension_code.is_empty()
        && query.term_type == "OnDemand"
        && query.dimensions.contains(&("servicecode", AWS_ELB_SERVICE))
        && query.dimensions.contains(&("usagetype", usage))
        && query.dimensions.contains(&("regionCode", region.as_str()))
}

fn has_ineffective_candidate(index: &PriceIndex, query: RateQuery<'_>) -> bool {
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

/// Resolve and price one observation from an ingested AWS offer file.
///
/// The caller supplies the lookup dimensions, but this adapter independently
/// checks both the query and the resolved offer's product dimensions. A missing,
/// ambiguous, wrong-product, wrong-currency or expired rate is a typed error;
/// no unverified `Price` is returned for the core to publish.
pub fn proven_price<S: Copy>(
    observation: &Observation<S>,
    index: &PriceIndex,
    query: RateQuery<'_>,
) -> Result<Price<S>, ProvenPriceError> {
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
    if !observation.region.matches(index.region().as_str())
        || query.region.as_str() != observation.region.as_str()
    {
        return Err(ProvenPriceError::RegionMismatch);
    }
    let (product, usage) =
        expected_product(observation.id).ok_or(ProvenPriceError::ProductMismatch)?;
    if query.currency != Currency::USD {
        return Err(ProvenPriceError::CurrencyMismatch);
    }
    if !query_product_matches(observation, &query, index.region()) {
        return Err(ProvenPriceError::ProductMismatch);
    }
    if query.at.date() != observation_date || query.at.second_of_day() != 0 {
        return Err(ProvenPriceError::StaleRate);
    }

    let resolved = match resolve_rate(index, query) {
        Ok(resolved) => resolved,
        Err(RateResolveError::RegionMismatch) => return Err(ProvenPriceError::RegionMismatch),
        Err(RateResolveError::Ambiguous) => return Err(ProvenPriceError::AmbiguousRate),
        Err(RateResolveError::Unpriced) => {
            return Err(if has_ineffective_candidate(index, query) {
                ProvenPriceError::StaleRate
            } else {
                ProvenPriceError::UnverifiedRate
            });
        }
        Err(_) => return Err(ProvenPriceError::UnverifiedRate),
    };
    let offer = resolved.offer();
    let indexed_rate = resolved.rate();
    if !has_dimension(offer, "servicecode", AWS_ELB_SERVICE)
        || !has_dimension(offer, "usagetype", usage)
        || !has_dimension(offer, "regionCode", index.region().as_str())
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
        || match effective_end {
            Some(end) => end <= interval_end_date,
            None => false,
        }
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
    let quantity_scaled = observation
        .signal
        .and_then(|signal| signal.billable_quantity_scaled)
        .ok_or(ProvenPriceError::InvalidQuantity)?;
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

/// Price a bounded evidence snapshot and return its report in one consumer
/// operation. Each observation is independently matched to a unique product
/// and currently effective hourly USD rate for the observation's region and
/// date. A missing or rejected catalog quote leaves that ID explicitly
/// unpriced in the returned report.
#[cfg(not(any(inventory_verus, flux)))]
pub fn assess_priced_report<S: Copy + Ord>(
    observations: &[Observation<S>],
    index: &PriceIndex,
) -> Result<BalancingReport<S>, BatchError> {
    if observations.len() > super::core::MAX_OBSERVATIONS {
        return Err(BatchError::TooManyObservations);
    }
    let mut prices = Vec::new();
    prices
        .try_reserve_exact(observations.len())
        .map_err(|_| BatchError::AllocationFailed)?;
    for observation in observations {
        if observation.id == CheckId::UnreferencedSharedListener {
            continue;
        }
        let Ok((_, usage)) = expected_product(observation.id) else {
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
        let mut candidate = None;
        for offer in index.products() {
            let matches_product = |key: &str, value: &str| {
                offer
                    .dimensions()
                    .iter()
                    .any(|(candidate_key, candidate_value)| {
                        candidate_key == key && candidate_value == value
                    })
            };
            if matches_product("servicecode", AWS_ELB_SERVICE)
                && matches_product("usagetype", usage)
                && matches_product("regionCode", index.region().as_str())
            {
                if candidate.is_some() {
                    candidate = None;
                    break;
                }
                candidate = Some(offer);
            }
        }
        let Some(offer) = candidate else {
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
        let mut code = None;
        let mut ambiguous_code = false;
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
                ambiguous_code = true;
                break;
            }
            code = Some(rate.dimension_code());
        }
        let Some(code) = code.filter(|_| !ambiguous_code) else {
            continue;
        };
        let query = RateQuery {
            region: index.region(),
            sku: offer.sku(),
            dimensions: &dimensions,
            term_type: "OnDemand",
            dimension_code: code,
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

/// Ingest an offer file for consumers that do not already own a PriceIndex.
/// Keeping this as a separate step makes the source bytes and digest explicit.
#[cfg(test)]
fn test_index(region: Region, source: &[u8]) -> PriceIndex {
    ingest_offer_file(Partition::Aws, region, source).expect("valid AWS offer fixture")
}

#[allow(dead_code)]
fn _interval_type_is_public(_: Interval, _: PriceInstant) {}
