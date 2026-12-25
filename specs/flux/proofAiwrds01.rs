#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wrds01/flux_core.rs"]
mod rds_core;

#[flux::sig(fn() -> bool[true])]
pub fn zero_connection_exact_window_is_accepted() -> bool {
    rds_core::zero_connection_window_observed(true, 30, 30)
}

#[flux::sig(fn() -> bool[true])]
pub fn zero_connection_short_window_is_unknown() -> bool {
    !rds_core::zero_connection_window_observed(true, 29, 30)
}

#[flux::sig(fn() -> bool[true])]
pub fn zero_connection_missing_window_is_unknown() -> bool {
    !rds_core::zero_connection_window_observed(false, 30, 30)
}

#[flux::sig(fn() -> bool[true])]
pub fn zero_connection_counterexample_is_rejected() -> bool {
    rds_core::connections_nonzero(1)
}

#[flux::sig(fn() -> bool[true])]
pub fn zero_connection_boundary_signal_is_eligible() -> bool {
    !rds_core::connections_nonzero(0)
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_memory_exact_window_is_accepted() -> bool {
    rds_core::low_cpu_memory_window_observed(true, 30, 30)
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_memory_missing_dependency_is_unknown() -> bool {
    !rds_core::low_cpu_memory_window_observed(false, 30, 30)
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_memory_short_window_is_unknown() -> bool {
    !rds_core::low_cpu_memory_window_observed(true, 29, 30)
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_memory_boundary_percentages_are_valid() -> bool {
    rds_core::cpu_memory_percentages_valid(0, 100)
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_memory_out_of_range_percent_is_invalid() -> bool {
    !rds_core::cpu_memory_percentages_valid(101, 40)
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_memory_exact_headroom_boundary_is_eligible() -> bool {
    !rds_core::cpu_memory_is_active(9, 25, 10, 25)
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_memory_cpu_boundary_is_eligible() -> bool {
    !rds_core::cpu_memory_is_active(10, 20, 10, 25)
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_memory_memory_boundary_is_active() -> bool {
    rds_core::cpu_memory_is_active(5, 26, 10, 25)
}

#[flux::sig(fn(cost: i128{cost >= 0}) -> bool[cost > 0 && cost >= 10])]
pub fn zero_connection_proven_cost_threshold(cost: i128) -> bool {
    rds_core::positive_cost_meets_threshold(cost, 10)
}

#[flux::sig(fn(cost: i128{cost >= 0}) -> bool[cost > 0 && cost >= 10])]
pub fn low_cpu_memory_proven_cost_threshold(cost: i128) -> bool {
    rds_core::positive_cost_meets_threshold(cost, 10)
}

#[flux::sig(fn() -> bool[true])]
pub fn both_ids_reject_zero_charge_even_at_zero_threshold() -> bool {
    !rds_core::positive_cost_meets_threshold(0, 0)
}

#[flux::sig(fn() -> bool[true])]
pub fn one_instance_month_is_accepted() -> bool {
    rds_core::single_instance_month_quantity(1)
}

#[flux::sig(fn() -> bool[true])]
pub fn multiple_instance_months_are_rejected_for_one_resource() -> bool {
    !rds_core::single_instance_month_quantity(2)
}
