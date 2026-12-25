#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn observation_interval_covers_spec(started_at_ms: i64, observed_at_ms: i64, lookback_days: i128) -> bool {
        started_at_ms >= 0 && observed_at_ms >= started_at_ms && lookback_days > 0
            && lookback_days <= 106_751_991_167
            && observed_at_ms as i128 - started_at_ms as i128 >= lookback_days * 86_400_000
    }

    pub fn observation_interval_covers(started_at_ms: i64, observed_at_ms: i64, lookback_days: i128) -> (result: bool)
        ensures result == observation_interval_covers_spec(started_at_ms, observed_at_ms, lookback_days)
    {
        let elapsed = observed_at_ms as i128 - started_at_ms as i128;
        let covered = started_at_ms >= 0 && observed_at_ms >= started_at_ms && lookback_days > 0
            && lookback_days <= 106_751_991_167
            && elapsed >= lookback_days * 86_400_000;
        assert(observed_at_ms as int - started_at_ms as int == elapsed as int);
        assert(observation_interval_covers_spec(started_at_ms, observed_at_ms, lookback_days)
            == (started_at_ms >= 0 && observed_at_ms >= started_at_ms && lookback_days > 0
                && lookback_days <= 106_751_991_167
                && elapsed >= lookback_days * 86_400_000));
        covered
    }

    pub open spec fn checked_sub_fits(left: i128, right: i128) -> bool {
        i128::MIN as int <= left as int - right as int
            && left as int - right as int <= i128::MAX as int
    }

    pub open spec fn checked_mul_fits(left: i128, right: i128) -> bool {
        i128::MIN as int <= left as int * right as int
            && left as int * right as int <= i128::MAX as int
    }
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(started_at_ms: i64, observed_at_ms: i64, lookback_days: i128) -> bool{v:
    v == (started_at_ms >= 0 && observed_at_ms >= started_at_ms && lookback_days > 0
        && lookback_days <= 106_751_991_167
        && observed_at_ms - started_at_ms >= lookback_days * 86_400_000)
}))]
pub fn observation_interval_covers(
    started_at_ms: i64,
    observed_at_ms: i64,
    lookback_days: i128,
) -> bool {
    #[cfg(flux)]
    {
        started_at_ms >= 0
            && observed_at_ms >= started_at_ms
            && lookback_days > 0
            && lookback_days <= 106_751_991_167
            && (observed_at_ms - started_at_ms) as i128 >= lookback_days * 86_400_000
    }
    #[cfg(not(flux))]
    {
        started_at_ms >= 0
            && observed_at_ms >= started_at_ms
            && lookback_days > 0
            && lookback_days <= 106_751_991_167
            && match (
                observed_at_ms.checked_sub(started_at_ms),
                lookback_days.checked_mul(86_400_000),
            ) {
                (Some(elapsed), Some(required)) => i128::from(elapsed) >= required,
                _ => false,
            }
    }
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(provisioned: i128, observed: i128) -> Option<i128[provisioned - observed]>[i128::MIN <= provisioned - observed && provisioned - observed <= i128::MAX]))]
pub fn reclaimable_memory_mib(provisioned: i128, observed: i128) -> Option<i128> {
    provisioned.checked_sub(observed)
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(desired: i128, observed_peak: i128) -> Option<i128[desired - observed_peak]>[i128::MIN <= desired - observed_peak && desired - observed_peak <= i128::MAX]))]
pub fn excess_tasks(desired: i128, observed_peak: i128) -> Option<i128> {
    desired.checked_sub(observed_peak)
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(quantity: i128) -> bool{v: v == (quantity >= 0)}))]
pub fn quantity_is_valid(quantity: i128) -> bool {
    quantity >= 0
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(present: bool, nonnegative: bool) -> u8[if !present { 0 } else if !nonnegative { 1 } else { 2 }]))]
pub fn rate_status(present: bool, nonnegative: bool) -> u8 {
    if !present {
        0
    } else if !nonnegative {
        1
    } else {
        2
    }
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(quantity: i128, rate: i128) -> Option<i128[quantity * rate]>[i128::MIN <= quantity * rate && quantity * rate <= i128::MAX]))]
pub fn monthly_cost(quantity: i128, rate: i128) -> Option<i128> {
    quantity.checked_mul(rate)
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(threshold: i128) -> bool{v: v == (threshold >= 0)}))]
pub fn threshold_is_valid(threshold: i128) -> bool {
    threshold >= 0
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool{v: v == (cost > 0 && cost >= threshold)}))]
pub fn meets_savings_threshold(cost: i128, threshold: i128) -> bool {
    cost > 0 && cost >= threshold
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> i128[if cost > 0 && cost >= threshold { cost } else { 0 }]))]
pub fn savings_at_gate(cost: i128, threshold: i128) -> i128 {
    if meets_savings_threshold(cost, threshold) {
        cost
    } else {
        0
    }
}

#[cfg(inventory_verus)]
verus! {
    pub fn reclaimable_memory_mib(provisioned: i128, observed: i128) -> (result: Option<i128>)
        ensures result.is_some() == checked_sub_fits(provisioned, observed),
            result.is_some() ==> result->Some_0 as int == provisioned as int - observed as int
    {
        provisioned.checked_sub(observed)
    }

    pub fn excess_tasks(desired: i128, observed_peak: i128) -> (result: Option<i128>)
        ensures result.is_some() == checked_sub_fits(desired, observed_peak),
            result.is_some() ==> result->Some_0 as int == desired as int - observed_peak as int
    {
        desired.checked_sub(observed_peak)
    }

    pub fn monthly_cost(quantity: i128, rate: i128) -> (result: Option<i128>)
        ensures result.is_some() == checked_mul_fits(quantity, rate),
            result.is_some() ==> result->Some_0 as int == quantity as int * rate as int
    {
        quantity.checked_mul(rate)
    }

    pub fn quantity_is_valid(quantity: i128) -> (result: bool)
        ensures result == (quantity >= 0)
    {
        quantity >= 0
    }

    pub fn rate_status(present: bool, nonnegative: bool) -> (result: u8)
        ensures result == (if !present { 0u8 } else if !nonnegative { 1u8 } else { 2u8 })
    {
        if !present { 0u8 } else if !nonnegative { 1u8 } else { 2u8 }
    }

    pub fn threshold_is_valid(threshold: i128) -> (result: bool)
        ensures result == (threshold >= 0)
    {
        threshold >= 0
    }

    pub fn meets_savings_threshold(cost: i128, threshold: i128) -> (result: bool)
        ensures result == (cost > 0 && cost >= threshold)
    {
        cost > 0 && cost >= threshold
    }

    pub fn savings_at_gate(cost: i128, threshold: i128) -> (result: i128)
        ensures result == if cost > 0 && cost >= threshold { cost } else { 0 }
    {
        if cost > 0 && cost >= threshold { cost } else { 0 }
    }
}
