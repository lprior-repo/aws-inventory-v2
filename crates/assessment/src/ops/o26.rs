use crate::evidence::fact::CoverageClass;
use num_bigint::BigUint;
use std::cmp::Ordering;
use thiserror::Error;
use time::OffsetDateTime;

use inventory_core::inventory::ServiceId;

use super::quota_forecast::{
    QuotaForecast, QuotaForecastInput, QuotaForecastPairing, QuotaForecastPairingError,
    QuotaPeriod, QuotaUsageObservation,
};
use super::quota_utilization::{QuotaUtilizationValue, assess_quota_utilization};
use super::quota_value::{QuotaQuantity, QuotaValue};

mod decision;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(code: int))]
pub enum QuotaPressure {
    #[cfg_attr(flux, flux::variant(QuotaPressure[0]))]
    Unknown,
    #[cfg_attr(flux, flux::variant(QuotaPressure[1]))]
    BelowWatch,
    #[cfg_attr(flux, flux::variant(QuotaPressure[2]))]
    High,
    #[cfg_attr(flux, flux::variant(QuotaPressure[3]))]
    Critical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confidence {
    Verified,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuotaHeadroom {
    direction: HeadroomDirection,
    whole: u128,
    fractional: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadroomDirection {
    Available,
    OverLimit,
}

impl QuotaHeadroom {
    pub const fn direction(&self) -> HeadroomDirection { self.direction }
    pub const fn whole(&self) -> u128 { self.whole }
    pub const fn fractional(&self) -> u32 { self.fractional }
}

#[derive(Clone, Copy, Debug)]
pub struct QuotaForecastWindow {
    pub start: OffsetDateTime,
    pub end: OffsetDateTime,
}

#[derive(Clone, Debug)]
pub struct QuotaForecastDerivation<'a> {
    pub observations: &'a [QuotaUsageObservation],
    pub service: ServiceId,
    pub period: QuotaPeriod,
    pub window: QuotaForecastWindow,
}

#[derive(Clone)]
pub struct QuotaPressureInput<'a> {
    pub quota: Option<&'a QuotaValue>,
    pub coverage: CoverageClass,
    /// Raw observations are paired inside ranking against this exact quota.
    /// No caller-supplied pairing or forecast can cross quota identities.
    pub forecast: Option<QuotaForecastDerivation<'a>>,
}

impl<'a> std::fmt::Debug for QuotaPressureInput<'a> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("QuotaPressureInput")
            .field("quota", &self.quota)
            .field("coverage", &self.coverage)
            .field("forecast_supplied", &self.forecast.is_some())
            .finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RankedQuota<'a> {
    quota: Option<&'a QuotaValue>,
    pressure: QuotaPressure,
    confidence: Confidence,
    threshold_percent: Option<u8>,
    headroom: Option<QuotaHeadroom>,
    exhaustion_at_utc: Option<OffsetDateTime>,
    sort_ratio: Option<(QuotaQuantity, QuotaQuantity)>,
}

