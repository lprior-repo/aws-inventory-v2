#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::refined_by(running: bool, cpu_present: bool, cpu: int, memory_present: bool, memory: int, window_present: bool, window: int, current_present: bool, current: int, target_present: bool, target: int, target_type_present: bool, cpu_limit: int, memory_limit: int))]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LowPeakCpuInputs {
    #[cfg_attr(flux, flux::field(bool[running]))]
    pub running: bool,
    #[cfg_attr(flux, flux::field(bool[cpu_present]))]
    pub cpu_present: bool,
    #[cfg_attr(flux, flux::field(i128[cpu]))]
    pub cpu: i128,
    #[cfg_attr(flux, flux::field(bool[memory_present]))]
    pub memory_present: bool,
    #[cfg_attr(flux, flux::field(i128[memory]))]
    pub memory: i128,
    #[cfg_attr(flux, flux::field(bool[window_present]))]
    pub window_present: bool,
    #[cfg_attr(flux, flux::field(i128[window]))]
    pub window: i128,
    #[cfg_attr(flux, flux::field(bool[current_present]))]
    pub current_present: bool,
    #[cfg_attr(flux, flux::field(i128[current]))]
    pub current: i128,
    #[cfg_attr(flux, flux::field(bool[target_present]))]
    pub target_present: bool,
    #[cfg_attr(flux, flux::field(i128[target]))]
    pub target: i128,
    #[cfg_attr(flux, flux::field(bool[target_type_present]))]
    pub target_type_present: bool,
    #[cfg_attr(flux, flux::field(i128[cpu_limit]))]
    pub cpu_limit: i128,
    #[cfg_attr(flux, flux::field(i128[memory_limit]))]
    pub memory_limit: i128,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn low_peak_cpu_status_spec(input: LowPeakCpuInputs) -> i32 {
        if !input.running { 11 }
        else if !input.cpu_present { 4 }
        else if !input.memory_present { 5 }
        else if !input.window_present { 6 }
        else if !input.current_present { 12 }
        else if !input.target_present { 13 }
        else if !input.target_type_present { 14 }
        else if input.cpu < 0 || input.cpu > 1000 || input.memory < 0 || input.memory > 1000 || input.window < 720 { 7 }
        else if input.current < 0 || input.target < 0 { 15 }
        else if input.cpu_limit < 0 || input.cpu_limit > 1000 || input.memory_limit < 0 || input.memory_limit > 1000 { 8 }
        else if input.cpu > input.cpu_limit || input.memory > input.memory_limit { 9 }
        else if input.target >= input.current { 16 }
        else { 10 }
    }

}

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
pub(crate) const TARGET_NOT_CHEAPER: i32 = 16;
pub(crate) const NO_ATTACHED_RESOURCE: i32 = 17;

#[cfg_attr(flux, flux::sig(fn(value: i128) -> bool[0 <= value && value <= 1000]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (0 <= value && value <= 1000)))]
pub(crate) fn valid_percent(value: i128) -> bool {
    matches!(value, 0..=1000)
}

#[cfg_attr(flux, flux::sig(fn(cpu: i128, memory: i128, cpu_limit: i128, memory_limit: i128) -> bool[cpu <= cpu_limit && memory <= memory_limit]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (cpu <= cpu_limit && memory <= memory_limit)))]
pub(crate) fn utilization_within_limits(
    cpu: i128,
    memory: i128,
    cpu_limit: i128,
    memory_limit: i128,
) -> bool {
    cpu <= cpu_limit && memory <= memory_limit
}

