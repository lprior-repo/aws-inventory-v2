/// Shared production arithmetic for reservation and ASG unit evidence.
/// This module intentionally knows nothing about currency or savings amounts.

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(days: i128, required_days: i128, dependency_scope_complete: bool) -> bool{v: v == (days >= required_days && dependency_scope_complete)}))]
pub(crate) fn observation_admissible(
    days: i128,
    required_days: i128,
    dependency_scope_complete: bool,
) -> bool {
    days >= required_days && dependency_scope_complete
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(reserved_units: i128{reserved_units > 0}, peak_used_units: i128{peak_used_units >= 0}) -> i128{v: v == (if peak_used_units == 0 { reserved_units } else { 0 }) && v >= 0 && v <= reserved_units}))]
pub(crate) fn reservation_excess_units(reserved_units: i128, peak_used_units: i128) -> i128 {
    if peak_used_units == 0 {
        reserved_units
    } else {
        0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(min_size: i128{min_size >= 0}, peak: i128{peak >= 0 && peak < min_size}) -> i128{v: v == min_size - peak && v > 0 && v <= min_size}))]
pub(crate) fn asg_excess_units(min_size: i128, peak: i128) -> i128 {
    min_size - peak
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(excess: i128, threshold: i128) -> bool{v: v == (excess >= threshold)}))]
pub(crate) fn threshold_met(excess: i128, threshold: i128) -> bool {
    excess >= threshold
}