impl<'a> RankedQuota<'a> {
    pub const fn quota(&self) -> Option<&'a QuotaValue> { self.quota }
    pub const fn pressure(&self) -> QuotaPressure { self.pressure }
    pub const fn confidence(&self) -> Confidence { self.confidence }
    pub const fn threshold_percent(&self) -> Option<u8> { self.threshold_percent }
    pub const fn headroom(&self) -> Option<QuotaHeadroom> { self.headroom }
    pub const fn exhaustion_at_utc(&self) -> Option<OffsetDateTime> { self.exhaustion_at_utc }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum QuotaRankingError {
    #[error("quota limit is zero; pressure denominator is invalid")]
    InvalidDenominator,
    #[error("quota ranking result allocation failed")]
    Allocation,
    #[error("quota forecast derivation failed: {0}")]
    Forecast(#[from] super::quota_forecast::QuotaForecastError),
    #[error("quota forecast observations do not match the ranked quota: {0}")]
    ForecastPairing(#[from] QuotaForecastPairingError),
}

/// Ranks by exact utilization within account/region/quota-code/unit scope.
/// Unknown evidence remains visible after known rows in its own comparable scope.
#[cfg_attr(inventory_verus, verus_verify)]
pub fn rank_quota_pressure<'a>(
    inputs: &[QuotaPressureInput<'a>],
) -> Result<Vec<RankedQuota<'a>>, QuotaRankingError> {
    let mut ranked = Vec::new();
    ranked.try_reserve_exact(inputs.len()).map_err(|_| QuotaRankingError::Allocation)?;
    for input in inputs {
        let assessment = assess_quota_utilization(input.quota, input.coverage);
        ensure_denominator(assessment.value())?;
        let (pressure, confidence, headroom, sort_ratio) = match (input.quota, assessment.value()) {
            (Some(_), QuotaUtilizationValue::Known(ratio)) => {
                let usage = ratio.usage();
                let limit = ratio.limit();
                let headroom = exact_headroom(usage, limit);
                let at_80 = at_least_percent(usage, limit, 80);
                let at_95 = at_least_percent(usage, limit, 95);
                let pressure = classify_band(at_80, at_95);
                (
                    pressure,
                    Confidence::Verified,
                    headroom,
                    Some((usage, limit)),
                )
            }
            _ => (QuotaPressure::Unknown, Confidence::Unknown, None, None),
        };
        let exhaustion_at_utc = if input.coverage == CoverageClass::Fresh
            && confidence == Confidence::Verified
        {
            match (input.quota, input.forecast.as_ref()) {
                (Some(quota), Some(derivation)) => {
                    let forecast_input = QuotaForecastInput::new(
                        quota,
                        derivation.service.clone(),
                        derivation.period,
                    );
                    let pairing = QuotaForecastPairing::new(
                        &forecast_input,
                        derivation.observations,
                    )?;
                    match super::quota_forecast::forecast_quota_exhaustion(
                        Some(&pairing),
                        derivation.window.start,
                        derivation.window.end,
                        input.coverage,
                    ) {
                        Ok(QuotaForecast::Forecast { exhaustion_at_utc }) => {
                            Some(exhaustion_at_utc)
                        }
                        // An unknown derivation is honest absence of evidence,
                        // not an error: no date is published.
                        Ok(QuotaForecast::Unknown) => None,
                        Err(source) => return Err(QuotaRankingError::Forecast(source)),
                    }
                }
                _ => None,
            }
        } else {
            None
        };
        ranked.push(RankedQuota {
            quota: input.quota,
            pressure,
            confidence,
            threshold_percent: threshold_percent(pressure),
            headroom,
            exhaustion_at_utc,
            sort_ratio,
        });
    }
    ranked.sort_by(compare_ranked);
    Ok(ranked)
}

fn compare_ranked(left: &RankedQuota<'_>, right: &RankedQuota<'_>) -> Ordering {
    match (left.quota, right.quota) {
        (Some(a), Some(b)) => {
            let scope = a.account.as_str().cmp(b.account.as_str())
                .then_with(|| a.region.as_str().cmp(b.region.as_str()))
                .then_with(|| a.code.as_str().cmp(b.code.as_str()))
                .then_with(|| a.unit.as_str().cmp(b.unit.as_str()));
            if scope != Ordering::Equal { return scope; }
            match (left.sort_ratio, right.sort_ratio) {
                (Some((au, al)), Some((bu, bl))) => compare_ratio(bu, bl, au, al),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            }
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(pressure: QuotaPressure) -> Option<u8>[
    match pressure { QuotaPressure::High => Some(80), QuotaPressure::Critical => Some(95), _ => None }
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match pressure {
        QuotaPressure::High => Some(80),
        QuotaPressure::Critical => Some(95),
        QuotaPressure::Unknown | QuotaPressure::BelowWatch => None,
    },
))]
#[cfg_attr(inventory_verus, verus_verify)]
fn threshold_percent(pressure: QuotaPressure) -> Option<u8> {
    match pressure {
        QuotaPressure::High => Some(80),
        QuotaPressure::Critical => Some(95),
        QuotaPressure::Unknown | QuotaPressure::BelowWatch => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match value {
        QuotaUtilizationValue::Undefined => result == Err(QuotaRankingError::InvalidDenominator),
        _ => result == Ok(()),
    },
))]
#[cfg_attr(flux, flux::sig(fn(value: QuotaUtilizationValue) -> Result<(), QuotaRankingError>[
    match value { QuotaUtilizationValue::Undefined => Err(QuotaRankingError::InvalidDenominator), _ => Ok(()) }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
fn ensure_denominator(value: QuotaUtilizationValue) -> Result<(), QuotaRankingError> {
    if decision::denominator_is_available(!matches!(value, QuotaUtilizationValue::Undefined)) {
        Ok(())
    } else {
        Err(QuotaRankingError::InvalidDenominator)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(at_80: bool, at_95: bool) -> QuotaPressure[
    if at_95 { 3 } else if at_80 { 2 } else { 1 }
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if at_95 { QuotaPressure::Critical }
        else if at_80 { QuotaPressure::High }
        else { QuotaPressure::BelowWatch },
    at_95 ==> result == QuotaPressure::Critical,
))]
#[cfg_attr(flux, flux::sig(fn(at_80: bool, at_95: bool) -> QuotaPressure[
    if at_95 { 3 } else if at_80 { 2 } else { 1 }
]))]
fn classify_band(at_80: bool, at_95: bool) -> QuotaPressure {
    match decision::classify_band(at_80, at_95) {
        3 => QuotaPressure::Critical,
        2 => QuotaPressure::High,
        _ => QuotaPressure::BelowWatch,
    }
}