#[cfg_attr(flux, flux::sig(fn(input: LowPeakCpuInputs[@running, @cpu_present, @cpu, @memory_present, @memory, @window_present, @window, @current_present, @current, @target_present, @target, @target_type_present, @cpu_limit, @memory_limit]) -> i32[if !running { 11 } else if !cpu_present { 4 } else if !memory_present { 5 } else if !window_present { 6 } else if !current_present { 12 } else if !target_present { 13 } else if !target_type_present { 14 } else if cpu < 0 || cpu > 1000 || memory < 0 || memory > 1000 || window < 720 { 7 } else if current < 0 || target < 0 { 15 } else if cpu_limit < 0 || cpu_limit > 1000 || memory_limit < 0 || memory_limit > 1000 { 8 } else if cpu > cpu_limit || memory > memory_limit { 9 } else if target >= current { 16 } else { 10 }]))]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(low_peak_cpu_status_spec))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == low_peak_cpu_status_spec(input)))]
pub(crate) fn low_peak_cpu_status(input: LowPeakCpuInputs) -> i32 {
    let LowPeakCpuInputs {
        running,
        cpu_present,
        cpu,
        memory_present,
        memory,
        window_present,
        window,
        current_present,
        current,
        target_present,
        target,
        target_type_present,
        cpu_limit,
        memory_limit,
    } = input;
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
    } else if !valid_percent(cpu) || !valid_percent(memory) || window < 720 {
        INVALID_PERCENT_OR_WINDOW
    } else if current < 0 || target < 0 {
        INVALID_COST
    } else if !valid_percent(cpu_limit) || !valid_percent(memory_limit) {
        INVALID_LIMIT
    } else if !utilization_within_limits(cpu, memory, cpu_limit, memory_limit) {
        OVER_LIMIT
    } else if target >= current {
        TARGET_NOT_CHEAPER
    } else {
        WITHIN_LIMIT
    }
}

#[cfg_attr(flux, flux::refined_by(stopped: bool, duration_present: bool, duration: int, inventory_complete: bool, ebs_present: bool, gib: int, rate_present: bool, rate: int, eip_present: bool, eip: int))]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoppedChargeInputs {
    #[cfg_attr(flux, flux::field(bool[stopped]))]
    pub stopped: bool,
    #[cfg_attr(flux, flux::field(bool[duration_present]))]
    pub duration_present: bool,
    #[cfg_attr(flux, flux::field(i128[duration]))]
    pub duration: i128,
    #[cfg_attr(flux, flux::field(bool[inventory_complete]))]
    pub inventory_complete: bool,
    #[cfg_attr(flux, flux::field(bool[ebs_present]))]
    pub ebs_present: bool,
    #[cfg_attr(flux, flux::field(i128[gib]))]
    pub gib: i128,
    #[cfg_attr(flux, flux::field(bool[rate_present]))]
    pub rate_present: bool,
    #[cfg_attr(flux, flux::field(i128[rate]))]
    pub rate: i128,
    #[cfg_attr(flux, flux::field(bool[eip_present]))]
    pub eip_present: bool,
    #[cfg_attr(flux, flux::field(i128[eip]))]
    pub eip: i128,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn stopped_charge_status_spec(input: StoppedChargeInputs) -> i32 {
        if !input.stopped { 11 }
        else if !input.duration_present { 6 }
        else if input.duration < 0 { 7 }
        else if input.duration <= 24 { 11 }
        else if !input.inventory_complete { 0 }
        else if !input.ebs_present && input.rate_present { 1 }
        else if !input.ebs_present && !input.eip_present { 17 }
        else if input.ebs_present && input.gib < 0 { 2 }
        else if input.ebs_present && !input.rate_present { 0 }
        else if (input.ebs_present && input.rate < 0) || (input.eip_present && input.eip < 0) { 1 }
        else { 3 }
    }
}

#[cfg_attr(flux, flux::sig(fn(input: StoppedChargeInputs[@stopped, @duration_present, @duration, @inventory_complete, @ebs_present, @gib, @rate_present, @rate, @eip_present, @eip]) -> i32[if !stopped { 11 } else if !duration_present { 6 } else if duration < 0 { 7 } else if duration <= 24 { 11 } else if !inventory_complete { 0 } else if !ebs_present && rate_present { 1 } else if !ebs_present && !eip_present { 17 } else if ebs_present && gib < 0 { 2 } else if ebs_present && !rate_present { 0 } else if (ebs_present && rate < 0) || (eip_present && eip < 0) { 1 } else { 3 }]))]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(stopped_charge_status_spec)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == stopped_charge_status_spec(input)))]
pub(crate) fn stopped_charge_status(input: StoppedChargeInputs) -> i32 {
    let StoppedChargeInputs {
        stopped,
        duration_present,
        duration,
        inventory_complete,
        ebs_present,
        gib,
        rate_present,
        rate,
        eip_present,
        eip,
    } = input;
    if !stopped {
        NOT_ELIGIBLE
    } else if !duration_present {
        MISSING_WINDOW
    } else if duration < 0 {
        INVALID_PERCENT_OR_WINDOW
    } else if duration <= 24 {
        NOT_ELIGIBLE
    } else if !inventory_complete {
        MISSING_CHARGE
    } else if !ebs_present && rate_present {
        INVALID_RATE
    } else if !ebs_present && !eip_present {
        NO_ATTACHED_RESOURCE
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
