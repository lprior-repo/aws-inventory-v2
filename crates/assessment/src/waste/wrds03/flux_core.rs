/// Proxy excess cost exists only with present, admissible capacity, need, and
/// monthly per-unit price; checked arithmetic rejects unrepresentable savings.
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(capacity_present: bool, capacity: i128, needed_present: bool, needed: i128, price_present: bool, monthly_cost_per_unit: i128) -> Option<i128{v: v == if capacity_present && needed_present && price_present && capacity >= needed && needed >= 0 && monthly_cost_per_unit >= 0 && (capacity == needed || monthly_cost_per_unit == 0 || capacity - needed <= i128::MAX / monthly_cost_per_unit) { Some((capacity - needed) * monthly_cost_per_unit) } else { None }}))]
pub(crate) fn proxy_candidate_savings(
    capacity_present: bool,
    capacity: i128,
    needed_present: bool,
    needed: i128,
    price_present: bool,
    monthly_cost_per_unit: i128,
) -> Option<i128> {
    if !capacity_present || !needed_present || !price_present {
        return None;
    }
    if !proxy_evidence_quantities_valid(capacity, needed)
        || !admissible_monthly_cost(true, monthly_cost_per_unit)
    {
        return None;
    }
    capacity
        .checked_sub(needed)
        .and_then(|excess| excess.checked_mul(monthly_cost_per_unit))
}

/// Decide whether a scaled USD amount converts to an exact nonnegative USD micros value.
#[cfg_attr(flux, flux::sig(fn(scaled: i128) -> bool[v: v == (scaled >= 0 && scaled % 10000 == 0)]))]
pub(crate) fn exact_usd_micros_scale(scaled: i128) -> bool {
    scaled >= 0 && scaled % 10_000 == 0
}

/// Convert USD price scaled units to integer USD micros iff exact.
#[cfg_attr(flux, flux::sig(fn(scaled: i128) -> Option<i128{v: v == if scaled >= 0 && scaled % 10000 == 0 { Some(scaled / 10000) } else { None }}))]
pub(crate) fn scaled_usd_to_micros(scaled: i128) -> Option<i128> {
    if !exact_usd_micros_scale(scaled) {
        return None;
    }
    Some(scaled / 10_000)
}

/// The evidence gate for the 720-hour lookback required by either RDS check.
#[cfg_attr(flux, flux::sig(fn(present: bool, hours: i128) -> bool[v: v == (present && hours >= 720)]))]
pub(crate) fn sufficient_lookback(present: bool, hours: i128) -> bool {
    present && hours >= 720
}

/// Only present, nonnegative resolved monthly component costs are admissible.
#[cfg_attr(flux, flux::sig(fn(present: bool, cost: i128) -> bool[v: v == (present && cost >= 0)]))]
pub(crate) fn admissible_monthly_cost(present: bool, cost: i128) -> bool {
    present && cost >= 0
}

/// A measured quantity is admissible only when it is nonnegative.
#[cfg_attr(flux, flux::sig(fn(value: i128) -> bool[v: v == (value >= 0)]))]
pub(crate) fn nonnegative_quantity(value: i128) -> bool {
    value >= 0
}

/// Proxy capacity must cover the observed need.
#[cfg_attr(flux, flux::sig(fn(capacity: i128, needed: i128) -> bool[v: v == (needed <= capacity)]))]
pub(crate) fn proxy_capacity_covers_need(capacity: i128, needed: i128) -> bool {
    needed <= capacity
}

/// Proxy evidence is admissible only for nonnegative capacity and need, with
/// provisioned capacity covering measured need.
#[cfg_attr(flux, flux::sig(fn(capacity: i128, needed: i128) -> bool[v: v == (capacity >= 0 && needed >= 0 && needed <= capacity)]))]
pub(crate) fn proxy_evidence_quantities_valid(capacity: i128, needed: i128) -> bool {
    nonnegative_quantity(capacity)
        && nonnegative_quantity(needed)
        && proxy_capacity_covers_need(capacity, needed)
}

/// Decide whether a nonnegative connection count shows no activity.
#[cfg_attr(flux, flux::sig(fn(connections: i128) -> bool[v: v == (connections == 0)]))]
pub(crate) fn no_observed_activity(connections: i128) -> bool {
    connections == 0
}

/// The complete evidence gate for an idle Aurora candidate, including its
/// check-specific resource kind and required observations.
#[cfg_attr(flux, flux::sig(fn(is_aurora: bool, connection_present: bool, connections: i128, lookback_present: bool, lookback_hours: i128) -> bool[v: v == (is_aurora && connection_present && connections == 0 && lookback_present && lookback_hours >= 720)]))]
pub(crate) fn idle_aurora_candidate(
    is_aurora: bool,
    connection_present: bool,
    connections: i128,
    lookback_present: bool,
    lookback_hours: i128,
) -> bool {
    is_aurora
        && connection_present
        && no_observed_activity(connections)
        && sufficient_lookback(lookback_present, lookback_hours)
}

/// Positive savings meet the monthly threshold; all other deltas are below it.
#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> bool[v: v == (delta > 0 && delta >= threshold)]))]
pub(crate) fn meets_monthly_threshold(delta: i128, threshold: i128) -> bool {
    delta > 0 && delta >= threshold
}
