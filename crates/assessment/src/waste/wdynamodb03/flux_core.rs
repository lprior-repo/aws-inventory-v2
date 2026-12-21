//! Pure arithmetic and evidence-shape kernels shared by DynamoDB assessment
//! and its Flux consumer proof.

const MONTHLY_HOURS: i128 = 720;

#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> bool[v: v == (cost > 0 && cost >= threshold)]))]
pub(super) fn threshold_reached(cost: i128, threshold: i128) -> bool {
    cost > 0 && cost >= threshold
}

#[cfg_attr(flux, flux::sig(fn(
    interval_hours: i128,
    dependency_scope: i128,
    age_days: i128,
    billing_delta_threshold: i128
) -> bool[v: v == (interval_hours > 0 && dependency_scope > 0 && age_days >= 0 && billing_delta_threshold >= 0)]))]
pub(super) fn billing_shape_valid(
    interval_hours: i128,
    dependency_scope: i128,
    age_days: i128,
    billing_delta_threshold: i128,
) -> bool {
    interval_hours > 0 && dependency_scope > 0 && age_days >= 0 && billing_delta_threshold >= 0
}

#[cfg_attr(flux, flux::sig(fn(
    interval_hours: i128,
    dependency_scope: i128,
    read_min_capacity: i128,
    write_min_capacity: i128,
    read_demand_floor: i128,
    write_demand_floor: i128,
    provisioned_request_units: i128,
    on_demand_request_units: i128,
    age_days: i128,
    retention_days: i128,
    minimum_premium_threshold: i128,
    billing_delta_threshold: i128
) -> bool[v: v == (
    interval_hours > 0 && dependency_scope > 0
    && read_min_capacity >= 0 && write_min_capacity >= 0
    && read_demand_floor >= 0 && write_demand_floor >= 0
    && provisioned_request_units >= 0 && on_demand_request_units >= 0
    && age_days >= 0 && retention_days >= 0
    && minimum_premium_threshold >= 0 && billing_delta_threshold >= 0
)]))]
pub(super) fn premium_shape_valid(
    interval_hours: i128,
    dependency_scope: i128,
    read_min_capacity: i128,
    write_min_capacity: i128,
    read_demand_floor: i128,
    write_demand_floor: i128,
    provisioned_request_units: i128,
    on_demand_request_units: i128,
    age_days: i128,
    retention_days: i128,
    minimum_premium_threshold: i128,
    billing_delta_threshold: i128,
) -> bool {
    interval_hours > 0
        && dependency_scope > 0
        && read_min_capacity >= 0
        && write_min_capacity >= 0
        && read_demand_floor >= 0
        && write_demand_floor >= 0
        && provisioned_request_units >= 0
        && on_demand_request_units >= 0
        && age_days >= 0
        && retention_days >= 0
        && minimum_premium_threshold >= 0
        && billing_delta_threshold >= 0
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    read_min: i128{0 <= read_min},
    read_demand: i128{0 <= read_demand},
    write_min: i128{0 <= write_min},
    write_demand: i128{0 <= write_demand}
) -> Option<i128{v: v >= 0}>))]
pub(super) fn excess_capacity_units(
    read_min: i128,
    read_demand: i128,
    write_min: i128,
    write_demand: i128,
) -> Option<i128> {
    let read = if read_min > read_demand {
        read_min - read_demand
    } else {
        0
    };
    let write = if write_min > write_demand {
        write_min - write_demand
    } else {
        0
    };
    read.checked_add(write)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    provisioned_rate: i128{0 <= provisioned_rate},
    on_demand_rate: i128{0 <= on_demand_rate}
) -> Option<i128{v: v == provisioned_rate - on_demand_rate}>))]
pub(super) fn rate_delta(provisioned_rate: i128, on_demand_rate: i128) -> Option<i128> {
    provisioned_rate.checked_sub(on_demand_rate)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    rate_delta: i128{0 <= rate_delta},
    request_units: i128{0 <= request_units}
) -> Option<i128{v: v >= 0}>))]
pub(super) fn billing_interval_cost(rate_delta: i128, request_units: i128) -> Option<i128> {
    rate_delta.checked_mul(request_units)
}

/// Checked fixed-month premium for excess provisioned capacity and its
/// comparable per-capacity-hour rate.
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    excess: i128{0 <= excess},
    rate: i128{0 <= rate}
) -> Option<i128{v: v >= 0}>))]
pub(super) fn monthly_capacity_premium(excess: i128, rate: i128) -> Option<i128> {
    excess.checked_mul(MONTHLY_HOURS)?.checked_mul(rate)
}

/// Checked monthly delta from interval billing difference. Fractional micros
/// are conservatively truncated toward zero, matching the assessment kernel.
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    interval_cost: i128{0 <= interval_cost},
    interval_hours: i128{0 < interval_hours}
) -> Option<i128{v: v >= 0}>))]
pub(super) fn monthly_billing_delta(interval_cost: i128, interval_hours: i128) -> Option<i128> {
    interval_cost
        .checked_mul(MONTHLY_HOURS)
        .map(|monthly_numerator| {
            if monthly_numerator > 0 {
                monthly_numerator / interval_hours
            } else {
                0
            }
        })
}
