#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(started_at_ms: i64, observed_at_ms: i64, lookback_days: i64) -> bool{v: v == (started_at_ms >= 0 && observed_at_ms >= started_at_ms && 0 < lookback_days && lookback_days <= 106751991167 && observed_at_ms - started_at_ms >= lookback_days * 86_400_000)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (started_at_ms >= 0 && observed_at_ms >= started_at_ms
        && lookback_days > 0 && lookback_days <= 106_751_991_167
        && observed_at_ms - started_at_ms >= lookback_days * 86_400_000),
))]
#[cfg_attr(not(inventory_verus), allow(dead_code))]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "started_at_ms and lookback_days are range-checked before the subtraction and multiplication"
)]
pub(crate) fn observation_interval_covers(
    started_at_ms: i64,
    observed_at_ms: i64,
    lookback_days: i64,
) -> bool {
    if started_at_ms < 0 || observed_at_ms < started_at_ms || lookback_days <= 0 {
        return false;
    }
    if lookback_days > 106_751_991_167 {
        return false;
    }
    observed_at_ms - started_at_ms >= lookback_days * 86_400_000
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(started_at_ms: i128, observed_at_ms: i128, lookback_days: i128) -> bool{v:
    v == (started_at_ms >= 0 && observed_at_ms >= started_at_ms && lookback_days > 0 && lookback_days <= 106_751_991_167 && observed_at_ms - started_at_ms >= lookback_days * 86_400_000)
}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (started_at_ms >= 0 && observed_at_ms >= started_at_ms
        && lookback_days > 0 && lookback_days <= 106_751_991_167
        && observed_at_ms - started_at_ms >= lookback_days * 86_400_000),
))]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "started_at_ms and lookback_days are range-checked before the subtraction and multiplication"
)]
pub(crate) fn observation_interval_covers_i128(
    started_at_ms: i128,
    observed_at_ms: i128,
    lookback_days: i128,
) -> bool {
    if started_at_ms < 0 || observed_at_ms < started_at_ms || lookback_days <= 0 {
        return false;
    }
    if lookback_days > 106_751_991_167 {
        return false;
    }
    observed_at_ms - started_at_ms >= lookback_days * 86_400_000
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(monthly_cost: i128, threshold: i128) -> bool{v: v == (monthly_cost > 0 && monthly_cost >= threshold)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (monthly_cost > 0 && monthly_cost >= threshold),
))]
pub(crate) fn threshold_met(monthly_cost: i128, threshold: i128) -> bool {
    monthly_cost > 0 && monthly_cost >= threshold
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128{v: v == left * right}>[i128::MIN <= left * right && left * right <= i128::MAX]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int * right as int
        && left as int * right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int * right as int,
))]
pub(crate) fn checked_monthly_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(product: i128) -> bool{v: v == (product >= 0 && product % 762_939_453_125 == 0)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (product >= 0 && product as int % 762_939_453_125int == 0),
))]
pub(crate) fn single_charge_product_is_exact(product: i128) -> bool {
    product >= 0 && product % 762_939_453_125 == 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(stored_gib: i128, scaled_usd_per_gigabyte_month: i128) -> bool{v: v == (stored_gib > 0 && scaled_usd_per_gigabyte_month > i128::MAX / stored_gib)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (stored_gib > 0
        && stored_gib as int * scaled_usd_per_gigabyte_month as int > i128::MAX as int),
))]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "stored_gib > 0 is checked before the division by stored_gib"
)]
pub(crate) fn monthly_cost_overflows(
    stored_gib: i128,
    scaled_usd_per_gigabyte_month: i128,
) -> bool {
    #[cfg(inventory_verus)]
    proof! {
        if stored_gib > 0 {
            overflow_iff_quotient_exceeds(stored_gib, scaled_usd_per_gigabyte_month);
        }
    }
    stored_gib > 0 && scaled_usd_per_gigabyte_month > i128::MAX / stored_gib
}

