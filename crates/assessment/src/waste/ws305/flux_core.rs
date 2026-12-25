#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const TRANSITION_LOOKBACK_DAYS: i128 = 30;
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const REPLICATION_LOOKBACK_DAYS: i128 = 90;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (observed_days >= lookback_days)))]
#[cfg_attr(
    flux,
    flux::sig(fn(observed_days: i128, lookback_days: i128) -> bool[observed_days >= lookback_days])
)]
pub(crate) fn lookback_elapsed(observed_days: i128, lookback_days: i128) -> bool {
    observed_days >= lookback_days
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (monthly_cents > 0)))]
#[cfg_attr(flux, flux::sig(fn(monthly_cents: i128) -> bool[monthly_cents > 0]))]
pub(crate) fn charge_is_positive(monthly_cents: i128) -> bool {
    monthly_cents > 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (penalty_bytes > 0)))]
#[cfg_attr(flux, flux::sig(fn(penalty_bytes: i128) -> bool[penalty_bytes > 0]))]
pub(crate) fn penalty_applies(penalty_bytes: i128) -> bool {
    penalty_bytes > 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (!cleanup_protected && !retention_active)))]
#[cfg_attr(
    flux,
    flux::sig(
        fn(cleanup_protected: bool, retention_active: bool) -> bool[
            !cleanup_protected && !retention_active
        ]
    )
)]
pub(crate) fn cleanup_allowed(cleanup_protected: bool, retention_active: bool) -> bool {
    !cleanup_protected && !retention_active
}
