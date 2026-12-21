//! Flux contracts for the production RDS savings kernels.

#[path = "../../crates/assessment/src/waste/wrds03/flux_core.rs"]
mod flux_core;

#[flux::opts(check_overflow = "strict")]
#[flux::sig(fn(capacity_present: bool, capacity: i128, needed_present: bool, needed: i128, price_present: bool, monthly_cost_per_unit: i128) -> Option<i128{v: v == if capacity_present && needed_present && price_present && capacity >= 0 && needed >= 0 && needed <= capacity && monthly_cost_per_unit >= 0 && (capacity == needed || monthly_cost_per_unit == 0 || capacity - needed <= i128::MAX / monthly_cost_per_unit) { Some((capacity - needed) * monthly_cost_per_unit) } else { None }})]
fn proxy_production_candidate_savings_is_exact_for_every_input(
    capacity_present: bool,
    capacity: i128,
    needed_present: bool,
    needed: i128,
    price_present: bool,
    monthly_cost_per_unit: i128,
) -> Option<i128> {
    flux_core::proxy_candidate_savings(
        capacity_present,
        capacity,
        needed_present,
        needed,
        price_present,
        monthly_cost_per_unit,
    )
}

#[flux::sig(fn() -> Option<i128{v: v == Some(i128::MAX)}>)]
fn proxy_exact_maximum_savings_is_representable() -> Option<i128> {
    flux_core::proxy_candidate_savings(true, 1, true, 0, true, i128::MAX)
}

#[flux::sig(fn() -> Option<i128{v: v == None}>)]
fn proxy_adjacent_overflowing_savings_is_rejected() -> Option<i128> {
    flux_core::proxy_candidate_savings(true, 2, true, 0, true, i128::MAX)
}

#[flux::sig(fn() -> Option<i128{v: v == None}>)]
fn proxy_missing_price_cannot_produce_savings() -> Option<i128> {
    flux_core::proxy_candidate_savings(true, 2, true, 1, false, 7)
}

#[flux::sig(fn() -> bool[true])]
fn proxy_exact_month_price_scale_becomes_usd_micros() -> bool {
    flux_core::scaled_usd_to_micros(18_000_000) == Some(1_800)
}

#[flux::sig(fn(scaled: i128{scaled >= 0 && scaled % 10000 == 0}) -> Option<i128{v: v == scaled / 10000}>)]
fn exact_month_price_scale_converts_to_usd_micros(scaled: i128) -> Option<i128> {
    flux_core::scaled_usd_to_micros(scaled)
}

#[flux::sig(fn(scaled: i128{scaled % 10000 != 0}) -> bool[false])]
fn adjacent_inexact_month_price_scale_is_rejected(scaled: i128) -> bool {
    flux_core::exact_usd_micros_scale(scaled)
}

#[flux::sig(fn(scaled: i128{scaled < 0}) -> bool[false])]
fn negative_month_price_scale_is_rejected(scaled: i128) -> bool {
    flux_core::exact_usd_micros_scale(scaled)
}

#[flux::sig(fn(scaled: i128{scaled >= 0 && scaled % 10000 == 0}) -> bool[true])]
fn exact_month_price_scale_is_admissible(scaled: i128) -> bool {
    flux_core::exact_usd_micros_scale(scaled)
}

#[flux::sig(fn() -> bool[false])]
fn proxy_missing_monthly_cost_is_inadmissible() -> bool {
    !flux_core::admissible_monthly_cost(false, 0)
}

#[flux::sig(fn() -> bool[false])]
fn proxy_negative_monthly_cost_is_inadmissible() -> bool {
    !flux_core::admissible_monthly_cost(true, -1)
}

#[flux::sig(fn() -> bool[true])]
fn proxy_exact_zero_monthly_cost_is_admissible() -> bool {
    flux_core::admissible_monthly_cost(true, 0)
}

#[flux::sig(fn(cost: i128) -> bool[cost >= 0])]
fn all_monthly_cost_admissibility_matches_nonnegative_bound(cost: i128) -> bool {
    flux_core::admissible_monthly_cost(true, cost) == (cost >= 0)
}

