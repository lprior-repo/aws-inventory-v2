#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

/// Mathematical checked multiplication used by the production helper contract.
pub open spec fn monthly_charge_cents_spec(gib: i128, rate: i128) -> Option<i128> {
    let product = (gib as int) * (rate as int);
    if product >= i128::MIN as int && product <= i128::MAX as int {
        Some(product as i128)
    } else {
        None
    }
}

} // verus!

pub(crate) const TRANSITION_THRESHOLD_CENTS: i128 = 100;
pub(crate) const REPLICATION_THRESHOLD_CENTS: i128 = 100;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= gib as int * rate as int && gib as int * rate as int <= i128::MAX as int),
    result.is_some() ==> result.unwrap() as int == gib as int * rate as int,
))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(gib: i128, rate: i128) -> Option<i128[gib * rate]>[
        i128::MIN <= gib * rate && gib * rate <= i128::MAX
    ])
)]
pub(crate) fn monthly_charge_cents(gib: i128, rate: i128) -> Option<i128> {
    gib.checked_mul(rate)
}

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
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (amount_present && amount > 0 && amount >= threshold)))]
#[cfg_attr(
    flux,
    flux::sig(
        fn(amount: i128, amount_present: bool, threshold: i128) -> bool[
            amount_present && amount > 0 && amount >= threshold
        ]
    )
)]
pub(crate) fn amount_reaches_threshold(
    amount: i128,
    amount_present: bool,
    threshold: i128,
) -> bool {
    amount_present && amount > 0 && amount >= threshold
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (observed && !cleanup_protected && !retention_active)))]
#[cfg_attr(
    flux,
    flux::sig(
        fn(observed: bool, cleanup_protected: bool, retention_active: bool) -> bool[
            observed && !cleanup_protected && !retention_active
        ]
    )
)]
pub(crate) fn transition_evidence_eligible(
    observed: bool,
    cleanup_protected: bool,
    retention_active: bool,
) -> bool {
    observed && !cleanup_protected && !retention_active
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (configured && replication_only && !cleanup_protected && !retention_active)))]
#[cfg_attr(
    flux,
    flux::sig(
        fn(configured: bool, replication_only: bool, cleanup_protected: bool, retention_active: bool) -> bool[
            configured && replication_only && !cleanup_protected && !retention_active
        ]
    )
)]
pub(crate) fn replication_cleanup_eligible(
    configured: bool,
    replication_only: bool,
    cleanup_protected: bool,
    retention_active: bool,
) -> bool {
    configured && replication_only && !cleanup_protected && !retention_active
}
