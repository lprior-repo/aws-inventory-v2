use crate::evidence::fact::CoverageClass;
use inventory_core::inventory::{AccountId, Region, ServiceId};
use num_bigint::BigUint;
use num_integer::Integer;
use std::ops::{MulAssign, SubAssign};
use thiserror::Error;
use time::OffsetDateTime;

use super::quota_usage_window::{QuotaUsagePoint, QuotaUsageWindowError, UtcWindow};
use super::quota_value::{QuotaCode, QuotaQuantity, QuotaUnit, QuotaValue};

mod decision;
#[cfg(kani)]
mod proofs;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuotaForecast {
    Forecast { exhaustion_at_utc: OffsetDateTime },
    Unknown,
}

pub const MAX_FORECAST_OBSERVATIONS: usize = 65_536;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum QuotaForecastPairingError {
    #[error("quota observation account does not match the quota")]
    AccountMismatch,
    #[error("quota observation region does not match the quota")]
    RegionMismatch,
    #[error("quota observation code does not match the quota")]
    CodeMismatch,
    #[error("quota observation unit does not match the quota")]
    UnitMismatch,
    #[error("quota observation service does not match the forecast input")]
    ServiceMismatch,
    #[error("quota observation period does not match the forecast input")]
    PeriodMismatch,
    #[error("quota forecast exceeds {MAX_FORECAST_OBSERVATIONS} observations")]
    TooManyObservations,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum QuotaForecastIdentityError {
    #[error("quota forecast period is not canonical YYYY-MM")]
    InvalidPeriod,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuotaPeriod {
    year: u16,
    month: u8,
}

impl QuotaPeriod {
    pub fn parse(value: &str) -> Result<Self, QuotaForecastIdentityError> {
        let (year, month) = value
            .split_once('-')
            .filter(|(year, month)| {
                year.len() == 4
                    && month.len() == 2
                    && year
                        .bytes()
                        .chain(month.bytes())
                        .all(|b| b.is_ascii_digit())
            })
            .ok_or(QuotaForecastIdentityError::InvalidPeriod)?;
        let inner_year = year
            .parse::<u16>()
            .map_err(|_| QuotaForecastIdentityError::InvalidPeriod)?;
        let inner_month = month
            .parse::<u8>()
            .map_err(|_| QuotaForecastIdentityError::InvalidPeriod)?;
        if inner_year == 0 || !(1..=12).contains(&inner_month) {
            return Err(QuotaForecastIdentityError::InvalidPeriod);
        }
        Ok(Self {
            year: inner_year,
            month: inner_month,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuotaForecastInput<'quota> {
    quota: &'quota QuotaValue,
    service: ServiceId,
    period: QuotaPeriod,
}

impl<'quota> QuotaForecastInput<'quota> {
    new_from_fields!(pub (quota: &'quota QuotaValue, service: ServiceId, period: QuotaPeriod));
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct QuotaUsageObservation {
        account: AccountId,
        region: Region,
        code: QuotaCode,
        unit: QuotaUnit,
        service: ServiceId,
        period: QuotaPeriod,
        point: QuotaUsagePoint,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuotaUsageObservationInput {
    pub account: AccountId,
    pub region: Region,
    pub code: QuotaCode,
    pub unit: QuotaUnit,
    pub service: ServiceId,
    pub period: QuotaPeriod,
    pub point: QuotaUsagePoint,
}

impl QuotaUsageObservation {
    #[must_use]
    pub fn new(input: QuotaUsageObservationInput) -> Self {
        Self {
            account: input.account,
            region: input.region,
            code: input.code,
            unit: input.unit,
            service: input.service,
            period: input.period,
            point: input.point,
        }
    }
}

pub struct QuotaForecastPairing<'quota> {
    quota: &'quota QuotaValue,
    observations: &'quota [QuotaUsageObservation],
}

impl<'quota> QuotaForecastPairing<'quota> {
    pub fn new(
        input: &QuotaForecastInput<'quota>,
        observations: &'quota [QuotaUsageObservation],
    ) -> Result<Self, QuotaForecastPairingError> {
        if observations.len() > MAX_FORECAST_OBSERVATIONS {
            return Err(QuotaForecastPairingError::TooManyObservations);
        }
        for observation in observations {
            if observation.account != input.quota.account {
                return Err(QuotaForecastPairingError::AccountMismatch);
            }
            if observation.region != input.quota.region {
                return Err(QuotaForecastPairingError::RegionMismatch);
            }
            if observation.code != input.quota.code {
                return Err(QuotaForecastPairingError::CodeMismatch);
            }
            if observation.unit != input.quota.unit {
                return Err(QuotaForecastPairingError::UnitMismatch);
            }
            if observation.service != input.service {
                return Err(QuotaForecastPairingError::ServiceMismatch);
            }
            if observation.period != input.period {
                return Err(QuotaForecastPairingError::PeriodMismatch);
            }
        }
        Ok(Self {
            quota: input.quota,
            observations,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum QuotaForecastError {
    #[error(transparent)]
    UsageWindow(#[from] QuotaUsageWindowError),
}

pub fn forecast_quota_exhaustion(
    pairing: Option<&QuotaForecastPairing<'_>>,
    start: OffsetDateTime,
    end: OffsetDateTime,
    coverage: CoverageClass,
) -> Result<QuotaForecast, QuotaForecastError> {
    let Some(present_pairing) = pairing else {
        return Ok(QuotaForecast::Unknown);
    };
    let window = UtcWindow::new(start, end)?;
    if coverage != CoverageClass::Fresh {
        return Ok(QuotaForecast::Unknown);
    }
    let Some((first, last)) = usage_bounds(present_pairing.observations, &window) else {
        return Ok(QuotaForecast::Unknown);
    };
    let limit = decimal(&present_pairing.quota.limit);
    let forecast = match decision::forecast_samples(first, last, limit) {
        Ok(result) => result,
        Err(()) => wide_forecast(&first, &last, &limit),
    };
    let Some(ns) = forecast else {
        return Ok(QuotaForecast::Unknown);
    };
    Ok(match OffsetDateTime::from_unix_timestamp_nanos(ns) {
        Ok(exhaustion_at_utc) => QuotaForecast::Forecast { exhaustion_at_utc },
        Err(_) => QuotaForecast::Unknown,
    })
}

fn decimal(value: &QuotaQuantity) -> decision::Decimal {
    (value.coefficient(), value.scale())
}

fn wide_forecast(
    first: &decision::Sample,
    last: &decision::Sample,
    limit: &decision::Decimal,
) -> Option<i128> {
    let elapsed = u128::try_from(last.0.checked_sub(first.0)?).ok()?;
    let scale = decision::common_scale(first.1, last.1, *limit);
    let normalize = |(coefficient, places): decision::Decimal| {
        let factor = decision::scale_quantity(1, places, scale)?;
        let mut normalized = BigUint::from(coefficient);
        normalized.mul_assign(factor);
        Some(normalized)
    };
    let start = normalize(first.1)?;
    let mut end = normalize(last.1)?;
    let mut ceiling = normalize(*limit)?;
    if elapsed == 0 || start >= end || end >= ceiling {
        return None;
    }
    ceiling.sub_assign(&end);
    end.sub_assign(start);
    ceiling.mul_assign(elapsed);
    let duration = ceiling.div_ceil(&end);
    last.0.checked_add(i128::try_from(duration).ok()?)
}

fn usage_bounds(
    observations: &[QuotaUsageObservation],
    window: &UtcWindow,
) -> Option<(decision::Sample, decision::Sample)> {
    let range = window.start()..=window.end();
    let mut selected = observations
        .iter()
        .map(|row| row.point)
        .filter(|point| range.contains(&point.timestamp()));
    let initial = selected.next()?;
    let first = (
        initial.timestamp().unix_timestamp_nanos(),
        decimal(&initial.usage()?),
    );
    let mut bounds = decision::Bounds {
        first,
        last: first,
        first_conflict: false,
        last_conflict: false,
    };
    for point in selected {
        let sample = (
            point.timestamp().unix_timestamp_nanos(),
            decimal(&point.usage()?),
        );
        bounds = decision::include_sample(bounds, sample);
    }
    if bounds.first_conflict || bounds.last_conflict {
        return None;
    }
    Some((bounds.first, bounds.last))
}
