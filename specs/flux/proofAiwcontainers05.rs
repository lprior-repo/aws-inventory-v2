#[cfg(flux)]
extern crate flux_core as flux_std_specs;
#[path = "../../crates/assessment/src/waste/wcontainers05/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn(p95: u16{p95 <= 200}) -> bool[p95 <= 200]))]
pub fn service_p95_at_twenty_percent_is_eligible(p95: u16) -> bool {
    flux_core::p95_at_or_below_threshold(p95, 200)
}

#[cfg_attr(flux, flux::sig(fn(started_at: u64, now: u64, lookback: u64) -> bool[now >= started_at && now - started_at > lookback]))]
pub fn elapsed_strictly_exceeds_lookback(started_at: u64, now: u64, lookback: u64) -> bool {
    flux_core::elapsed_exceeds_lookback(started_at, now, lookback)
}