#[flux::sig(fn(value: i128{value >= 0}) -> bool[true])]
fn all_nonnegative_evidence_quantities_are_admissible(value: i128) -> bool {
    flux_core::nonnegative_quantity(value)
}

#[flux::sig(fn(value: i128{value < 0}) -> bool[false])]
fn negative_evidence_quantities_are_inadmissible(value: i128) -> bool {
    flux_core::nonnegative_quantity(value)
}

#[flux::sig(fn(capacity: i128, needed: i128) -> bool[capacity >= 0 && needed >= 0 && needed <= capacity])]
fn proxy_evidence_gate_is_exact_for_all_quantities(capacity: i128, needed: i128) -> bool {
    flux_core::proxy_evidence_quantities_valid(capacity, needed)
}

#[flux::sig(fn(capacity: i128{capacity >= 0}, needed: i128{needed == capacity}) -> bool[true])]
fn exact_proxy_capacity_boundary_is_admissible(capacity: i128, needed: i128) -> bool {
    flux_core::proxy_evidence_quantities_valid(capacity, needed)
}

#[flux::sig(fn(capacity: i128{capacity < 0}, needed: i128) -> bool[false])]
fn negative_proxy_capacity_is_inadmissible(capacity: i128, needed: i128) -> bool {
    flux_core::proxy_evidence_quantities_valid(capacity, needed)
}

#[flux::sig(fn(capacity: i128, needed: i128{needed < 0}) -> bool[false])]
fn negative_proxy_need_is_inadmissible(capacity: i128, needed: i128) -> bool {
    flux_core::proxy_evidence_quantities_valid(capacity, needed)
}

#[flux::sig(fn(capacity: i128, needed: i128{needed > capacity}) -> bool[false])]
fn proxy_need_above_capacity_is_inadmissible(capacity: i128, needed: i128) -> bool {
    flux_core::proxy_evidence_quantities_valid(capacity, needed)
}

#[flux::sig(fn() -> bool[false])]
fn proxy_one_below_threshold_is_rejected() -> bool {
    flux_core::meets_monthly_threshold(99, 100)
}

#[flux::sig(fn() -> bool[false])]
fn proxy_nonpositive_savings_is_rejected() -> bool {
    flux_core::meets_monthly_threshold(0, 0)
}

#[flux::sig(fn(delta: i128{delta > 0 && delta < 100}) -> bool[false])]
fn proxy_positive_delta_below_threshold_is_rejected(delta: i128) -> bool {
    flux_core::meets_monthly_threshold(delta, 100)
}

#[flux::sig(fn(delta: i128{delta <= 0}) -> bool[false])]
fn proxy_nonpositive_delta_rejected_even_at_zero_threshold(delta: i128) -> bool {
    flux_core::meets_monthly_threshold(delta, 0)
}

#[flux::sig(fn(delta: i128{delta > 0 && delta >= 100}) -> bool[true])]
fn proxy_universal_bounded_positive_delta_meets_threshold(delta: i128) -> bool {
    flux_core::meets_monthly_threshold(delta, 100)
}

#[flux::sig(fn(present: bool, hours: i128{hours >= 720}) -> bool[present])]
fn proxy_long_lookback_is_sufficient_iff_present(present: bool, hours: i128) -> bool {
    flux_core::sufficient_lookback(present, hours) == present
}

#[flux::sig(fn(hours: i128{hours < 720}) -> bool[false])]
fn proxy_short_lookback_is_insufficient(hours: i128) -> bool {
    flux_core::sufficient_lookback(true, hours)
}

#[flux::sig(fn() -> bool[true])]
fn proxy_exact_lookback_is_sufficient() -> bool {
    flux_core::sufficient_lookback(true, 720)
}

#[flux::sig(fn() -> bool[false])]
fn proxy_adjacent_short_lookback_is_rejected() -> bool {
    !flux_core::sufficient_lookback(true, 719)
}

#[flux::sig(fn() -> bool[false])]
fn proxy_missing_lookback_is_rejected() -> bool {
    !flux_core::sufficient_lookback(false, 720)
}

