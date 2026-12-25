#[path = "../../crates/assessment/src/waste/wec201/flux_core.rs"]
mod flux_core;

#[flux::sig(fn() -> bool[true])]
pub fn percent_zero_is_valid() -> bool {
    flux_core::valid_percent(0)
}

#[flux::sig(fn() -> bool[true])]
pub fn percent_hundred_is_valid() -> bool {
    flux_core::valid_percent(1000)
}

#[flux::sig(fn() -> bool[false])]
pub fn percent_below_zero_is_invalid() -> bool {
    flux_core::valid_percent(-1)
}

#[flux::sig(fn() -> bool[false])]
pub fn percent_above_hundred_is_invalid() -> bool {
    flux_core::valid_percent(1001)
}

#[flux::sig(fn() -> bool[true])]
pub fn stopped_ebs_attachment_is_accepted() -> bool {
    flux_core::stopped_charge_status(flux_core::StoppedChargeInputs {
        stopped: true,
        duration_present: true,
        duration: 25,
        inventory_complete: true,
        ebs_present: true,
        gib: 1,
        rate_present: true,
        rate: 1,
        eip_present: false,
        eip: 0,
    }) == flux_core::VALID_CHARGES
}

#[flux::sig(fn() -> bool[true])]
pub fn stopped_duration_must_exceed_24_hours() -> bool {
    flux_core::stopped_charge_status(flux_core::StoppedChargeInputs {
        stopped: true,
        duration_present: true,
        duration: 24,
        inventory_complete: true,
        ebs_present: true,
        gib: 1,
        rate_present: true,
        rate: 1,
        eip_present: false,
        eip: 0,
    }) == flux_core::NOT_ELIGIBLE
}

#[flux::sig(fn() -> bool[true])]
pub fn missing_stopped_duration_is_unassessed() -> bool {
    flux_core::stopped_charge_status(flux_core::StoppedChargeInputs {
        stopped: true,
        duration_present: false,
        duration: 0,
        inventory_complete: true,
        ebs_present: true,
        gib: 1,
        rate_present: true,
        rate: 1,
        eip_present: false,
        eip: 0,
    }) == flux_core::MISSING_WINDOW
}

#[flux::sig(fn() -> bool[true])]
pub fn stopped_ebs_without_rate_is_missing_charge() -> bool {
    flux_core::stopped_charge_status(flux_core::StoppedChargeInputs {
        stopped: true,
        duration_present: true,
        duration: 25,
        inventory_complete: true,
        ebs_present: true,
        gib: 1,
        rate_present: false,
        rate: 0,
        eip_present: false,
        eip: 0,
    }) == flux_core::MISSING_CHARGE
}

#[flux::sig(fn() -> bool[true])]
pub fn stopped_without_attachments_is_missing_charge() -> bool {
    flux_core::stopped_charge_status(flux_core::StoppedChargeInputs {
        stopped: true,
        duration_present: true,
        duration: 25,
        inventory_complete: false,
        ebs_present: false,
        gib: 0,
        rate_present: false,
        rate: 0,
        eip_present: false,
        eip: 0,
    }) == flux_core::MISSING_CHARGE
}

#[flux::sig(fn() -> bool[true])]
pub fn stopped_complete_empty_inventory_is_not_matched() -> bool {
    flux_core::stopped_charge_status(flux_core::StoppedChargeInputs {
        stopped: true,
        duration_present: true,
        duration: 25,
        inventory_complete: true,
        ebs_present: false,
        gib: 0,
        rate_present: false,
        rate: 0,
        eip_present: false,
        eip: 0,
    }) == flux_core::NO_ATTACHED_RESOURCE
}

#[flux::sig(fn() -> bool[true])]
pub fn negative_attached_ebs_quantity_is_rejected() -> bool {
    flux_core::stopped_charge_status(flux_core::StoppedChargeInputs {
        stopped: true,
        duration_present: true,
        duration: 25,
        inventory_complete: true,
        ebs_present: true,
        gib: -1,
        rate_present: true,
        rate: 1,
        eip_present: false,
        eip: 0,
    }) == flux_core::INVALID_QUANTITY
}

#[flux::sig(fn() -> bool[true])]
pub fn negative_attached_rate_is_rejected() -> bool {
    flux_core::stopped_charge_status(flux_core::StoppedChargeInputs {
        stopped: true,
        duration_present: true,
        duration: 25,
        inventory_complete: true,
        ebs_present: true,
        gib: 1,
        rate_present: true,
        rate: -1,
        eip_present: false,
        eip: 0,
    }) == flux_core::INVALID_RATE
}

