#[path = "../../crates/assessment/src/waste/wrds08/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn(started_at: i64, ended_at: i64, complete: bool) -> bool[started_at <= ended_at && complete]))]
pub fn observation_interval_contract_is_exact(
    started_at: i64,
    ended_at: i64,
    complete: bool,
) -> bool {
    flux_core::observation_interval_valid(started_at, ended_at, complete)
}

#[cfg_attr(flux, flux::sig(fn(scaled_usd: i128) -> bool[scaled_usd > 0 && scaled_usd % 10000 == 0]))]
pub fn exact_positive_usd_micros_are_admitted(scaled_usd: i128) -> bool {
    flux_core::scaled_usd_is_exact(scaled_usd)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn incomplete_observation_interval_is_rejected() -> bool {
    flux_core::observation_interval_valid(0, 2_592_000, false)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn reversed_observation_interval_is_rejected() -> bool {
    flux_core::observation_interval_valid(2_592_000, 0, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn one_exact_gb_month_unit_is_admitted() -> bool {
    flux_core::scaled_usd_is_exact(10_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn fractional_cent_gb_month_rate_is_rejected() -> bool {
    flux_core::scaled_usd_is_exact(10_001)
}