#[flux::sig(fn(present: bool, hours: i128{hours >= 720}) -> bool[present])]
fn aurora_long_lookback_is_sufficient_iff_present(present: bool, hours: i128) -> bool {
    flux_core::sufficient_lookback(present, hours) == present
}

#[flux::sig(fn(hours: i128{hours < 720}) -> bool[false])]
fn aurora_short_lookback_is_insufficient(hours: i128) -> bool {
    flux_core::sufficient_lookback(true, hours)
}

#[flux::sig(fn() -> bool[true])]
fn aurora_exact_lookback_is_sufficient() -> bool {
    flux_core::sufficient_lookback(true, 720)
}

#[flux::sig(fn() -> bool[false])]
fn aurora_adjacent_short_lookback_is_rejected() -> bool {
    !flux_core::sufficient_lookback(true, 719)
}

#[flux::sig(fn() -> bool[false])]
fn aurora_missing_lookback_is_rejected() -> bool {
    !flux_core::sufficient_lookback(false, 720)
}

#[flux::sig(fn() -> bool[true])]
fn idle_aurora_zero_connections_is_idle() -> bool {
    flux_core::no_observed_activity(0)
}

#[flux::sig(fn(connections: i128{connections >= 0}) -> bool[connections == 0])]
fn aurora_no_activity_gate_is_exact_for_all_valid_counts(connections: i128) -> bool {
    flux_core::no_observed_activity(connections)
}

#[flux::sig(fn(connections: i128{connections < 0}) -> bool[false])]
fn aurora_negative_connection_measurement_is_inadmissible(connections: i128) -> bool {
    flux_core::nonnegative_quantity(connections)
}

#[flux::sig(fn(connections: i128{connections > 0}) -> bool[true])]
fn any_positive_aurora_count_is_not_idle(connections: i128) -> bool {
    !flux_core::no_observed_activity(connections)
}

#[flux::sig(fn(is_aurora: bool, connection_present: bool, connections: i128, lookback_present: bool, hours: i128) -> bool[v: v == (is_aurora && connection_present && connections == 0 && lookback_present && hours >= 720)])]
fn complete_aurora_idle_gate_is_exact_for_all_evidence(
    is_aurora: bool,
    connection_present: bool,
    connections: i128,
    lookback_present: bool,
    hours: i128,
) -> bool {
    flux_core::idle_aurora_candidate(
        is_aurora,
        connection_present,
        connections,
        lookback_present,
        hours,
    )
}

#[flux::sig(fn(hours: i128) -> bool[false])]
fn wrong_kind_aurora_candidate_is_rejected(hours: i128) -> bool {
    flux_core::idle_aurora_candidate(false, true, 0, true, hours)
}

#[flux::sig(fn(hours: i128) -> bool[false])]
fn missing_aurora_connection_observation_cannot_be_idle(hours: i128) -> bool {
    flux_core::idle_aurora_candidate(true, false, 0, true, hours)
}

#[flux::sig(fn(hours: i128) -> bool[false])]
fn aurora_missing_lookback_cannot_be_idle(hours: i128) -> bool {
    flux_core::idle_aurora_candidate(true, true, 0, false, hours)
}

#[flux::sig(fn(connections: i128{connections < 0}, hours: i128) -> bool[false])]
fn negative_aurora_connections_cannot_be_idle(connections: i128, hours: i128) -> bool {
    flux_core::idle_aurora_candidate(true, true, connections, true, hours)
}

#[flux::sig(fn(connections: i128{connections > 0}, hours: i128{hours >= 720}) -> bool[false])]
fn aurora_positive_connections_cannot_be_idle(connections: i128, hours: i128) -> bool {
    flux_core::idle_aurora_candidate(true, true, connections, true, hours)
}

#[flux::sig(fn(hours: i128{hours < 720}) -> bool[false])]
fn aurora_adjacent_short_zero_connection_lookback_cannot_be_idle(hours: i128) -> bool {
    flux_core::idle_aurora_candidate(true, true, 0, true, hours)
}
