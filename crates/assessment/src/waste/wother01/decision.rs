#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetricUnit {
    Count,
    Percent,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricReading {
    Count(u64),
    PercentMilli(u32),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    pub timestamp_ms: i64,
    pub reading: MetricReading,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidLookback,
    InvalidWindow,
    InvalidIdentifier,
    EmptySeries,
    TooManySamples,
    DuplicateSample,
    OutOfOrderSample,
    TimestampOutOfRange,
    PartialWindow,
    ValueOutOfRange,
    WrongMetric,
    WrongSource,
    WrongUnit,
    WrongStatistic,
    WrongScope,
    PartialNodeCoverage,
    DuplicateNode,
    NodeOutOfScope,
    ClusterIdentityMismatch,
    RegionIdentityMismatch,
    ScopeIdentityMismatch,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_DAILY_POINTS: usize = 30;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_COUNT: u64 = 1_000_000_000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_PERCENT_MILLI: u32 = 100_000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const DAY_MS: i64 = 86_400_000;

/// Compare a validated count observation with its policy threshold.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (value == threshold),))]
pub(crate) fn count_at_threshold(value: u64, threshold: u64) -> bool {
    value == threshold
}

/// Compare a validated percent-in-milli observation with its policy threshold.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (value == threshold),))]
pub(crate) fn percent_at_threshold(value: u32, threshold: u32) -> bool {
    value == threshold
}

#[cfg(inventory_verus)]
verus! {
    /// The typed reading decision, including the two unknown-evidence cases.
    pub open spec fn reading_threshold_spec(
        reading: MetricReading,
        unit: MetricUnit,
        threshold: MetricReading,
    ) -> Result<bool, NotAssessedReason> {
        match (reading, threshold, unit) {
            (MetricReading::Count(value), MetricReading::Count(threshold), MetricUnit::Count) => {
                if value <= MAX_COUNT && threshold <= MAX_COUNT {
                    Ok(value == threshold)
                } else {
                    Err(NotAssessedReason::ValueOutOfRange)
                }
            }
            (
                MetricReading::PercentMilli(value),
                MetricReading::PercentMilli(threshold),
                MetricUnit::Percent,
            ) => {
                if value <= MAX_PERCENT_MILLI && threshold <= MAX_PERCENT_MILLI {
                    Ok(value == threshold)
                } else {
                    Err(NotAssessedReason::ValueOutOfRange)
                }
            }
            _ => Err(NotAssessedReason::WrongUnit),
        }
    }

    /// Exact daily-window decision used by the executable recursive validator.
    /// Pair ordering and metadata are checked by the caller before this core;
    /// this relation covers the daily range, partial-window, and reading fold.
    pub open spec fn series_validation_spec(
        samples: Seq<Sample>,
        index: int,
        unit: MetricUnit,
        threshold: MetricReading,
        start: i64,
        end: i64,
        all_zero: bool,
    ) -> Result<bool, NotAssessedReason>
        recommends 0 <= index && index <= samples.len()
        decreases samples.len() - index
    {
        if index >= samples.len() {
            Ok(all_zero)
        } else {
            let sample = samples[index];
            if sample.timestamp_ms < start || sample.timestamp_ms >= end {
                Err(NotAssessedReason::TimestampOutOfRange)
            } else if (sample.timestamp_ms as int)
                != (start as int) + index * (DAY_MS as int)
            {
                Err(NotAssessedReason::PartialWindow)
            } else {
                match reading_threshold_spec(sample.reading, unit, threshold) {
                    Ok(at_threshold) => series_validation_spec(
                        samples,
                        index + 1,
                        unit,
                        threshold,
                        start,
                        end,
                        all_zero && at_threshold,
                    ),
                    Err(reason) => Err(reason),
                }
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == reading_threshold_spec(reading, unit, threshold),
))]
fn reading_is_at_threshold(
    reading: MetricReading,
    unit: MetricUnit,
    threshold: MetricReading,
) -> Result<bool, NotAssessedReason> {
    match (reading, threshold, unit) {
        (MetricReading::Count(value), MetricReading::Count(threshold), MetricUnit::Count)
            if value <= MAX_COUNT && threshold <= MAX_COUNT =>
        {
            Ok(count_at_threshold(value, threshold))
        }
        (
            MetricReading::PercentMilli(value),
            MetricReading::PercentMilli(threshold),
            MetricUnit::Percent,
        ) if value <= MAX_PERCENT_MILLI && threshold <= MAX_PERCENT_MILLI => {
            Ok(percent_at_threshold(value, threshold))
        }
        (MetricReading::Count(_), MetricReading::Count(_), MetricUnit::Count)
        | (MetricReading::PercentMilli(_), MetricReading::PercentMilli(_), MetricUnit::Percent) => {
            Err(NotAssessedReason::ValueOutOfRange)
        }
        _ => Err(NotAssessedReason::WrongUnit),
    }
}

/// Validate one daily point and then the remaining bounded suffix.
///
/// The caller supplies at most thirty points and a checked window start. The
/// recursion is therefore bounded by the production window, while the exact
/// postcondition lets callers reason about active and unknown decisions rather
/// than merely about isolated numeric comparisons.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        index <= samples.len(),
        samples.len() == MAX_DAILY_POINTS,
        start >= 0,
        (start as int) <= (i64::MAX as int) - (MAX_DAILY_POINTS as int) * (DAY_MS as int),
    ensures
        result == series_validation_spec(
            samples@, index as int, unit, threshold, start, end, all_zero,
        ),
    decreases samples.len() - index,
))]
fn validate_series_from(
    samples: &[Sample],
    index: usize,
    unit: MetricUnit,
    threshold: MetricReading,
    start: i64,
    end: i64,
    all_zero: bool,
) -> Result<bool, NotAssessedReason> {
    let Some(sample) = samples.get(index).copied() else {
        return Ok(all_zero);
    };
    if sample.timestamp_ms < start || sample.timestamp_ms >= end {
        return Err(NotAssessedReason::TimestampOutOfRange);
    }
    let day_index = i64::try_from(index).map_err(|_| NotAssessedReason::InvalidWindow)?;
    let day_offset = day_index
        .checked_mul(DAY_MS)
        .ok_or(NotAssessedReason::InvalidWindow)?;
    let expected = start
        .checked_add(day_offset)
        .ok_or(NotAssessedReason::InvalidWindow)?;
    if sample.timestamp_ms != expected {
        return Err(NotAssessedReason::PartialWindow);
    }
    let at_threshold = reading_is_at_threshold(sample.reading, unit, threshold)?;
    validate_series_from(
        samples,
        index + 1,
        unit,
        threshold,
        start,
        end,
        all_zero && at_threshold,
    )
}