#[flux::sig(fn() -> bool[true])]
pub fn negative_eip_charge_is_rejected() -> bool {
    flux_core::stopped_charge_status(flux_core::StoppedChargeInputs {
        stopped: true,
        duration_present: true,
        duration: 25,
        inventory_complete: true,
        ebs_present: false,
        gib: 0,
        rate_present: false,
        rate: 0,
        eip_present: true,
        eip: -1,
    }) == flux_core::INVALID_RATE
}

#[flux::sig(fn() -> bool[true])]
pub fn running_instance_is_not_stopped_policy_eligible() -> bool {
    flux_core::stopped_charge_status(flux_core::StoppedChargeInputs {
        stopped: false,
        duration_present: true,
        duration: 25,
        inventory_complete: true,
        ebs_present: true,
        gib: 1,
        rate_present: true,
        rate: 1,
        eip_present: false,
        eip: 0,
    }) == flux_core::NOT_ELIGIBLE
}

#[flux::sig(fn() -> bool[true])]
pub fn rate_without_ebs_is_invalid() -> bool {
    flux_core::stopped_charge_status(flux_core::StoppedChargeInputs {
        stopped: true,
        duration_present: true,
        duration: 25,
        inventory_complete: true,
        ebs_present: false,
        gib: 0,
        rate_present: true,
        rate: 1,
        eip_present: false,
        eip: 0,
    }) == flux_core::INVALID_RATE
}

#[flux::sig(fn() -> bool[true])]
pub fn stopped_eip_only_attachment_is_accepted() -> bool {
    flux_core::stopped_charge_status(flux_core::StoppedChargeInputs {
        stopped: true,
        duration_present: true,
        duration: 25,
        inventory_complete: true,
        ebs_present: false,
        gib: 0,
        rate_present: false,
        rate: 0,
        eip_present: true,
        eip: 1,
    }) == flux_core::VALID_CHARGES
}

#[flux::sig(fn() -> bool[true])]
pub fn ebs_and_eip_attachments_are_accepted() -> bool {
    flux_core::stopped_charge_status(flux_core::StoppedChargeInputs {
        stopped: true,
        duration_present: true,
        duration: 25,
        inventory_complete: true,
        ebs_present: true,
        gib: 10,
        rate_present: true,
        rate: 2,
        eip_present: true,
        eip: 1,
    }) == flux_core::VALID_CHARGES
}

#[flux::sig(fn() -> bool[true])]
pub fn negative_eip_with_ebs_is_rejected() -> bool {
    flux_core::stopped_charge_status(flux_core::StoppedChargeInputs {
        stopped: true,
        duration_present: true,
        duration: 25,
        inventory_complete: true,
        ebs_present: true,
        gib: 10,
        rate_present: true,
        rate: 2,
        eip_present: true,
        eip: -1,
    }) == flux_core::INVALID_RATE
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_missing_cpu_is_not_a_match() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: false,
        cpu: 0,
        memory_present: true,
        memory: 250,
        window_present: true,
        window: 720,
        current_present: true,
        current: 200,
        target_present: true,
        target: 100,
        target_type_present: true,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::MISSING_CPU
}

#[flux::sig(fn() -> bool[true])]
pub fn missing_cpu_on_running_instance_is_not_a_match() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: false,
        cpu: 0,
        memory_present: true,
        memory: 250,
        window_present: true,
        window: 720,
        current_present: true,
        current: 200,
        target_present: true,
        target: 100,
        target_type_present: true,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::MISSING_CPU
}

