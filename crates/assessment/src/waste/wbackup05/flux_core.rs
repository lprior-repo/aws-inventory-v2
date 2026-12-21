//! Pure, shared production kernels for the two Backup policy boundaries.

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(started_at_ms: i64, observed_at_ms: i64, lookback_days: i128) -> bool{v:
    v == (started_at_ms >= 0 && observed_at_ms >= started_at_ms && lookback_days > 0
        && lookback_days <= 170_141_183_460_469_231_731_687_303_715_884_105_727 / 86_400_000
        && observed_at_ms as i128 - started_at_ms as i128 >= lookback_days * 86_400_000)
}))]
pub(crate) fn observation_interval_covers(
    started_at_ms: i64,
    observed_at_ms: i64,
    lookback_days: i128,
) -> bool {
    if started_at_ms < 0 || observed_at_ms < started_at_ms || lookback_days <= 0 {
        return false;
    }
    if lookback_days > i128::MAX / 86_400_000 {
        return false;
    }
    let required = lookback_days * 86_400_000;
    i128::from(observed_at_ms) - i128::from(started_at_ms) >= required
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(monthly_cost: i128, threshold: i128) -> bool{v: v == (monthly_cost > 0 && monthly_cost >= threshold)}))]
pub(crate) fn threshold_met(monthly_cost: i128, threshold: i128) -> bool {
    monthly_cost > 0 && monthly_cost >= threshold
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(stored_gib: i128{stored_gib >= 0}, minor_units_per_gib_month: i128{minor_units_per_gib_month >= 0}) -> Option<i128[stored_gib * minor_units_per_gib_month]>[stored_gib * minor_units_per_gib_month <= i128::MAX]))]
pub(crate) fn monthly_cost(stored_gib: i128, minor_units_per_gib_month: i128) -> Option<i128> {
    if stored_gib < 0 || minor_units_per_gib_month < 0 {
        return None;
    }
    let product = stored_gib.checked_mul(minor_units_per_gib_month)?;
    Some(product)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(scaled_usd: i128) -> Option<i128[scaled_usd / 100_000_000]>[scaled_usd >= 0 && scaled_usd % 100_000_000 == 0]))]
pub(crate) fn usd_minor_units_from_scaled_price(scaled_usd: i128) -> Option<i128> {
    if scaled_usd < 0 || scaled_usd % 100_000_000 != 0 {
        None
    } else {
        Some(scaled_usd / 100_000_000)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    VaultLockExcludedCleanup,
    OrphanedClusterSnapshot,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(rate_start_ms: i64, rate_end_ms: i64, observation_start_ms: i64, observation_end_ms: i64) -> bool{v:
    v == (rate_start_ms >= 0 && observation_start_ms >= 0 && rate_end_ms >= rate_start_ms
        && observation_end_ms >= observation_start_ms && rate_start_ms <= observation_start_ms
        && rate_end_ms >= observation_end_ms)
}))]
pub(crate) fn rate_interval_covers_observation(
    rate_start_ms: i64,
    rate_end_ms: i64,
    observation_start_ms: i64,
    observation_end_ms: i64,
) -> bool {
    rate_start_ms >= 0
        && observation_start_ms >= 0
        && rate_end_ms >= rate_start_ms
        && observation_end_ms >= observation_start_ms
        && rate_start_ms <= observation_start_ms
        && rate_end_ms >= observation_end_ms
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(lock_known: bool, lock_disabled: bool, protection_none: bool, retention_none: bool) -> u8{v:
    v == if !lock_known { 0 } else if !lock_disabled || !protection_none || !retention_none { 1 } else { 2 }
}))]
pub(crate) fn vault_cleanup_gate_code(
    lock_known: bool,
    lock_disabled: bool,
    protection_none: bool,
    retention_none: bool,
) -> u8 {
    if !lock_known {
        0
    } else if !lock_disabled || !protection_none || !retention_none {
        1
    } else {
        2
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(absence_trusted: bool, ownership_known: bool, active_owner: bool, lock_known: bool, lock_disabled: bool, protection_none: bool, retention_none: bool) -> u8{v:
    v == if !absence_trusted || !ownership_known || !lock_known { 0 } else if active_owner { 1 } else if !lock_disabled || !protection_none || !retention_none { 2 } else { 3 }
}))]
pub(crate) fn orphan_snapshot_gate_code(
    absence_trusted: bool,
    ownership_known: bool,
    active_owner: bool,
    lock_known: bool,
    lock_disabled: bool,
    protection_none: bool,
    retention_none: bool,
) -> u8 {
    if !absence_trusted || !ownership_known || !lock_known {
        0
    } else if active_owner {
        1
    } else if !lock_disabled || !protection_none || !retention_none {
        2
    } else {
        3
    }
}