/// Shared production daily-series validator used after metadata and pair-order
/// checks. Its contract is the actual timestamp/reading decision, not a second
/// numeric model maintained only by the proof harness.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        samples.len() == MAX_DAILY_POINTS,
        start >= 0,
        (start as int) <= (i64::MAX as int) - (MAX_DAILY_POINTS as int) * (DAY_MS as int),
    ensures
        result == series_validation_spec(
            samples@, 0, unit, threshold, start, end, true,
        ),
))]
pub(crate) fn validate_series(
    samples: &[Sample],
    unit: MetricUnit,
    threshold: MetricReading,
    start: i64,
    end: i64,
) -> Result<bool, NotAssessedReason> {
    validate_series_from(samples, 0, unit, threshold, start, end, true)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SeriesDecision {
    Idle,
    Active,
    Unknown(NotAssessedReason),
}

/// Map the shared validator result to the decision consumed by both classifiers.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(decision => ensures
    match result {
        Ok(true) => decision == SeriesDecision::Idle,
        Ok(false) => decision == SeriesDecision::Active,
        Err(reason) => decision == SeriesDecision::Unknown(reason),
    },
))]
pub(crate) fn classify_decision(result: Result<bool, NotAssessedReason>) -> SeriesDecision {
    match result {
        Ok(true) => SeriesDecision::Idle,
        Ok(false) => SeriesDecision::Active,
        Err(reason) => SeriesDecision::Unknown(reason),
    }
}
