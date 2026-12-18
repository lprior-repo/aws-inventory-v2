use crate::evidence::fact::CoverageClass;
use inventory_core::inventory::{AccountId, Region, ServiceId};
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
        let year = year
            .parse::<u16>()
            .map_err(|_| QuotaForecastIdentityError::InvalidPeriod)?;
        let month = month
            .parse::<u8>()
            .map_err(|_| QuotaForecastIdentityError::InvalidPeriod)?;
        if year == 0 || !(1..=12).contains(&month) {
            return Err(QuotaForecastIdentityError::InvalidPeriod);
        }
        Ok(Self { year, month })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuotaForecastInput<'quota> {
    quota: &'quota QuotaValue,
    service: ServiceId,
    period: QuotaPeriod,
}

impl<'quota> QuotaForecastInput<'quota> {
    pub fn new(quota: &'quota QuotaValue, service: ServiceId, period: QuotaPeriod) -> Self {
        Self {
            quota,
            service,
            period,
        }
    }
}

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

impl QuotaUsageObservation {
    pub fn new(
        account: AccountId,
        region: Region,
        code: QuotaCode,
        unit: QuotaUnit,
        service: ServiceId,
        period: QuotaPeriod,
        point: QuotaUsagePoint,
    ) -> Self {
        Self {
            account,
            region,
            code,
            unit,
            service,
            period,
            point,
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
    let Some(pairing) = pairing else {
        return Ok(QuotaForecast::Unknown);
    };
    let window = UtcWindow::new(start, end)?;
    if coverage != CoverageClass::Fresh {
        return Ok(QuotaForecast::Unknown);
    }
    let Some((first, last)) = usage_bounds(pairing.observations, window) else {
        return Ok(QuotaForecast::Unknown);
    };
    Ok(forecast_in_window(pairing.quota, first, last))
}

fn forecast_in_window(
    quota: &QuotaValue,
    (first_time, first_usage): (OffsetDateTime, QuotaQuantity),
    (last_time, last_usage): (OffsetDateTime, QuotaQuantity),
) -> QuotaForecast {
    let scale = quota
        .limit
        .scale()
        .max(first_usage.scale())
        .max(last_usage.scale());
    let (Some(limit), Some(first_value), Some(last_value)) = (
        decision::scale_quantity(quota.limit.coefficient(), quota.limit.scale(), scale),
        decision::scale_quantity(first_usage.coefficient(), first_usage.scale(), scale),
        decision::scale_quantity(last_usage.coefficient(), last_usage.scale(), scale),
    ) else {
        return QuotaForecast::Unknown;
    };
    let first_ns = first_time.unix_timestamp_nanos();
    let last_ns = last_time.unix_timestamp_nanos();
    let Some(elapsed_ns) = last_ns
        .checked_sub(first_ns)
        .and_then(|elapsed| u128::try_from(elapsed).ok())
    else {
        return QuotaForecast::Unknown;
    };
    let Some(exhaustion_ns) = decision::forecast_from_usage(
        first_value,
        last_value,
        limit,
        last_ns,
        elapsed_ns,
        first_time < last_time,
    ) else {
        return QuotaForecast::Unknown;
    };
    let Ok(exhaustion_at_utc) = OffsetDateTime::from_unix_timestamp_nanos(exhaustion_ns) else {
        return QuotaForecast::Unknown;
    };

    QuotaForecast::Forecast { exhaustion_at_utc }
}

type UsageSample = (OffsetDateTime, QuotaQuantity);

fn usage_bounds(
    observations: &[QuotaUsageObservation],
    window: UtcWindow,
) -> Option<(UsageSample, UsageSample)> {
    let mut selected = observations
        .iter()
        .map(|row| row.point)
        .filter(|point| (window.start()..=window.end()).contains(&point.timestamp()));
    let initial = selected.next()?;
    let mut first = (initial.timestamp(), initial.usage()?);
    let mut last = first;
    for point in selected {
        let sample = (point.timestamp(), point.usage()?);
        if sample.0 < first.0 {
            first = sample;
        } else if sample.0 >= last.0 {
            last = sample;
        }
    }
    Some((first, last))
}
