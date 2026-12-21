//! Flux checks call the same pure Balancing decision core used in production.

#[path = "../../crates/assessment/src/waste/wbalancing04/decision.rs"]
mod decision;

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_orphan_lookback_is_complete() -> bool {
    decision::duration_matches(
        14 * 24 * 60 * 60 * 1000,
        14 * 24 * 60 * 60 * 1000,
        14 * 24,
        14 * 24,
        true,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn incomplete_orphan_lookback_is_rejected() -> bool {
    decision::duration_matches(
        14 * 24 * 60 * 60 * 1000,
        14 * 24 * 60 * 60 * 1000,
        14 * 24,
        14 * 24,
        false,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn wrong_offhours_bucket_count_is_rejected() -> bool {
    decision::duration_matches(
        30 * 24 * 60 * 60 * 1000,
        30 * 24 * 60 * 60 * 1000,
        30 * 8 + 1,
        30 * 8,
        true,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_offhours_threshold_is_included() -> bool {
    decision::within_threshold(10 * decision::DECIMAL_SCALE, 10 * decision::DECIMAL_SCALE)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn one_below_offhours_threshold_is_included() -> bool {
    decision::within_threshold(10 * decision::DECIMAL_SCALE - 1, 10 * decision::DECIMAL_SCALE)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn one_above_offhours_threshold_is_excluded() -> bool {
    decision::within_threshold(10 * decision::DECIMAL_SCALE + 1, 10 * decision::DECIMAL_SCALE)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_measurement_is_not_credible_zero() -> bool {
    decision::within_threshold(-1, 10 * decision::DECIMAL_SCALE)
}
