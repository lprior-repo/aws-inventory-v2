#[path = "../../crates/assessment/src/waste/wbalancing04/decision.rs"]
pub mod decision;

#[cfg_attr(flux, flux::sig(fn(elapsed_ms: i64, lookback_ms: i64, buckets: u32, expected_buckets: u32, complete: bool) -> bool{v: v == (complete && lookback_ms > 0 && buckets == expected_buckets && elapsed_ms == lookback_ms)}))]
pub fn duration_contract(
    elapsed_ms: i64,
    lookback_ms: i64,
    buckets: u32,
    expected_buckets: u32,
    complete: bool,
) -> bool {
    decision::duration_matches(elapsed_ms, lookback_ms, buckets, expected_buckets, complete)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn exact_orphan_lookback_is_complete() -> bool {
    decision::duration_matches(
        14i64 * 24i64 * 60i64 * 60i64 * 1000i64,
        14i64 * 24i64 * 60i64 * 60i64 * 1000i64,
        14u32 * 24u32,
        14u32 * 24u32,
        true,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn incomplete_orphan_lookback_is_rejected() -> bool {
    decision::duration_matches(
        14i64 * 24i64 * 60i64 * 60i64 * 1000i64,
        14i64 * 24i64 * 60i64 * 60i64 * 1000i64,
        14u32 * 24u32,
        14u32 * 24u32,
        false,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn wrong_offhours_bucket_count_is_rejected() -> bool {
    decision::duration_matches(
        30i64 * 24i64 * 60i64 * 60i64 * 1000i64,
        30i64 * 24i64 * 60i64 * 60i64 * 1000i64,
        30u32 * 8u32 + 1u32,
        30u32 * 8u32,
        true,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn exact_offhours_threshold_is_included() -> bool {
    decision::within_threshold(
        10i128 * decision::DECIMAL_SCALE,
        10i128 * decision::DECIMAL_SCALE,
    )
}

#[cfg_attr(flux, flux::sig(fn(requests: i128, threshold: i128) -> bool{v: v == (requests >= 0 && requests <= threshold)}))]
pub fn threshold_contract(requests: i128, threshold: i128) -> bool {
    decision::within_threshold(requests, threshold)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn one_below_offhours_threshold_is_included() -> bool {
    decision::within_threshold(
        10i128 * decision::DECIMAL_SCALE - 1i128,
        10i128 * decision::DECIMAL_SCALE,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn one_above_offhours_threshold_is_excluded() -> bool {
    decision::within_threshold(
        10i128 * decision::DECIMAL_SCALE + 1i128,
        10i128 * decision::DECIMAL_SCALE,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn negative_measurement_is_not_credible_zero() -> bool {
    decision::within_threshold(-1i128, 10i128 * decision::DECIMAL_SCALE)
}
