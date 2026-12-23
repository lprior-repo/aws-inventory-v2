#[cfg(inventory_verus)]
use vstd::prelude::*;
#[path = "wcontainers05/flux_core.rs"]
mod flux_core;

pub const ORPHAN_LOOKBACK_SECONDS: u64 = 24 * 60 * 60;
pub const CPU_LOOKBACK_SECONDS: u64 = 30 * 24 * 60 * 60;
pub const CPU_UTILIZATION_THRESHOLD_TENTHS_PERCENT: u16 = 200;

#[cfg_attr(flux, flux::sig(fn(scope_complete: Option<bool>, running: Option<bool>, fargate: Option<bool>, stopped_at: Option<u64>, resource: Option<&str>, task_owned: Option<bool>, billed_bytes_per_hour: Option<u64>, continuing_charge: Option<bool>, owner_verified_charge: Option<bool>, data_in_use: Option<bool>, now: u64) -> u8))]
pub fn classify_orphan_task_signal_code(
    scope_complete: Option<bool>,
    running: Option<bool>,
    fargate: Option<bool>,
    stopped_at: Option<u64>,
    resource: Option<&str>,
    task_owned: Option<bool>,
    billed_bytes_per_hour: Option<u64>,
    continuing_charge: Option<bool>,
    owner_verified_charge: Option<bool>,
    data_in_use: Option<bool>,
    now: u64,
) -> u8 {
    if scope_complete == Some(false) {
        return 1;
    }
    if running == Some(true)
        || fargate == Some(false)
        || task_owned == Some(false)
        || billed_bytes_per_hour == Some(0)
        || continuing_charge == Some(false)
        || owner_verified_charge == Some(false)
        || data_in_use == Some(true)
    {
        return 3;
    }
    let (
        Some(true),
        Some(false),
        Some(true),
        Some(stopped_at),
        Some(resource),
        Some(true),
        Some(billed_bytes_per_hour),
        Some(true),
        Some(true),
        Some(false),
    ) = (
        scope_complete,
        running,
        fargate,
        stopped_at,
        resource,
        task_owned,
        billed_bytes_per_hour,
        continuing_charge,
        owner_verified_charge,
        data_in_use,
    )
    else {
        return 0;
    };
    if stopped_at > now {
        return 2;
    }
    if resource.is_empty() {
        return 0;
    }
    if billed_bytes_per_hour == 0 {
        return 3;
    }
    if !flux_core::elapsed_meets_lookback(stopped_at, now, ORPHAN_LOOKBACK_SECONDS + 1) {
        return 3;
    }
    4
}

#[cfg_attr(flux, flux::sig(fn(scope_complete: Option<bool>, reservation: Option<u32>, p95_tenths_percent: Option<u16>, window: Option<u64>, complete: Option<bool>, latency_headroom_required: Option<bool>) -> u8))]
pub fn classify_underutilized_service_signal_code(
    scope_complete: Option<bool>,
    reservation: Option<u32>,
    p95_tenths_percent: Option<u16>,
    window: Option<u64>,
    complete: Option<bool>,
    latency_headroom_required: Option<bool>,
) -> u8 {
    match scope_complete {
        Some(false) => return 1,
        Some(true) => {}
        None => return 0,
    }
    match complete {
        Some(false) | None => return 0,
        Some(true) => {}
    }
    match latency_headroom_required {
        Some(true) => return 3,
        Some(false) => {}
        None => return 0,
    }
    let Some(reservation) = reservation else {
        return 0;
    };
    let Some(p95) = p95_tenths_percent else {
        return 0;
    };
    let Some(window) = window else { return 0 };
    if window < CPU_LOOKBACK_SECONDS {
        return 0;
    }
    if window > CPU_LOOKBACK_SECONDS {
        return 2;
    }
    if reservation == 0
        || !flux_core::p95_at_or_below_threshold(p95, CPU_UTILIZATION_THRESHOLD_TENTHS_PERCENT)
    {
        return 3;
    }
    4
}
