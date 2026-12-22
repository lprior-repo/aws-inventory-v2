#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(storage_gib: i128{storage_gib >= 0 && (rate == 0 || storage_gib <= i128::MAX / rate)}, rate: i128{rate >= 0}) -> Option<i128>)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (storage_gib >= 0 && rate >= 0 && i128::MIN as int <= storage_gib as int * rate as int && storage_gib as int * rate as int <= i128::MAX as int),
    (result is Some) ==> result->Some_0 as int == storage_gib as int * rate as int,
))]
pub(crate) fn checked_monthly_cost(storage_gib: i128, rate: i128) -> Option<i128> {
    if storage_gib < 0 || rate < 0 {
        return None;
    }
    storage_gib.checked_mul(rate)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(cost: i128{cost >= 0}, scale: i128{scale > 0}) -> Option<i128[cost / scale]>[true]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires cost >= 0, scale > 0, ensures
    (result is Some) == (scale != 0 && !(cost == i128::MIN && scale == -1)),
    (result is Some && cost >= 0 && scale > 0) ==> result->Some_0 as int == cost as int / scale as int,
))]
fn checked_scale_quotient(cost: i128, scale: i128) -> Option<i128> {
    cost.checked_div(scale)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (cost > 0 && (threshold <= 0 || (scale > 0 && cost / scale >= threshold))),
))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128, scale: i128{scale > 0}) -> bool{result: result == (cost > 0 && (threshold <= 0 || cost / scale >= threshold))}))]
pub(crate) fn meets_threshold(cost: i128, threshold: i128, scale: i128) -> bool {
    if cost <= 0 {
        return false;
    }
    if threshold <= 0 {
        return true;
    }
    if scale <= 0 {
        return false;
    }
    match checked_scale_quotient(cost, scale) {
        Some(quotient) => quotient >= threshold,
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(has_retention: bool) -> bool{result: result == !has_retention}))]
pub(crate) fn indefinite_retention(has_retention: bool) -> bool {
    !has_retention
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (days_ago > stale_after_days)))]
#[cfg_attr(flux, flux::sig(fn(days_ago: i128{days_ago >= 0}, stale_after_days: i128{stale_after_days > 0}) -> bool{result: result == (days_ago > stale_after_days)}))]
pub(crate) fn past_stale_threshold(days_ago: i128, stale_after_days: i128) -> bool {
    days_ago > stale_after_days
}
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StaleRemediation {
    DeleteStaleGroup,
}

#[cfg(inventory_verus)]
verus! {
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaleRemediation {
    DeleteStaleGroup,
}
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StalePricing {
    NotStale,
    BelowThreshold {
        monthly_cost: i128,
    },
    Priced {
        monthly_savings: i128,
        remediation: Option<StaleRemediation>,
    },
}

#[cfg(inventory_verus)]
verus! {
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StalePricing {
    NotStale,
    BelowThreshold { monthly_cost: i128 },
    Priced { monthly_savings: i128, remediation: Option<StaleRemediation> },
}
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_stale_pricing_spec(days_ago, stale_after_days, monthly_cost, threshold, retention_locked, remediation),
))]
pub(crate) fn classify_stale_pricing(
    days_ago: i128,
    stale_after_days: i128,
    monthly_cost: i128,
    threshold: i128,
    retention_locked: bool,
    remediation: StaleRemediation,
) -> StalePricing {
    if days_ago <= stale_after_days {
        return StalePricing::NotStale;
    }
    if meets_threshold(monthly_cost, threshold, 10_000_000_000) {
        StalePricing::Priced {
            monthly_savings: monthly_cost,
            remediation: if retention_locked {
                None
            } else {
                Some(remediation)
            },
        }
    } else {
        StalePricing::BelowThreshold { monthly_cost }
    }
}

#[cfg(inventory_verus)]
verus! {
pub open spec fn classify_stale_pricing_spec(
    days_ago: i128,
    stale_after_days: i128,
    monthly_cost: i128,
    threshold: i128,
    retention_locked: bool,
    remediation: StaleRemediation,
) -> StalePricing {
    if days_ago <= stale_after_days {
        StalePricing::NotStale
    } else if monthly_cost > 0 && (threshold <= 0 || monthly_cost / 10_000_000_000 >= threshold) {
        StalePricing::Priced {
            monthly_savings: monthly_cost,
            remediation: if retention_locked { None } else { Some(remediation) },
        }
    } else {
        StalePricing::BelowThreshold { monthly_cost }
    }
}
}
