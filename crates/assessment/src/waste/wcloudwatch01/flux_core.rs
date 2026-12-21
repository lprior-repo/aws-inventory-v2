//! Pure decision kernels shared by CloudWatch production assessment and Flux proofs.

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(storage_gib: i128{0 <= storage_gib}, rate: i128{0 <= rate}) -> Option<i128[storage_gib * rate]))]
pub(crate) fn checked_monthly_cost(storage_gib: i128, rate: i128) -> Option<i128> {
    if storage_gib == 0 {
        Some(0)
    } else if rate > i128::MAX / storage_gib {
        None
    } else {
        let cost = storage_gib * rate;
        Some(cost)
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128, scale: i128[10_000_000_000]) -> bool[cost > 0 && (threshold <= 0 || (0 < threshold && threshold <= i128::MAX / scale && cost >= threshold * scale))]))]
pub(crate) fn meets_threshold(cost: i128, threshold: i128, scale: i128) -> bool {
    if cost <= 0 {
        return false;
    }
    if threshold <= 0 {
        return true;
    }
    match threshold.checked_mul(scale) {
        Some(scaled_threshold) => cost >= scaled_threshold,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(retention_days: Option<i128>) -> bool[retention_days.is_none()]))]
pub(crate) fn indefinite_retention(retention_days: Option<i128>) -> bool {
    retention_days.is_none()
}

#[cfg_attr(flux, flux::sig(fn(days_ago: i128, stale_after_days: i128) -> bool[days_ago > stale_after_days]))]
pub(crate) fn past_stale_threshold(days_ago: i128, stale_after_days: i128) -> bool {
    days_ago > stale_after_days
}

#[cfg_attr(flux, flux::sig(fn(days_ago: Option<i128>, stale_after_days: i128) -> bool[match days_ago { Some(days) => days >= 0 && stale_after_days > 0 && days > stale_after_days, None => false }]))]
pub(crate) fn stale_observation(days_ago: Option<i128>, stale_after_days: i128) -> bool {
    match days_ago {
        Some(days) => {
            days >= 0 && stale_after_days > 0 && past_stale_threshold(days, stale_after_days)
        }
        None => false,
    }
}
