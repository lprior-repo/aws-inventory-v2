//! Flux obligations for the production ElastiCache and Redshift idle kernels.

#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wother01/decision.rs"]
mod decision;
#[path = "../../crates/assessment/src/waste/wother01/flux_core.rs"]
mod flux_core;

use decision::{MetricReading, MetricUnit, NotAssessedReason};

#[cfg_attr(
    flux,
    flux::sig(fn(value: u64{value <= 1000000000}, threshold: u64{threshold <= 1000000000}) -> bool[value == threshold])
)]
fn elasticache_count_threshold_is_exact(value: u64, threshold: u64) -> bool {
    match decision::reading_is_at_threshold(
        MetricReading::Count(value),
        MetricUnit::Count,
        MetricReading::Count(threshold),
    ) {
        Ok(result) => result == (value == threshold),
        Err(_) => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn elasticache_zero_count_is_idle() -> bool {
    matches!(
        decision::reading_is_at_threshold(
            MetricReading::Count(0),
            MetricUnit::Count,
            MetricReading::Count(0),
        ),
        Ok(true)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn elasticache_adjacent_count_is_active() -> bool {
    matches!(
        decision::reading_is_at_threshold(
            MetricReading::Count(1),
            MetricUnit::Count,
            MetricReading::Count(0),
        ),
        Ok(false)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn elasticache_out_of_range_count_is_rejected() -> bool {
    matches!(
        decision::reading_is_at_threshold(
            MetricReading::Count(decision::MAX_COUNT + 1),
            MetricUnit::Count,
            MetricReading::Count(0),
        ),
        Err(NotAssessedReason::ValueOutOfRange)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn elasticache_wrong_unit_is_rejected() -> bool {
    matches!(
        decision::reading_is_at_threshold(
            MetricReading::PercentMilli(0),
            MetricUnit::Count,
            MetricReading::PercentMilli(0),
        ),
        Err(NotAssessedReason::WrongUnit)
    )
}

#[cfg_attr(
    flux,
    flux::sig(fn(value: u32{value <= 100000}, threshold: u32{threshold <= 100000}) -> bool[value == threshold])
)]
fn redshift_cpu_threshold_is_exact(value: u32, threshold: u32) -> bool {
    match decision::reading_is_at_threshold(
        MetricReading::PercentMilli(value),
        MetricUnit::Percent,
        MetricReading::PercentMilli(threshold),
    ) {
        Ok(result) => result == (value == threshold),
        Err(_) => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn redshift_zero_cpu_is_idle() -> bool {
    matches!(
        decision::reading_is_at_threshold(
            MetricReading::PercentMilli(0),
            MetricUnit::Percent,
            MetricReading::PercentMilli(0),
        ),
        Ok(true)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn redshift_adjacent_cpu_is_active() -> bool {
    matches!(
        decision::reading_is_at_threshold(
            MetricReading::PercentMilli(1),
            MetricUnit::Percent,
            MetricReading::PercentMilli(0),
        ),
        Ok(false)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn redshift_out_of_range_cpu_is_rejected() -> bool {
    matches!(
        decision::reading_is_at_threshold(
            MetricReading::PercentMilli(decision::MAX_PERCENT_MILLI + 1),
            MetricUnit::Percent,
            MetricReading::PercentMilli(0),
        ),
        Err(NotAssessedReason::ValueOutOfRange)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn redshift_zero_connections_is_idle() -> bool {
    matches!(
        decision::reading_is_at_threshold(
            MetricReading::Count(0),
            MetricUnit::Count,
            MetricReading::Count(0),
        ),
        Ok(true)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn redshift_adjacent_connections_is_active() -> bool {
    matches!(
        decision::reading_is_at_threshold(
            MetricReading::Count(1),
            MetricUnit::Count,
            MetricReading::Count(0),
        ),
        Ok(false)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn redshift_wrong_unit_is_rejected() -> bool {
    matches!(
        decision::reading_is_at_threshold(
            MetricReading::Count(0),
            MetricUnit::Percent,
            MetricReading::Count(0),
        ),
        Err(NotAssessedReason::WrongUnit)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn redshift_out_of_range_connections_is_rejected() -> bool {
    matches!(
        decision::reading_is_at_threshold(
            MetricReading::Count(decision::MAX_COUNT + 1),
            MetricUnit::Count,
            MetricReading::Count(0),
        ),
        Err(NotAssessedReason::ValueOutOfRange)
    )
}

#[cfg_attr(
    flux,
    flux::sig(fn(start: i64{0 <= start && start % 86400000 == 0 && start <= 9223372036854775807 - 2592000000}) -> bool[true])
)]
fn elasticache_valid_window_end_is_exact(start: i64) -> bool {
    match flux_core::window_end(start, 30) {
        Ok(end) => end == start + 2592000000,
        Err(_) => false,
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(start: i64{start < 0 || start % 86400000 != 0}) -> bool[true])
)]
fn elasticache_inadmissible_window_is_rejected(start: i64) -> bool {
    matches!(
        flux_core::window_end(start, 30),
        Err(NotAssessedReason::InvalidWindow)
    )
}

#[cfg_attr(
    flux,
    flux::sig(fn(start: i64{0 <= start && start % 86400000 == 0 && start <= 9223372036854775807 - 2592000000}) -> bool[true])
)]
fn redshift_valid_window_end_is_exact(start: i64) -> bool {
    match flux_core::window_end(start, 30) {
        Ok(end) => end == start + 2592000000,
        Err(_) => false,
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(start: i64{start < 0 || start % 86400000 != 0}) -> bool[true])
)]
fn redshift_inadmissible_window_is_rejected(start: i64) -> bool {
    matches!(
        flux_core::window_end(start, 30),
        Err(NotAssessedReason::InvalidWindow)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn elasticache_partial_lookback_is_rejected() -> bool {
    matches!(
        flux_core::window_end(0, 29),
        Err(NotAssessedReason::InvalidLookback)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn redshift_partial_lookback_is_rejected() -> bool {
    matches!(
        flux_core::window_end(0, 29),
        Err(NotAssessedReason::InvalidLookback)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn elasticache_overflowing_window_is_rejected() -> bool {
    let start = i64::MAX - (i64::MAX % decision::DAY_MS);
    matches!(
        flux_core::window_end(start, 30),
        Err(NotAssessedReason::InvalidWindow)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn redshift_overflowing_window_is_rejected() -> bool {
    let start = i64::MAX - (i64::MAX % decision::DAY_MS);
    matches!(
        flux_core::window_end(start, 30),
        Err(NotAssessedReason::InvalidWindow)
    )
}
