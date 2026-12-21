//! Small production decision kernels with Flux contracts; callers supply the
//! observed values and the policy classifier maps their outcomes to findings.

pub(crate) const MISSING_CHARGE: i32 = 0;
pub(crate) const INVALID_RATE: i32 = 1;
pub(crate) const INVALID_QUANTITY: i32 = 2;
pub(crate) const VALID_CHARGES: i32 = 3;
pub(crate) const MISSING_CPU: i32 = 4;
pub(crate) const MISSING_MEMORY: i32 = 5;
pub(crate) const MISSING_WINDOW: i32 = 6;
pub(crate) const INVALID_PERCENT_OR_WINDOW: i32 = 7;
pub(crate) const INVALID_LIMIT: i32 = 8;
pub(crate) const OVER_LIMIT: i32 = 9;
pub(crate) const WITHIN_LIMIT: i32 = 10;
pub(crate) const NOT_ELIGIBLE: i32 = 11;
pub(crate) const MISSING_CURRENT_COST: i32 = 12;
pub(crate) const MISSING_TARGET_COST: i32 = 13;
pub(crate) const MISSING_TARGET_TYPE: i32 = 14;
pub(crate) const INVALID_COST: i32 = 15;

#[cfg_attr(flux, flux::sig(fn(value: i128) -> bool[0 <= value && value <= 100]))]
pub(crate) fn valid_percent(value: i128) -> bool {
    value >= 0 && value <= 100
}

#[cfg_attr(flux, flux::sig(fn(cpu: i128, memory: i128, cpu_limit: i128, memory_limit: i128) -> bool[cpu <= cpu_limit && memory <= memory_limit]))]
pub(crate) fn utilization_within_limits(
    cpu: i128,
    memory: i128,
    cpu_limit: i128,
    memory_limit: i128,
) -> bool {
    cpu <= cpu_limit && memory <= memory_limit
}

#[cfg_attr(flux, flux::sig(fn(running: bool, cpu_present: bool, cpu: i128, memory_present: bool, memory: i128, window_present: bool, window: i128, current_present: bool, current: i128, target_present: bool, target: i128, target_type_present: bool, cpu_limit: i128, memory_limit: i128) -> i32[if !running { 11 } else if !cpu_present { 4 } else if !memory_present { 5 } else if !window_present { 6 } else if !current_present { 12 } else if !target_present { 13 } else if !target_type_present { 14 } else if !valid_percent(cpu) || !valid_percent(memory) || window <= 0 { 7 } else if current < 0 || target < 0 { 15 } else if !valid_percent(cpu_limit) || !valid_percent(memory_limit) { 8 } else if cpu > cpu_limit || memory > memory_limit { 9 } else { 10 }]))]
pub(crate) fn low_peak_cpu_status(
    running: bool,
    cpu_present: bool,
    cpu: i128,
    memory_present: bool,
    memory: i128,
    window_present: bool,
    window: i128,
    current_present: bool,
    current: i128,
    target_present: bool,
    target: i128,
    target_type_present: bool,
    cpu_limit: i128,
    memory_limit: i128,
) -> i32 {
    if !running {
        NOT_ELIGIBLE
    } else if !cpu_present {
        MISSING_CPU
    } else if !memory_present {
        MISSING_MEMORY
    } else if !window_present {
        MISSING_WINDOW
    } else if !current_present {
        MISSING_CURRENT_COST
    } else if !target_present {
        MISSING_TARGET_COST
    } else if !target_type_present {
        MISSING_TARGET_TYPE
    } else if !valid_percent(cpu) || !valid_percent(memory) || window <= 0 {
        INVALID_PERCENT_OR_WINDOW
    } else if current < 0 || target < 0 {
        INVALID_COST
    } else if !valid_percent(cpu_limit) || !valid_percent(memory_limit) {
        INVALID_LIMIT
    } else if !utilization_within_limits(cpu, memory, cpu_limit, memory_limit) {
        OVER_LIMIT
    } else {
        WITHIN_LIMIT
    }
}

#[cfg_attr(flux, flux::sig(fn(stopped: bool, ebs_present: bool, gib: i128, rate_present: bool, rate: i128, eip_present: bool, eip: i128) -> i32[if !stopped { 11 } else if !ebs_present && rate_present { 1 } else if !ebs_present && !eip_present { 0 } else if ebs_present && gib < 0 { 2 } else if ebs_present && !rate_present { 0 } else if (ebs_present && rate < 0) || (eip_present && eip < 0) { 1 } else { 3 }]))]
pub(crate) fn stopped_charge_status(
    stopped: bool,
    ebs_present: bool,
    gib: i128,
    rate_present: bool,
    rate: i128,
    eip_present: bool,
    eip: i128,
) -> i32 {
    if !stopped {
        NOT_ELIGIBLE
    } else if !ebs_present && rate_present {
        INVALID_RATE
    } else if !ebs_present && !eip_present {
        MISSING_CHARGE
    } else if ebs_present && gib < 0 {
        INVALID_QUANTITY
    } else if ebs_present && !rate_present {
        MISSING_CHARGE
    } else if (ebs_present && rate < 0) || (eip_present && eip < 0) {
        INVALID_RATE
    } else {
        VALID_CHARGES
    }
}
