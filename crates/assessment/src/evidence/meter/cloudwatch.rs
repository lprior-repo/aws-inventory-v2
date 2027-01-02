use inventory_fleet_core::Partition;

use super::{MeterError, SampleOrigin, TimestampUnit, Window, align_timestamp};

const MINUTE_MS: i64 = 60_000;
const FIVE_MINUTES_MS: i64 = 5 * MINUTE_MS;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;
const HIGH_RES_RETENTION_MS: i64 = 3 * HOUR_MS;
const MINUTE_RETENTION_MS: i64 = 15 * DAY_MS;
const FIVE_MINUTE_RETENTION_MS: i64 = 63 * DAY_MS;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CloudWatchPeriod {
    MetricQuery,
    AlarmEvaluation,
}

fn period_alignment(bucket_ms: i64, period: CloudWatchPeriod) -> Result<i64, MeterError> {
    match bucket_ms {
        1_000 | 5_000 if period != CloudWatchPeriod::AlarmEvaluation => Ok(bucket_ms),
        10_000 | 20_000 | 30_000 => Ok(bucket_ms),
        ms if ms > 0 && ms.checked_rem(MINUTE_MS) == Some(0) => Ok(MINUTE_MS),
        _ => Err(MeterError::BucketMs(bucket_ms)),
    }
}

pub(super) fn validate_cloudwatch_period(
    start_ms: i64,
    bucket_ms: i64,
    period: CloudWatchPeriod,
) -> Result<(), MeterError> {
    let alignment = period_alignment(bucket_ms, period)?;
    if period != CloudWatchPeriod::AlarmEvaluation && start_ms.checked_rem(alignment) != Some(0) {
        return Err(MeterError::UnalignedStart(start_ms));
    }
    Ok(())
}

fn validate_metric_request(
    window: &Window,
    period: CloudWatchPeriod,
    requested_start_ms: i64,
    requested_at_ms: i64,
) -> Result<(), MeterError> {
    align_timestamp(TimestampUnit::Millis, requested_start_ms)?;
    align_timestamp(TimestampUnit::Millis, requested_at_ms)?;
    if requested_start_ms > requested_at_ms || requested_start_ms > window.end_ms {
        return Err(MeterError::InvalidProvenance);
    }
    let age_ms = requested_at_ms
        .checked_sub(requested_start_ms)
        .ok_or(MeterError::TimestampOverflow)?;
    let base_alignment = period_alignment(window.bucket_ms, period)?;
    let alignment = match age_ms {
        age if age < HIGH_RES_RETENTION_MS => base_alignment,
        age if age < MINUTE_RETENTION_MS => MINUTE_MS,
        age if age < FIVE_MINUTE_RETENTION_MS => FIVE_MINUTES_MS,
        _ => HOUR_MS,
    };
    if alignment > base_alignment && window.bucket_ms.checked_rem(alignment) != Some(0) {
        return Err(MeterError::BucketMs(window.bucket_ms));
    }
    let effective_start_ms = requested_start_ms
        .checked_rem_euclid(alignment)
        .and_then(|remainder| requested_start_ms.checked_sub(remainder))
        .ok_or(MeterError::TimestampOverflow)?;
    if window.start_ms != effective_start_ms {
        return Err(MeterError::UnalignedStart(window.start_ms));
    }
    Ok(())
}

fn is_cloudwatch(service: &str) -> bool {
    service.eq_ignore_ascii_case("cloudwatch") || service.eq_ignore_ascii_case("monitoring")
}

fn arn_period(remainder: &str) -> Result<Option<CloudWatchPeriod>, MeterError> {
    let mut fields = remainder.splitn(6, ':');
    let partition = fields.next().ok_or(MeterError::InvalidProvenance)?;
    let service = fields.next().ok_or(MeterError::InvalidProvenance)?;
    let inner_partition = match partition {
        "aws" => Partition::Aws,
        "aws-cn" => Partition::AwsCn,
        "aws-us-gov" => Partition::AwsUsGov,
        _ => return Err(MeterError::InvalidProvenance),
    };
    let region = fields.next().ok_or(MeterError::InvalidProvenance)?;
    let account = fields.next().ok_or(MeterError::InvalidProvenance)?;
    let kind = fields.next().ok_or(MeterError::InvalidProvenance)?;
    let name = fields.next();
    if service.is_empty()
        || !service
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        || (!region.is_empty() && !inner_partition.accepts_region(region))
        || (!account.is_empty()
            && (account.len() != 12 || !account.bytes().all(|digit| digit.is_ascii_digit())))
        || kind.trim().is_empty()
    {
        return Err(MeterError::InvalidProvenance);
    }
    if !is_cloudwatch(service) {
        return Ok(None);
    }
    let resolved_name = name.ok_or(MeterError::InvalidProvenance)?;
    if region.is_empty()
        || account.is_empty()
        || resolved_name.trim().is_empty()
        || resolved_name.chars().any(char::is_control)
    {
        return Err(MeterError::InvalidProvenance);
    }
    if kind.eq_ignore_ascii_case("alarm") {
        Ok(Some(CloudWatchPeriod::AlarmEvaluation))
    } else if kind.eq_ignore_ascii_case("metric") {
        Ok(Some(CloudWatchPeriod::MetricQuery))
    } else {
        Err(MeterError::InvalidProvenance)
    }
}

fn source_period(source: &str) -> Result<Option<CloudWatchPeriod>, MeterError> {
    let (prefix, operation) = match source.split_once(':') {
        Some((prefix, operation)) => (prefix, Some(operation)),
        None => (source, None),
    };
    let trimmed_prefix = prefix.trim();
    if trimmed_prefix.eq_ignore_ascii_case("arn") {
        return arn_period(operation.ok_or(MeterError::InvalidProvenance)?);
    }
    if !is_cloudwatch(trimmed_prefix) {
        return Ok(None);
    }
    let period = match operation.map(str::trim) {
        None => CloudWatchPeriod::MetricQuery,
        Some(present_operation)
            if present_operation.eq_ignore_ascii_case("GetMetricData")
                || present_operation.eq_ignore_ascii_case("GetMetricStatistics") =>
        {
            CloudWatchPeriod::MetricQuery
        }
        _ => return Err(MeterError::InvalidProvenance),
    };
    Ok(Some(period))
}

pub(super) fn validate_source_window(
    window: &Window,
    source: &str,
    origin: SampleOrigin,
) -> Result<(), MeterError> {
    match (source_period(source)?, origin) {
        (
            Some(period @ CloudWatchPeriod::MetricQuery),
            SampleOrigin::CloudWatchMetric {
                requested_start_ms,
                requested_at_ms,
            },
        ) => validate_metric_request(window, period, requested_start_ms, requested_at_ms),
        (Some(CloudWatchPeriod::MetricQuery), SampleOrigin::Observed)
        | (_, SampleOrigin::CloudWatchMetric { .. }) => Err(MeterError::InvalidProvenance),
        (Some(period), SampleOrigin::Observed | SampleOrigin::Derived | SampleOrigin::Unknown) => {
            validate_cloudwatch_period(window.start_ms, window.bucket_ms, period)
        }
        (None, SampleOrigin::Observed | SampleOrigin::Derived | SampleOrigin::Unknown) => Ok(()),
    }
}
