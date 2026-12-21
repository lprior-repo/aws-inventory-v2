#[path = "../../crates/assessment/src/waste/wec201/flux_core.rs"]
mod flux_core;

#[flux::sig(fn() -> bool[true])]
pub fn percent_zero_is_valid() -> bool {
    flux_core::valid_percent(0)
}

#[flux::sig(fn() -> bool[true])]
pub fn percent_hundred_is_valid() -> bool {
    flux_core::valid_percent(100)
}

#[flux::sig(fn() -> bool[false])]
pub fn percent_below_zero_is_invalid() -> bool {
    flux_core::valid_percent(-1)
}

#[flux::sig(fn() -> bool[false])]
pub fn percent_above_hundred_is_invalid() -> bool {
    flux_core::valid_percent(101)
}

#[flux::sig(fn() -> bool[true])]
pub fn stopped_ebs_attachment_is_accepted() -> bool {
    flux_core::stopped_charge_status(true, true, 1, true, 1, false, 0) == flux_core::VALID_CHARGES
}

#[flux::sig(fn() -> bool[true])]
pub fn stopped_ebs_without_rate_is_missing_charge() -> bool {
    flux_core::stopped_charge_status(true, true, 1, false, 0, false, 0) == flux_core::MISSING_CHARGE
}

#[flux::sig(fn() -> bool[true])]
pub fn stopped_without_attachments_is_missing_charge() -> bool {
    flux_core::stopped_charge_status(true, false, 0, false, 0, false, 0)
        == flux_core::MISSING_CHARGE
}

#[flux::sig(fn() -> bool[true])]
pub fn negative_attached_ebs_quantity_is_rejected() -> bool {
    flux_core::stopped_charge_status(true, true, -1, true, 1, false, 0)
        == flux_core::INVALID_QUANTITY
}

#[flux::sig(fn() -> bool[true])]
pub fn negative_attached_rate_is_rejected() -> bool {
    flux_core::stopped_charge_status(true, true, 1, true, -1, false, 0) == flux_core::INVALID_RATE
}

#[flux::sig(fn() -> bool[true])]
pub fn negative_eip_charge_is_rejected() -> bool {
    flux_core::stopped_charge_status(true, false, 0, false, 0, true, -1) == flux_core::INVALID_RATE
}

#[flux::sig(fn() -> bool[true])]
pub fn running_instance_is_not_stopped_policy_eligible() -> bool {
    flux_core::stopped_charge_status(false, true, 1, true, 1, false, 0) == flux_core::NOT_ELIGIBLE
}

#[flux::sig(fn() -> bool[true])]
pub fn rate_without_ebs_is_invalid() -> bool {
    flux_core::stopped_charge_status(true, false, 0, true, 1, false, 0) == flux_core::INVALID_RATE
}

#[flux::sig(fn() -> bool[true])]
pub fn stopped_eip_only_attachment_is_accepted() -> bool {
    flux_core::stopped_charge_status(true, false, 0, false, 0, true, 1) == flux_core::VALID_CHARGES
}

#[flux::sig(fn() -> bool[true])]
pub fn ebs_and_eip_attachments_are_accepted() -> bool {
    flux_core::stopped_charge_status(true, true, 10, true, 2, true, 1) == flux_core::VALID_CHARGES
}

