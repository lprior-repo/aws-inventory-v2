use crate::evidence::fact::CoverageClass;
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

pub use decision::{Confidence, QuotaPressure};

pub const MAX_QUOTA_PRESSURE_INPUTS: usize = 65_536;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadroomDirection {
    Available,
    OverLimit,
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct QuotaHeadroom {
        direction: HeadroomDirection => const_take,
        whole: u128 => const_take,
        fractional_millionths: u32 => const_take,
    }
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

#[derive(Clone, Debug)]
pub struct QuotaPressureInput<'a> {
    pub quota: Option<&'a QuotaValue>,
    pub coverage: CoverageClass,
    pub forecast: Option<QuotaForecastDerivation<'a>>,
}

impl<'a> QuotaPressureInput<'a> {
    new_from_fields!(pub const (
        quota: Option<&'a QuotaValue>,
        coverage: CoverageClass,
        forecast: Option<QuotaForecastDerivation<'a>>,
    ));
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct RankedQuota<'a> {
        quota: Option<&'a QuotaValue> => const_take,
        pressure: QuotaPressure => const_take,
        confidence: Confidence => const_take,
        threshold_percent: Option<u8> => const_take,
        headroom: Option<QuotaHeadroom> => const_take,
        exhaustion_at_utc: Option<OffsetDateTime> => const_take,
        ratio: Option<(QuotaQuantity, QuotaQuantity)>,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum QuotaRankingError {
    #[error("quota ranking input limit exceeded")]
    InputLimitExceeded,
    #[error("quota ranking result allocation failed")]
    Allocation,
    #[error("quota forecast derivation failed: {0}")]
    Forecast(#[from] super::quota_forecast::QuotaForecastError),
    #[error("quota forecast observations do not match the ranked quota: {0}")]
    ForecastPairing(#[from] QuotaForecastPairingError),
}

pub fn rank_quota_pressure<'a>(
    inputs: &[QuotaPressureInput<'a>],
) -> Result<Vec<RankedQuota<'a>>, QuotaRankingError> {
    if inputs.len() > MAX_QUOTA_PRESSURE_INPUTS {
        return Err(QuotaRankingError::InputLimitExceeded);
    }
    forecast_observations_within_budget(inputs)?;

    let mut ranked = crate::try_vec_exact(inputs.len(), QuotaRankingError::Allocation)?;
    for input in inputs {
        ranked.push(rank_quota(input)?);
    }

    ranked.sort_unstable_by(compare_ranked);
    Ok(ranked)
}

fn forecast_observations_within_budget(
    inputs: &[QuotaPressureInput<'_>],
) -> Result<(), QuotaRankingError> {
    let mut forecast_observations: usize = 0;
    for input in inputs {
        let Some(forecast) = &input.forecast else {
            continue;
        };
        let next_observations = forecast_observations
            .checked_add(forecast.observations.len())
            .ok_or(QuotaRankingError::InputLimitExceeded)?;
        if next_observations > MAX_QUOTA_PRESSURE_INPUTS {
            return Err(QuotaRankingError::InputLimitExceeded);
        }
        forecast_observations = next_observations;
    }
    Ok(())
}

fn rank_quota<'a>(input: &QuotaPressureInput<'a>) -> Result<RankedQuota<'a>, QuotaRankingError> {
    let utilization = assess_quota_utilization(input.quota, input.coverage);
    let denominator_undefined = input
        .quota
        .is_some_and(|quota| quota.limit.coefficient() == 0);
    let utilization_known = matches!(utilization.value(), QuotaUtilizationValue::Known(_));
    let (pressure, confidence, ratio) =
        classify_utilization(utilization.value(), denominator_undefined);
    let ratio_available = decision::ratio_is_available(denominator_undefined, utilization_known);
    let publish_headroom = decision::headroom_is_published(ratio_available);
    let publish_exhaustion = decision::exhaustion_is_published(ratio_available);
    let headroom = if publish_headroom {
        ratio.and_then(|(usage, limit)| decision::headroom(&usage, &limit))
    } else {
        None
    };
    let exhaustion_at_utc = forecast_exhaustion(input, confidence, publish_exhaustion)?;
    Ok(RankedQuota {
        quota: input.quota,
        pressure,
        confidence,
        threshold_percent: decision::threshold_percent(pressure),
        headroom,
        exhaustion_at_utc,
        ratio,
    })
}

fn classify_utilization(
    value: QuotaUtilizationValue,
    denominator_undefined: bool,
) -> (
    QuotaPressure,
    Confidence,
    Option<(QuotaQuantity, QuotaQuantity)>,
) {
    match value {
        QuotaUtilizationValue::Known(ratio) => classify_known_ratio(ratio, denominator_undefined),
        QuotaUtilizationValue::Undefined => (
            decision::classify_ratio(denominator_undefined, false, false, false),
            Confidence::Unavailable,
            None,
        ),
        QuotaUtilizationValue::Unknown => {
            let pressure = decision::classify_ratio(denominator_undefined, false, false, false);
            let confidence = confidence_for_unknown_pressure(pressure);
            (pressure, confidence, None)
        }
    }
}

fn classify_known_ratio(
    ratio: super::quota_utilization::QuotaUtilizationRatio,
    denominator_undefined: bool,
) -> (
    QuotaPressure,
    Confidence,
    Option<(QuotaQuantity, QuotaQuantity)>,
) {
    let usage = ratio.usage();
    let limit = ratio.limit();
    let pressure = decision::classify_ratio(
        denominator_undefined,
        true,
        decision::at_least_percent(&usage, &limit, 80),
        decision::at_least_percent(&usage, &limit, 95),
    );
    let (confidence, next_ratio) = match pressure {
        QuotaPressure::Unavailable => (Confidence::Unavailable, None),
        QuotaPressure::Unknown => (Confidence::Unknown, None),
        QuotaPressure::BelowWatch | QuotaPressure::High | QuotaPressure::Critical => {
            (Confidence::Verified, Some((usage, limit)))
        }
    };
    (pressure, confidence, next_ratio)
}

fn confidence_for_unknown_pressure(pressure: QuotaPressure) -> Confidence {
    match pressure {
        QuotaPressure::Unavailable => Confidence::Unavailable,
        QuotaPressure::Unknown => Confidence::Unknown,
        QuotaPressure::BelowWatch | QuotaPressure::High | QuotaPressure::Critical => {
            Confidence::Verified
        }
    }
}

fn forecast_exhaustion(
    input: &QuotaPressureInput<'_>,
    confidence: Confidence,
    publish_exhaustion: bool,
) -> Result<Option<OffsetDateTime>, QuotaRankingError> {
    let (Some(quota), Some(forecast), Confidence::Verified) =
        (input.quota, input.forecast.as_ref(), confidence)
    else {
        return Ok(None);
    };
    if !publish_exhaustion || input.coverage != CoverageClass::Fresh {
        return Ok(None);
    }
    let forecast_input = QuotaForecastInput::new(quota, forecast.service.clone(), forecast.period);
    let pairing = QuotaForecastPairing::new(&forecast_input, forecast.observations)?;
    match super::quota_forecast::forecast_quota_exhaustion(
        Some(&pairing),
        forecast.window.start,
        forecast.window.end,
        input.coverage,
    )? {
        QuotaForecast::Forecast { exhaustion_at_utc } => Ok(Some(exhaustion_at_utc)),
        QuotaForecast::Unknown => Ok(None),
    }
}

pub(super) fn compare_pressure(left: &RankedQuota<'_>, right: &RankedQuota<'_>) -> Ordering {
    match (left.ratio, right.ratio) {
        (Some((left_usage, left_limit)), Some((right_usage, right_limit))) => {
            descending_ratio_order(
                left,
                right,
                (left_usage, left_limit),
                (right_usage, right_limit),
            )
        }
        (Some(_), None) => Ordering::Greater,
        (None, Some(_)) => Ordering::Less,
        (None, None) => confidence_order(right.confidence).cmp(&confidence_order(left.confidence)),
    }
}

fn descending_pressure(left: QuotaPressure, right: QuotaPressure) -> Ordering {
    if decision::pressure_precedes(left, right) {
        Ordering::Greater
    } else if decision::pressure_precedes(right, left) {
        Ordering::Less
    } else {
        Ordering::Equal
    }
}

fn ascending_pressure(left: QuotaPressure, right: QuotaPressure) -> Ordering {
    if decision::pressure_precedes(left, right) {
        Ordering::Less
    } else if decision::pressure_precedes(right, left) {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

fn descending_ratio_order(
    left: &RankedQuota<'_>,
    right: &RankedQuota<'_>,
    left_ratio: (QuotaQuantity, QuotaQuantity),
    right_ratio: (QuotaQuantity, QuotaQuantity),
) -> Ordering {
    let (left_usage, left_limit) = left_ratio;
    let (right_usage, right_limit) = right_ratio;
    descending_pressure(left.pressure, right.pressure)
        .then_with(|| decision::compare_ratio(&left_usage, &left_limit, &right_usage, &right_limit))
        .then_with(|| {
            right
                .quota
                .map(|quota| quota.account.as_str())
                .cmp(&left.quota.map(|quota| quota.account.as_str()))
        })
        .then_with(|| decision::compare_quantity(&left_usage, &right_usage))
        .then_with(|| decision::compare_quantity(&left_limit, &right_limit))
        .then_with(|| left.exhaustion_at_utc.cmp(&right.exhaustion_at_utc))
}

fn confidence_order(confidence: Confidence) -> u8 {
    match confidence {
        Confidence::Verified => 0,
        Confidence::Unknown => 1,
        Confidence::Unavailable => 2,
    }
}

fn compare_ranked(left: &RankedQuota<'_>, right: &RankedQuota<'_>) -> Ordering {
    match (left.quota, right.quota) {
        (Some(a), Some(b)) => compare_ranked_scopes(a, b, left, right),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn compare_ranked_scopes(
    a: &QuotaValue,
    b: &QuotaValue,
    left: &RankedQuota<'_>,
    right: &RankedQuota<'_>,
) -> Ordering {
    let same_scope = a.region == b.region && a.code == b.code && a.unit == b.unit;
    if !same_scope {
        return a
            .region
            .cmp(&b.region)
            .then_with(|| a.code.as_str().cmp(b.code.as_str()))
            .then_with(|| a.unit.as_str().cmp(b.unit.as_str()));
    }
    match (left.ratio, right.ratio) {
        (Some((left_usage, left_limit)), Some((right_usage, right_limit))) => {
            ascending_pressure(left.pressure, right.pressure)
                .then_with(|| {
                    decision::compare_ratio(&right_usage, &right_limit, &left_usage, &left_limit)
                })
                .then_with(|| a.account.as_str().cmp(b.account.as_str()))
                .then_with(|| decision::compare_quantity(&left_usage, &right_usage))
                .then_with(|| decision::compare_quantity(&left_limit, &right_limit))
                .then_with(|| left.exhaustion_at_utc.cmp(&right.exhaustion_at_utc))
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => confidence_order(left.confidence)
            .cmp(&confidence_order(right.confidence))
            .then_with(|| a.account.as_str().cmp(b.account.as_str())),
    }
}
