//! Pure arithmetic shared by the Containers assessment and its Flux obligations.

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(provisioned: i128{provisioned >= 0}, observed: i128{observed >= 0}) -> Option<i128[provisioned - observed]>[true]))]
pub fn reclaimable_memory_mib(provisioned: i128, observed: i128) -> Option<i128> {
    provisioned.checked_sub(observed)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(desired: i128{desired >= 0}, observed_peak: i128{observed_peak >= 0}) -> Option<i128[desired - observed_peak]>[true]))]
pub fn excess_tasks(desired: i128, observed_peak: i128) -> Option<i128> {
    desired.checked_sub(observed_peak)
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128) -> bool{v: v == (quantity >= 0)}))]
pub fn quantity_is_valid(quantity: i128) -> bool {
    quantity >= 0
}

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

#[cfg_attr(flux, flux::sig(fn(threshold: i128) -> bool{v: v == (threshold >= 0)}))]
pub fn threshold_is_valid(threshold: i128) -> bool {
    threshold >= 0
}

#[cfg_attr(
    flux,
    flux::sig(fn(cost: i128, threshold: i128) -> bool{v: v == (cost > 0 && cost >= threshold)})
)]
pub fn meets_savings_threshold(cost: i128, threshold: i128) -> bool {
    cost > 0 && cost >= threshold
}

#[cfg_attr(
    flux,
    flux::sig(fn(cost: i128, threshold: i128) -> i128[if cost > 0 && cost >= threshold { cost } else { 0 }])
)]
pub fn savings_at_gate(cost: i128, threshold: i128) -> i128 {
    if meets_savings_threshold(cost, threshold) {
        cost
    } else {
        0
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(quantity: i128, rate: i128) -> Option<i128{v: v == quantity * rate}>[i128::MIN <= quantity * rate && quantity * rate <= i128::MAX]))]
pub fn monthly_cost(quantity: i128, rate: i128) -> Option<i128> {
    quantity.checked_mul(rate)
}