#[cfg(inventory_verus)]
verus! {

pub proof fn overflow_iff_quotient_exceeds(stored_gib: i128, scaled: i128)
    requires
        stored_gib > 0,
    ensures
        (stored_gib as int * scaled as int > i128::MAX as int)
            == (scaled as int > i128::MAX as int / stored_gib as int),
{
    let s = stored_gib as int;
    let x = scaled as int;
    let m = i128::MAX as int;
    let q = m / s;
    let r = m % s;
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(m, s);
    vstd::arithmetic::div_mod::lemma_mod_pos_bound(m, s);
    assert(m == s * q + r);
    assert(0 <= r && r < s);
    if x > q {
        assert(x >= q + 1);
        assert(s * x >= s * (q + 1)) by (nonlinear_arith)
            requires s > 0, x >= q + 1;
        assert(s * (q + 1) > m) by (nonlinear_arith)
            requires m == s * q + r, r < s;
    } else {
        assert(s * x <= s * q) by (nonlinear_arith)
            requires s > 0, x <= q;
        assert(s * q <= m) by (nonlinear_arith)
            requires m == s * q + r, r >= 0;
    }
}

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(stored_gib: i128, scaled_usd_per_gigabyte_month: i128) -> Option<i128[(stored_gib * scaled_usd_per_gigabyte_month / 762939453125) * 8192 + ((stored_gib * scaled_usd_per_gigabyte_month % 762939453125) * 8192 + 381469726563) / 762939453125]>[
    stored_gib >= 0 && scaled_usd_per_gigabyte_month >= 0
        && stored_gib * scaled_usd_per_gigabyte_month <= i128::MAX
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (stored_gib >= 0 && scaled_usd_per_gigabyte_month >= 0
        && stored_gib as int * scaled_usd_per_gigabyte_month as int <= i128::MAX as int
        && ((stored_gib as int * scaled_usd_per_gigabyte_month as int / 762_939_453_125int)
                * 8192int
            + ((stored_gib as int * scaled_usd_per_gigabyte_month as int % 762_939_453_125int)
                * 8192int + 381_469_726_563int)
                / 762_939_453_125int) <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int
        == (stored_gib as int * scaled_usd_per_gigabyte_month as int / 762_939_453_125int)
                * 8192int
            + ((stored_gib as int * scaled_usd_per_gigabyte_month as int % 762_939_453_125int)
                * 8192int + 381_469_726_563int)
                / 762_939_453_125int,
))]
#[allow(clippy::question_mark)]
pub(crate) fn monthly_cost(stored_gib: i128, scaled_usd_per_gigabyte_month: i128) -> Option<i128> {
    if stored_gib < 0 || scaled_usd_per_gigabyte_month < 0 {
        return None;
    }
    let product = match checked_monthly_product(stored_gib, scaled_usd_per_gigabyte_month) {
        Some(value) => value,
        None => return None,
    };
    let denominator = 762_939_453_125;
    let quotient = product / denominator;
    let whole_gigabytes = match checked_monthly_product(quotient, 8192) {
        Some(value) => value,
        None => return None,
    };
    let remainder = product % denominator;
    let scaled_remainder = match checked_monthly_product(remainder, 8192) {
        Some(value) => value,
        None => return None,
    };
    let rounded_numerator = match scaled_remainder.checked_add((denominator + 1) / 2) {
        Some(value) => value,
        None => return None,
    };
    let rounded_fraction = match rounded_numerator.checked_div(denominator) {
        Some(value) => value,
        None => return None,
    };
    whole_gigabytes.checked_add(rounded_fraction)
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
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (rate_start_ms >= 0 && observation_start_ms >= 0 && rate_end_ms >= rate_start_ms
        && observation_end_ms >= observation_start_ms && rate_start_ms <= observation_start_ms
        && rate_end_ms >= observation_end_ms),
))]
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
#[cfg(flux)]
#[cfg_attr(flux, flux::sig(fn(lock_known: bool, lock_disabled: bool, protection_none: bool, retention_none: bool) -> u8{v:
    v == if !lock_known { 0 } else if !lock_disabled || !protection_none || !retention_none { 1 } else { 2 }
}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !lock_known { 0u8 }
        else if !lock_disabled || !protection_none || !retention_none { 1u8 }
        else { 2u8 },
))]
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
#[expect(
    clippy::too_many_arguments,
    reason = "the orphan snapshot gate takes its evidence predicates as separate values"
)]
#[cfg_attr(flux, flux::sig(fn(absence_trusted: bool, ownership_known: bool, active_owner: bool, lock_known: bool, lock_disabled: bool, protection_none: bool, retention_none: bool, retention_unexpired: bool) -> u8{v:
    v == if !absence_trusted || !ownership_known || !lock_known { 0 } else if active_owner { 1 } else if !lock_disabled || !protection_none || !retention_none || retention_unexpired { 2 } else { 3 }
}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !absence_trusted || !ownership_known || !lock_known { 0u8 }
        else if active_owner { 1u8 }
        else if !lock_disabled || !protection_none || !retention_none || retention_unexpired { 2u8 }
        else { 3u8 },
))]
pub(crate) fn orphan_snapshot_gate_code(
    absence_trusted: bool,
    ownership_known: bool,
    active_owner: bool,
    lock_known: bool,
    lock_disabled: bool,
    protection_none: bool,
    retention_none: bool,
    retention_unexpired: bool,
) -> u8 {
    if !absence_trusted || !ownership_known || !lock_known {
        0
    } else if active_owner {
        1
    } else if !lock_disabled || !protection_none || !retention_none || retention_unexpired {
        2
    } else {
        3
    }
}
