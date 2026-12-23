#[cfg(flux)]
extern crate flux_core as flux_std_specs;
#[path = "../../crates/assessment/src/waste/wcontainers05/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn(age: u64{age >= 86401}) -> bool[age >= 86401]))]
pub fn stopped_task_is_beyond_lookback(age: u64) -> bool {
    flux_core::age_meets_lookback(age, 86401)
}

#[cfg_attr(flux, flux::sig(fn(age: u64{age <= 86400}) -> bool[age < 86401]))]
pub fn task_at_or_inside_boundary_is_not_a_finding(age: u64) -> bool {
    !flux_core::age_meets_lookback(age, 86401)
}

#[cfg_attr(flux, flux::sig(fn(cpu: u8, threshold: u8) -> bool[cpu < threshold]))]
pub fn cpu_utilization_is_strictly_below_threshold(cpu: u8, threshold: u8) -> bool {
    flux_core::cpu_below_threshold(cpu, threshold)
}

#[cfg_attr(flux, flux::sig(fn(p95: u16{p95 <= 200}) -> bool[p95 <= 200]))]
pub fn service_p95_at_twenty_percent_is_eligible(p95: u16) -> bool {
    flux_core::p95_at_or_below_threshold(p95, 200)
}