#[cfg(inventory_verus)]
verus! {
    proof fn classifier_covers_threshold_bands(at_80: bool, at_95: bool) {
        if at_95 {
            assert(classify_band(at_80, at_95) == QuotaPressure::Critical);
        } else if at_80 {
            assert(classify_band(at_80, at_95) == QuotaPressure::High);
        } else {
            assert(classify_band(at_80, at_95) == QuotaPressure::BelowWatch);
        }
    }

    proof fn invalid_denominator_is_rejected(value: QuotaUtilizationValue) {
        match value {
            QuotaUtilizationValue::Undefined => assert(
                ensure_denominator(value) == Err(QuotaRankingError::InvalidDenominator)
            ),
            QuotaUtilizationValue::Known(_) | QuotaUtilizationValue::Unknown => assert(
                ensure_denominator(value) == Ok(())
            ),
        }
    }

    proof fn threshold_carries_exact_percent(pressure: QuotaPressure) {
        match pressure {
            QuotaPressure::High => assert(threshold_percent(pressure) == Some(80)),
            QuotaPressure::Critical => assert(threshold_percent(pressure) == Some(95)),
            QuotaPressure::Unknown | QuotaPressure::BelowWatch => assert(threshold_percent(pressure) == None),
        }
    }
}

fn compare_ratio(
    left_usage: QuotaQuantity,
    left_limit: QuotaQuantity,
    right_usage: QuotaQuantity,
    right_limit: QuotaQuantity,
) -> Ordering {
    let (lu, ll, ru, rl) = normalized_pair(left_usage, left_limit, right_usage, right_limit);
    (lu * rl).cmp(&(ru * ll))
}

fn at_least_percent(usage: QuotaQuantity, limit: QuotaQuantity, percent: u32) -> bool {
    let scale = usage.scale().max(limit.scale());
    normalize(usage, scale) * BigUint::from(100_u32)
        >= normalize(limit, scale) * BigUint::from(percent)
}

fn exact_headroom(usage: QuotaQuantity, limit: QuotaQuantity) -> Option<QuotaHeadroom> {
    let scale = usage.scale().max(limit.scale());
    let usage = normalize(usage, scale);
    let limit = normalize(limit, scale);
    let direction = if usage <= limit { HeadroomDirection::Available } else { HeadroomDirection::OverLimit };
    let difference = if usage <= limit { limit - usage } else { usage - limit };
    let factor = BigUint::from(10_u32).pow(u32::from(scale));
    let whole = u128::try_from(&difference / &factor).ok()?;
    let remainder = u32::try_from(&difference % &factor).ok()?;
    let fractional = if scale == 0 { 0 } else {
        u32::try_from(BigUint::from(remainder) * BigUint::from(10_u32).pow(6 - u32::from(scale))).ok()?
    };
    Some(QuotaHeadroom { direction, whole, fractional })
}

fn normalized_pair(a: QuotaQuantity, b: QuotaQuantity, c: QuotaQuantity, d: QuotaQuantity)
    -> (BigUint, BigUint, BigUint, BigUint) {
    let scale = a.scale().max(b.scale()).max(c.scale()).max(d.scale());
    (normalize(a, scale), normalize(b, scale), normalize(c, scale), normalize(d, scale))
}

fn normalize(quantity: QuotaQuantity, scale: u8) -> BigUint {
    BigUint::from(quantity.coefficient())
        * BigUint::from(10_u32).pow(u32::from(scale - quantity.scale()))
}
