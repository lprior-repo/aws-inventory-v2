#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn checked_mul_fits(left: i128, right: i128) -> bool {
        i128::MIN as int <= left as int * right as int
            && left as int * right as int <= i128::MAX as int
    }

    pub open spec fn checked_sub_fits(left: i128, right: i128) -> bool {
        i128::MIN as int <= left as int - right as int
            && left as int - right as int <= i128::MAX as int
    }

    pub open spec fn reservation_threshold_spec(units: i128, assigned: i128) -> bool {
        units > 0 && assigned == 0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(left: i128, right: i128) -> Option<i128[left * right]>[
    i128::MIN <= left * right && left * right <= i128::MAX
])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == checked_mul_fits(left, right),
    result.is_some() ==> result->Some_0 as int == left as int * right as int,
))]
pub(super) fn checked_mul_i128(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(left: i128, right: i128) -> Option<i128[left - right]>[
    i128::MIN <= left - right && left - right <= i128::MAX
])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == checked_sub_fits(left, right),
    result.is_some() ==> result->Some_0 as int == left as int - right as int,
))]
pub(super) fn checked_sub_i128(left: i128, right: i128) -> Option<i128> {
    left.checked_sub(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(quantity: i128) -> bool[quantity >= 0]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (quantity >= 0),))]
pub(super) fn quantity_admissible(quantity: i128) -> bool {
    quantity >= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(scaled_p95: i128, requested: i128, delta: i128) -> bool[
    scaled_p95 <= requested && delta > 0
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (scaled_p95 <= requested && delta > 0),
))]
pub(super) fn memory_threshold(scaled_p95: i128, requested: i128, delta: i128) -> bool {
    scaled_p95 <= requested && delta > 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(start_day: i128, end_day: i128) -> bool[
    start_day >= 0 && end_day >= start_day && end_day - start_day >= 30
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (start_day >= 0 && end_day >= start_day && end_day - start_day >= 30),))]
pub(super) fn memory_interval_complete(start_day: i128, end_day: i128) -> bool {
    match checked_sub_i128(end_day, start_day) {
        Some(days) => start_day >= 0 && end_day >= start_day && days >= 30,
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(task_revision: i128, active_revision: i128, metric_revision: i128, window_revision: i128) -> bool[
    task_revision == active_revision && task_revision == metric_revision && task_revision == window_revision
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (task_revision == active_revision && task_revision == metric_revision && task_revision == window_revision),
))]
pub(super) fn memory_revisions_match(
    task_revision: i128,
    active_revision: i128,
    metric_revision: i128,
    window_revision: i128,
) -> bool {
    task_revision == active_revision
        && task_revision == metric_revision
        && task_revision == window_revision
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(observed: i128, required: i128, covered_days: i128, minimum: i128) -> bool[
    observed >= required && required == minimum && covered_days == minimum && minimum >= 30
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (observed >= required && required == minimum && covered_days == minimum && minimum >= 30),
))]
pub(super) fn memory_sample_coverage(
    observed: i128,
    required: i128,
    covered_days: i128,
    minimum: i128,
) -> bool {
    observed >= required && required == minimum && covered_days == minimum && minimum >= 30
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(start_day: i128, span_days: i128, covered_days: i128) -> bool[
    start_day >= 0 && span_days >= 30 && covered_days == span_days
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (start_day >= 0 && span_days >= 30 && covered_days == span_days),
))]
pub(super) fn reservation_window_coverage(
    start_day: i128,
    span_days: i128,
    covered_days: i128,
) -> bool {
    start_day >= 0 && span_days >= 30 && covered_days == span_days
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(reservation_threshold_spec)
)]
#[cfg_attr(flux, flux::sig(fn(units: i128, assigned: i128) -> bool[
    units > 0 && assigned == 0
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == reservation_threshold_spec(units, assigned),
))]
pub(super) fn reservation_threshold(units: i128, assigned: i128) -> bool {
    units > 0 && assigned == 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(rate: i128) -> bool[rate >= 0]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (rate >= 0),))]
pub(super) fn rate_admissible(rate: i128) -> bool {
    rate >= 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(amount: i128{amount >= 0}, rate: i128{rate >= 0}) -> Option<i128[amount * rate]>[
    i128::MIN <= amount * rate && amount * rate <= i128::MAX
])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == checked_mul_fits(amount, rate),
    result.is_some() ==> result->Some_0 as int == amount as int * rate as int,
))]
pub(super) fn price_nonnegative(amount: i128, rate: i128) -> Option<i128> {
    checked_mul_i128(amount, rate)
}
