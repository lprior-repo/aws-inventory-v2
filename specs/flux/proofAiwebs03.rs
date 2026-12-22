#[cfg(flux)]
extern crate flux_core as flux_std_specs;

#[path = "../../crates/assessment/src/waste/webs03/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn() -> i128[125]))]
fn throughput_threshold() -> i128 {
    flux_core::rule_for(flux_core::CheckId::ExcessThroughput).threshold
}

#[cfg_attr(flux, flux::sig(fn() -> i128[3000]))]
fn iops_threshold() -> i128 {
    flux_core::rule_for(flux_core::CheckId::ExcessIops).threshold
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn throughput_exact_threshold_is_not_excess() -> bool {
    flux_core::qualifies_values(125, 125, throughput_threshold())
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn throughput_one_above_threshold_is_excess() -> bool {
    flux_core::qualifies_values(125, 126, throughput_threshold())
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn throughput_one_below_threshold_is_not_excess() -> bool {
    flux_core::qualifies_values(124, 124, throughput_threshold())
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn throughput_missing_observation_is_not_excess() -> bool {
    flux_core::qualifies(
        flux_core::VolumeEvidence {
            provisioned: 126,
            max_observed: None,
            lookback_days: None,
        },
        throughput_threshold(),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn throughput_active_observation_is_not_excess() -> bool {
    flux_core::qualifies_values(126, 126, throughput_threshold())
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn iops_exact_threshold_is_not_excess() -> bool {
    flux_core::qualifies_values(3000, 3000, iops_threshold())
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn iops_one_above_threshold_is_excess() -> bool {
    flux_core::qualifies_values(3000, 3001, iops_threshold())
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn iops_one_below_threshold_is_not_excess() -> bool {
    flux_core::qualifies_values(2999, 2999, iops_threshold())
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn iops_missing_observation_is_not_excess() -> bool {
    flux_core::qualifies(
        flux_core::VolumeEvidence {
            provisioned: 3001,
            max_observed: None,
            lookback_days: None,
        },
        iops_threshold(),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn iops_active_observation_is_not_excess() -> bool {
    flux_core::qualifies_values(3001, 3001, iops_threshold())
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_provisioned_quantity_is_inadmissible() -> bool {
    flux_core::quantities_valid_values(0, -1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_observed_quantity_is_inadmissible() -> bool {
    flux_core::quantities_valid_values(-1, 126)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[375]>))]
fn throughput_excess_is_exact() -> Option<i128> {
    flux_core::checked_excess(500, throughput_threshold())
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[1]>))]
fn throughput_adjacent_excess_is_exact() -> Option<i128> {
    flux_core::checked_excess(126, throughput_threshold())
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[0]>))]
fn throughput_threshold_excess_is_zero() -> Option<i128> {
    flux_core::checked_excess(125, throughput_threshold())
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128>))]
fn throughput_below_threshold_subtraction_is_not_hidden() -> Option<i128> {
    flux_core::checked_excess(124, throughput_threshold())
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[2000]>))]
fn iops_excess_is_exact() -> Option<i128> {
    flux_core::checked_excess(5000, iops_threshold())
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[1]>))]
fn iops_adjacent_excess_is_exact() -> Option<i128> {
    flux_core::checked_excess(3001, iops_threshold())
}

#[cfg_attr(
    flux,
    flux::sig(fn() -> Result<
        flux_core::ExcessPrice[7, 70000],
        flux_core::StoragePriceError
    >)
)]
fn throughput_scaled_price_conversion_is_exact()
-> Result<flux_core::ExcessPrice, flux_core::StoragePriceError> {
    flux_core::storage_excess_price_from_scaled(7 * 10_000_000_000, 70_000 * 10_000)
}

#[cfg_attr(
    flux,
    flux::sig(fn() -> Result<
        flux_core::ExcessPrice[2000, 8000],
        flux_core::StoragePriceError
    >)
)]
fn iops_scaled_price_conversion_is_exact()
-> Result<flux_core::ExcessPrice, flux_core::StoragePriceError> {
    flux_core::storage_excess_price_from_scaled(2000 * 10_000_000_000, 8000 * 10_000)
}