#[flux::sig(fn() -> bool[true])]
pub fn exact_low_cpu_and_memory_threshold_is_accepted() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: true,
        cpu: 100,
        memory_present: true,
        memory: 250,
        window_present: true,
        window: 720,
        current_present: true,
        current: 200,
        target_present: true,
        target: 100,
        target_type_present: true,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::WITHIN_LIMIT
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_one_above_cpu_limit_is_rejected() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: true,
        cpu: 101,
        memory_present: true,
        memory: 250,
        window_present: true,
        window: 720,
        current_present: true,
        current: 200,
        target_present: true,
        target: 100,
        target_type_present: true,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::OVER_LIMIT
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_one_above_memory_limit_is_rejected() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: true,
        cpu: 100,
        memory_present: true,
        memory: 251,
        window_present: true,
        window: 720,
        current_present: true,
        current: 200,
        target_present: true,
        target: 100,
        target_type_present: true,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::OVER_LIMIT
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_percent_over_hundred_is_rejected() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: true,
        cpu: 1001,
        memory_present: true,
        memory: 250,
        window_present: true,
        window: 720,
        current_present: true,
        current: 200,
        target_present: true,
        target: 100,
        target_type_present: true,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::INVALID_PERCENT_OR_WINDOW
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_negative_cpu_is_invalid() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: true,
        cpu: -1,
        memory_present: true,
        memory: 250,
        window_present: true,
        window: 720,
        current_present: true,
        current: 200,
        target_present: true,
        target: 100,
        target_type_present: true,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::INVALID_PERCENT_OR_WINDOW
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_negative_memory_is_invalid() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: true,
        cpu: 100,
        memory_present: true,
        memory: -1,
        window_present: true,
        window: 720,
        current_present: true,
        current: 200,
        target_present: true,
        target: 100,
        target_type_present: true,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::INVALID_PERCENT_OR_WINDOW
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_missing_memory_is_not_a_match() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: true,
        cpu: 100,
        memory_present: false,
        memory: 250,
        window_present: true,
        window: 720,
        current_present: true,
        current: 200,
        target_present: true,
        target: 100,
        target_type_present: true,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::MISSING_MEMORY
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_missing_window_is_not_a_match() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: true,
        cpu: 100,
        memory_present: true,
        memory: 250,
        window_present: false,
        window: 719,
        current_present: true,
        current: 200,
        target_present: true,
        target: 100,
        target_type_present: true,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::MISSING_WINDOW
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_missing_current_cost_is_not_a_match() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: true,
        cpu: 100,
        memory_present: true,
        memory: 250,
        window_present: true,
        window: 720,
        current_present: false,
        current: 0,
        target_present: true,
        target: 100,
        target_type_present: true,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::MISSING_CURRENT_COST
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_missing_target_cost_is_not_a_match() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: true,
        cpu: 100,
        memory_present: true,
        memory: 250,
        window_present: true,
        window: 720,
        current_present: true,
        current: 200,
        target_present: false,
        target: 0,
        target_type_present: true,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::MISSING_TARGET_COST
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_negative_target_cost_is_invalid() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: true,
        cpu: 100,
        memory_present: true,
        memory: 250,
        window_present: true,
        window: 720,
        current_present: true,
        current: 200,
        target_present: true,
        target: -1,
        target_type_present: true,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::INVALID_COST
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_missing_target_type_is_not_a_match() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: true,
        cpu: 100,
        memory_present: true,
        memory: 250,
        window_present: true,
        window: 720,
        current_present: true,
        current: 200,
        target_present: true,
        target: 100,
        target_type_present: false,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::MISSING_TARGET_TYPE
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_negative_cost_is_rejected() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: true,
        cpu: 100,
        memory_present: true,
        memory: 250,
        window_present: true,
        window: 720,
        current_present: true,
        current: -1,
        target_present: true,
        target: 100,
        target_type_present: true,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::INVALID_COST
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_target_not_cheaper_is_rejected() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: true,
        cpu: 100,
        memory_present: true,
        memory: 250,
        window_present: true,
        window: 720,
        current_present: true,
        current: 100,
        target_present: true,
        target: 100,
        target_type_present: true,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::TARGET_NOT_CHEAPER
}

#[flux::sig(fn() -> bool[true])]
pub fn low_cpu_more_expensive_target_is_rejected() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: true,
        cpu: 100,
        memory_present: true,
        memory: 250,
        window_present: true,
        window: 720,
        current_present: true,
        current: 100,
        target_present: true,
        target: 101,
        target_type_present: true,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::TARGET_NOT_CHEAPER
}

#[flux::sig(fn() -> bool[true])]
pub fn non_running_instance_is_not_cpu_eligible() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: false,
        cpu_present: true,
        cpu: 100,
        memory_present: true,
        memory: 250,
        window_present: true,
        window: 720,
        current_present: true,
        current: 200,
        target_present: true,
        target: 100,
        target_type_present: true,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::NOT_ELIGIBLE
}

#[flux::sig(fn() -> bool[true])]
pub fn non_positive_window_is_invalid() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: true,
        cpu: 100,
        memory_present: true,
        memory: 250,
        window_present: true,
        window: 719,
        current_present: true,
        current: 200,
        target_present: true,
        target: 100,
        target_type_present: true,
        cpu_limit: 100,
        memory_limit: 250,
    }) == flux_core::INVALID_PERCENT_OR_WINDOW
}

#[flux::sig(fn() -> bool[true])]
pub fn invalid_utilization_ceiling_is_rejected() -> bool {
    flux_core::low_peak_cpu_status(flux_core::LowPeakCpuInputs {
        running: true,
        cpu_present: true,
        cpu: 100,
        memory_present: true,
        memory: 250,
        window_present: true,
        window: 720,
        current_present: true,
        current: 200,
        target_present: true,
        target: 100,
        target_type_present: true,
        cpu_limit: 1001,
        memory_limit: 250,
    }) == flux_core::INVALID_LIMIT
}
