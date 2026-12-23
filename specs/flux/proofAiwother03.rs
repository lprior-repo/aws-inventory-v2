//! Flux checks call the same pure FSx and Kinesis core used in production.
#[cfg(flux)]
extern crate flux_core;

#[path = "../../crates/assessment/src/waste/wother03/core.rs"]
mod production;

#[cfg_attr(flux, flux::sig(fn() -> Option<u64[2147483648]>[true]))]
fn fsx_gib_conversion_is_exact() -> Option<u64> {
    production::fsx_capacity_bytes(2)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<u64[0]>[false]))]
fn fsx_overflowing_gib_conversion_is_rejected() -> Option<u64> {
    production::fsx_capacity_bytes(u64::MAX)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn fsx_exact_eighty_percent_is_observed() -> bool {
    production::free_capacity_at_least_eighty_percent(80, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn fsx_one_below_eighty_percent_is_rejected() -> bool {
    production::free_capacity_at_least_eighty_percent(79, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn fsx_max_capacity_boundary_is_exact() -> bool {
    production::free_capacity_at_least_eighty_percent(u64::MAX - u64::MAX / 5, u64::MAX)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn fsx_free_above_capacity_is_rejected() -> bool {
    production::free_capacity_at_least_eighty_percent(101, 100)
}

#[cfg_attr(flux, flux::sig(fn(interval: bool, dependencies: bool) -> bool[interval && dependencies]))]
fn kinesis_requires_complete_interval_and_dependency_scope(
    interval: bool,
    dependencies: bool,
) -> bool {
    production::kinesis_evidence_complete(interval, dependencies)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn kinesis_empty_provisioned_stream_is_observed() -> bool {
    production::kinesis_empty_signal(0, 0, 3, production::StreamMode::Provisioned, 0, false, 24)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn kinesis_nonzero_incoming_bytes_is_rejected() -> bool {
    production::kinesis_empty_signal(1, 0, 3, production::StreamMode::Provisioned, 0, false, 24)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn kinesis_nonzero_incoming_records_is_rejected() -> bool {
    production::kinesis_empty_signal(0, 1, 3, production::StreamMode::Provisioned, 0, false, 24)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn kinesis_consumers_protection_and_retention_are_checked() -> bool {
    !production::kinesis_empty_signal(0, 0, 3, production::StreamMode::Provisioned, 1, false, 24)
        && !production::kinesis_empty_signal(
            0,
            0,
            3,
            production::StreamMode::Provisioned,
            0,
            true,
            24,
        )
        && !production::kinesis_empty_signal(
            0,
            0,
            3,
            production::StreamMode::Provisioned,
            0,
            false,
            25,
        )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn fsx_requires_explicit_absent_exclusions() -> bool {
    production::fsx_exclusions_absent(Some(false), Some(false), Some(false))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn fsx_exclusion_present_or_missing_fails_closed() -> bool {
    !production::fsx_exclusions_absent(Some(true), Some(false), Some(false))
        && !production::fsx_exclusions_absent(Some(false), None, Some(false))
        && !production::fsx_exclusions_absent(Some(false), Some(false), None)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn kinesis_requires_producer_active_evidence() -> bool {
    production::kinesis_producer_active(Some(false))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn kinesis_outage_or_missing_health_fails_closed() -> bool {
    !production::kinesis_producer_active(Some(true)) && !production::kinesis_producer_active(None)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn kinesis_provisioned_zero_shards_are_rejected() -> bool {
    production::kinesis_empty_signal(0, 0, 0, production::StreamMode::Provisioned, 0, false, 24)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn kinesis_on_demand_zero_shards_are_observed() -> bool {
    production::kinesis_empty_signal(0, 0, 0, production::StreamMode::OnDemand, 0, false, 24)
}

fn main() {}
