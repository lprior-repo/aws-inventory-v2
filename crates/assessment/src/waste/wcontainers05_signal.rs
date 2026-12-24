#[cfg(inventory_verus)]
use vstd::prelude::*;
#[path = "wcontainers05/flux_core.rs"]
mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
pub const ORPHAN_LOOKBACK_SECONDS: u64 = 24 * 60 * 60;
#[cfg_attr(inventory_verus, verus_verify)]
pub const CPU_LOOKBACK_SECONDS: u64 = 30 * 24 * 60 * 60;
#[cfg_attr(inventory_verus, verus_verify)]
pub const CPU_UTILIZATION_THRESHOLD_TENTHS_PERCENT: u16 = 200;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrphanTaskSignalInput {
    pub scope_complete: Option<bool>,
    pub running: Option<bool>,
    pub fargate: Option<bool>,
    pub stopped_at: Option<u64>,
    pub resource_nonempty: Option<bool>,
    pub task_owned: Option<bool>,
    pub billed_bytes_per_hour: Option<u64>,
    pub continuing_charge: Option<bool>,
    pub owner_verified_charge: Option<bool>,
    pub data_in_use: Option<bool>,
    pub now: u64,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServiceCpuSignalInput {
    pub scope_complete: Option<bool>,
    pub reservation: Option<u32>,
    pub p95_tenths_percent: Option<u16>,
    pub window: Option<u64>,
    pub complete: Option<bool>,
    pub latency_headroom_required: Option<bool>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(input: OrphanTaskSignalInput) -> u8))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    input.scope_complete == Some(false) ==> result == 1,
    input.scope_complete == Some(true)
        && (input.running == Some(true) || input.fargate == Some(false)
            || input.task_owned == Some(false) || input.billed_bytes_per_hour == Some(0)
            || input.continuing_charge == Some(false) || input.owner_verified_charge == Some(false)
            || input.data_in_use == Some(true)) ==> result == 3,
    input.scope_complete == Some(true) && input.running == Some(false)
        && input.fargate == Some(true) && input.stopped_at.is_some()
        && input.resource_nonempty == Some(true) && input.task_owned == Some(true)
        && input.billed_bytes_per_hour.is_some() && input.billed_bytes_per_hour.unwrap() > 0
        && input.continuing_charge == Some(true) && input.owner_verified_charge == Some(true)
        && input.data_in_use == Some(false) && input.stopped_at.unwrap() <= input.now
        && input.stopped_at.unwrap().checked_add(ORPHAN_LOOKBACK_SECONDS).is_some()
        && input.now > input.stopped_at.unwrap() + ORPHAN_LOOKBACK_SECONDS ==> result == 4,
    input.scope_complete == Some(true) && input.running == Some(false)
        && input.fargate == Some(true) && input.stopped_at.is_some()
        && input.resource_nonempty == Some(true) && input.task_owned == Some(true)
        && input.billed_bytes_per_hour.is_some() && input.billed_bytes_per_hour.unwrap() > 0
        && input.continuing_charge == Some(true) && input.owner_verified_charge == Some(true)
        && input.data_in_use == Some(false) && input.stopped_at.unwrap() <= input.now
        && input.now <= input.stopped_at.unwrap() + ORPHAN_LOOKBACK_SECONDS ==> result == 3,
    input.scope_complete == Some(true) && input.running == Some(false)
        && input.fargate == Some(true) && input.stopped_at.is_none()
        && input.resource_nonempty == None && input.task_owned == Some(true)
        && input.billed_bytes_per_hour.is_some() && input.billed_bytes_per_hour.unwrap() > 0
        && input.continuing_charge == Some(true) && input.owner_verified_charge == Some(true)
        && input.data_in_use == Some(false) ==> result == 0,
    input.scope_complete == Some(true) && input.running == Some(false)
        && input.fargate == Some(true) && input.stopped_at.is_some()
        && input.resource_nonempty == Some(true) && input.task_owned == Some(true)
        && input.billed_bytes_per_hour.is_none() && input.continuing_charge == Some(true)
        && input.owner_verified_charge == Some(true) && input.data_in_use == Some(false) ==> result == 0,
    input.scope_complete == Some(true) && input.running == Some(false)
        && input.fargate == Some(true) && input.stopped_at.is_some()
        && input.resource_nonempty == Some(true) && input.task_owned == Some(true)
        && input.billed_bytes_per_hour.is_some() && input.billed_bytes_per_hour.unwrap() > 0
        && input.continuing_charge.is_none() && input.owner_verified_charge == Some(true)
        && input.data_in_use == Some(false) ==> result == 0,
    input.scope_complete == Some(true) && input.running == Some(false)
        && input.fargate == Some(true) && input.stopped_at.is_some()
        && input.resource_nonempty == Some(true) && input.task_owned == Some(true)
        && input.billed_bytes_per_hour.is_some() && input.billed_bytes_per_hour.unwrap() > 0
        && input.continuing_charge == Some(true) && input.owner_verified_charge.is_none()
        && input.data_in_use == Some(false) ==> result == 0,
))]
pub fn classify_orphan_task_signal_code(input: OrphanTaskSignalInput) -> u8 {
    if input.scope_complete == Some(false) {
        return 1;
    }
    if input.scope_complete.is_none() {
        return 0;
    }
    if input.running == Some(true)
        || input.fargate == Some(false)
        || input.task_owned == Some(false)
        || input.billed_bytes_per_hour == Some(0)
        || input.continuing_charge == Some(false)
        || input.owner_verified_charge == Some(false)
        || input.data_in_use == Some(true)
    {
        return 3;
    }
    let (
        Some(false),
        Some(true),
        Some(stopped_at),
        Some(true),
        Some(true),
        Some(billed_bytes_per_hour),
        Some(true),
        Some(true),
        Some(false),
    ) = (
        input.running,
        input.fargate,
        input.stopped_at,
        input.resource_nonempty,
        input.task_owned,
        input.billed_bytes_per_hour,
        input.continuing_charge,
        input.owner_verified_charge,
        input.data_in_use,
    )
    else {
        return 0;
    };
    if stopped_at > input.now {
        return 2;
    }
    if billed_bytes_per_hour == 0 {
        return 3;
    }
    let Some(minimum_age) = stopped_at.checked_add(ORPHAN_LOOKBACK_SECONDS) else {
        return 3;
    };
    if input.now <= minimum_age {
        return 3;
    }
    4
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(input: ServiceCpuSignalInput) -> u8))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    input.scope_complete == Some(false) ==> result == 1,
    input.scope_complete == Some(true) && input.complete == Some(false) ==> result == 0,
    input.scope_complete == Some(true) && input.complete == Some(true)
        && input.latency_headroom_required == Some(true) ==> result == 3,
    input.scope_complete == Some(true) && input.complete == Some(true)
        && input.latency_headroom_required == Some(false) && input.reservation == Some(0)
        && input.p95_tenths_percent.is_some() && input.window == Some(CPU_LOOKBACK_SECONDS) ==> result == 3,
    input.scope_complete == Some(true) && input.complete == Some(true)
        && input.latency_headroom_required == Some(false) && input.reservation.is_some()
        && input.reservation.unwrap() > 0 && input.p95_tenths_percent.is_some()
        && input.p95_tenths_percent.unwrap() > CPU_UTILIZATION_THRESHOLD_TENTHS_PERCENT
        && input.window == Some(CPU_LOOKBACK_SECONDS) ==> result == 3,
    input.scope_complete == Some(true) && input.complete == Some(true)
        && input.latency_headroom_required == Some(false) && input.reservation.is_some()
        && input.reservation.unwrap() > 0 && input.p95_tenths_percent.is_some()
        && input.p95_tenths_percent.unwrap() <= CPU_UTILIZATION_THRESHOLD_TENTHS_PERCENT
        && input.window == Some(CPU_LOOKBACK_SECONDS) ==> result == 4,
    input.scope_complete == Some(true) && input.complete == Some(true)
        && input.latency_headroom_required == Some(false) && input.reservation.is_some()
        && input.p95_tenths_percent.is_some() && input.window.is_some()
        && input.window.unwrap() < CPU_LOOKBACK_SECONDS ==> result == 0,
    input.scope_complete == Some(true) && input.complete == Some(true)
        && input.latency_headroom_required == Some(false) && input.reservation.is_some()
        && input.p95_tenths_percent.is_some() && input.window.is_some()
        && input.window.unwrap() > CPU_LOOKBACK_SECONDS ==> result == 2,
    input.scope_complete == Some(true) && input.complete == Some(true)
        && input.latency_headroom_required.is_none() ==> result == 0,
    input.scope_complete == Some(true) && input.complete == Some(true)
        && input.latency_headroom_required == Some(false) && input.reservation.is_none() ==> result == 0,
    input.scope_complete == Some(true) && input.complete == Some(true)
        && input.latency_headroom_required == Some(false) && input.reservation.is_some()
        && input.p95_tenths_percent.is_none() ==> result == 0,
    input.scope_complete == Some(true) && input.complete == Some(true)
        && input.latency_headroom_required == Some(false) && input.reservation.is_some()
        && input.p95_tenths_percent.is_some() && input.window.is_none() ==> result == 0,
))]
pub fn classify_underutilized_service_signal_code(input: ServiceCpuSignalInput) -> u8 {
    match input.scope_complete {
        Some(false) => return 1,
        Some(true) => {}
        None => return 0,
    }
    match input.complete {
        Some(false) | None => return 0,
        Some(true) => {}
    }
    match input.latency_headroom_required {
        Some(true) => return 3,
        Some(false) => {}
        None => return 0,
    }
    let Some(reservation) = input.reservation else {
        return 0;
    };
    let Some(p95) = input.p95_tenths_percent else {
        return 0;
    };
    let Some(window) = input.window else { return 0 };
    if window < CPU_LOOKBACK_SECONDS {
        return 0;
    }
    if window > CPU_LOOKBACK_SECONDS {
        return 2;
    }
    if reservation == 0 || p95 > CPU_UTILIZATION_THRESHOLD_TENTHS_PERCENT {
        return 3;
    }
    4
}