#[flux::sig(fn() -> bool[true])]
pub fn negative_eip_with_ebs_is_rejected() -> bool {
    flux_core::stopped_charge_status(true, true, 10, true, 2, true, -1) == flux_core::INVALID_RATE
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_missing_cpu_is_not_a_match() -> bool {
    flux_core::low_peak_cpu_status(
        false, false, 0, true, 60, true, 1, true, 200, true, 100, true, 10, 60,
    ) == flux_core::NOT_ELIGIBLE
}

#[flux::sig(fn() -> bool[true])]
pub fn missing_cpu_on_running_instance_is_not_a_match() -> bool {
    flux_core::low_peak_cpu_status(
        true, false, 0, true, 60, true, 1, true, 200, true, 100, true, 10, 60,
    ) == flux_core::MISSING_CPU
}

#[flux::sig(fn() -> bool[true])]
pub fn exact_low_cpu_and_memory_threshold_is_accepted() -> bool {
    flux_core::low_peak_cpu_status(
        true, true, 10, true, 60, true, 1, true, 200, true, 100, true, 10, 60,
    ) == flux_core::WITHIN_LIMIT
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_one_above_cpu_limit_is_rejected() -> bool {
    flux_core::low_peak_cpu_status(
        true, true, 11, true, 60, true, 1, true, 200, true, 100, true, 10, 60,
    ) == flux_core::OVER_LIMIT
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_one_above_memory_limit_is_rejected() -> bool {
    flux_core::low_peak_cpu_status(
        true, true, 10, true, 61, true, 1, true, 200, true, 100, true, 10, 60,
    ) == flux_core::OVER_LIMIT
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_percent_over_hundred_is_rejected() -> bool {
    flux_core::low_peak_cpu_status(
        true, true, 101, true, 60, true, 1, true, 200, true, 100, true, 10, 60,
    ) == flux_core::INVALID_PERCENT_OR_WINDOW
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_negative_cpu_is_invalid() -> bool {
    flux_core::low_peak_cpu_status(
        true, true, -1, true, 60, true, 1, true, 200, true, 100, true, 10, 60,
    ) == flux_core::INVALID_PERCENT_OR_WINDOW
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_negative_memory_is_invalid() -> bool {
    flux_core::low_peak_cpu_status(
        true, true, 10, true, -1, true, 1, true, 200, true, 100, true, 10, 60,
    ) == flux_core::INVALID_PERCENT_OR_WINDOW
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_missing_memory_is_not_a_match() -> bool {
    flux_core::low_peak_cpu_status(
        true, true, 10, false, 0, true, 1, true, 200, true, 100, true, 10, 60,
    ) == flux_core::MISSING_MEMORY
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_missing_window_is_not_a_match() -> bool {
    flux_core::low_peak_cpu_status(
        true, true, 10, true, 60, false, 0, true, 200, true, 100, true, 10, 60,
    ) == flux_core::MISSING_WINDOW
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_missing_current_cost_is_not_a_match() -> bool {
    flux_core::low_peak_cpu_status(
        true, true, 10, true, 60, true, 1, false, 0, true, 100, true, 10, 60,
    ) == flux_core::MISSING_CURRENT_COST
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_missing_target_cost_is_not_a_match() -> bool {
    flux_core::low_peak_cpu_status(
        true, true, 10, true, 60, true, 1, true, 200, false, 0, true, 10, 60,
    ) == flux_core::MISSING_TARGET_COST
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_negative_target_cost_is_invalid() -> bool {
    flux_core::low_peak_cpu_status(
        true, true, 10, true, 60, true, 1, true, 200, true, -1, true, 10, 60,
    ) == flux_core::INVALID_COST
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_missing_target_type_is_not_a_match() -> bool {
    flux_core::low_peak_cpu_status(
        true, true, 10, true, 60, true, 1, true, 200, true, 100, false, 10, 60,
    ) == flux_core::MISSING_TARGET_TYPE
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_negative_cost_is_rejected() -> bool {
    flux_core::low_peak_cpu_status(
        true, true, 10, true, 60, true, 1, true, -1, true, 100, true, 10, 60,
    ) == flux_core::INVALID_COST
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_target_not_cheaper_is_rejected() -> bool {
    flux_core::low_peak_cpu_status(
        true, true, 10, true, 60, true, 1, true, 100, true, 100, true, 10, 60,
    ) == flux_core::TARGET_NOT_CHEAPER
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_more_expensive_target_is_rejected() -> bool {
    flux_core::low_peak_cpu_status(
        true, true, 10, true, 60, true, 1, true, 100, true, 101, true, 10, 60,
    ) == flux_core::TARGET_NOT_CHEAPER
}

#[flux::sig(fn() -> bool[true])]
pub fn non_running_instance_is_not_cpu_eligible() -> bool {
    flux_core::low_peak_cpu_status(
        false, true, 10, true, 60, true, 1, true, 200, true, 100, true, 10, 60,
    ) == flux_core::NOT_ELIGIBLE
}

#[flux::sig(fn() -> bool[true])]
pub fn non_positive_window_is_invalid() -> bool {
    flux_core::low_peak_cpu_status(
        true, true, 10, true, 60, true, 0, true, 200, true, 100, true, 10, 60,
    ) == flux_core::INVALID_PERCENT_OR_WINDOW
}

#[flux::sig(fn() -> bool[true])]
pub fn invalid_utilization_ceiling_is_rejected() -> bool {
    flux_core::low_peak_cpu_status(
        true, true, 10, true, 60, true, 1, true, 200, true, 100, true, 101, 60,
    ) == flux_core::INVALID_LIMIT
}
