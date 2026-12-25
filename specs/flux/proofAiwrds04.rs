#[cfg(flux)]
extern crate flux_core;

#[path = "../../crates/assessment/src/waste/wrds04/flux_core.rs"]
mod production;

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn serverless_policy_selects_cluster_minimum() -> bool {
    production::workload_matches_check(
        production::CheckId::OversizedServerlessMinimum,
        production::WorkloadKind::ServerlessCluster,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn serverless_policy_rejects_provisioned_instance() -> bool {
    production::workload_matches_check(
        production::CheckId::OversizedServerlessMinimum,
        production::WorkloadKind::ProvisionedInstance,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn iops_policy_selects_provisioned_instance() -> bool {
    production::workload_matches_check(
        production::CheckId::ProvisionedIopsHeadroom,
        production::WorkloadKind::ProvisionedInstance,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn iops_policy_rejects_serverless_cluster() -> bool {
    production::workload_matches_check(
        production::CheckId::ProvisionedIopsHeadroom,
        production::WorkloadKind::ServerlessCluster,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn serverless_nonintegral_missing_and_overflowed_prices_are_rejected() -> bool {
    production::monthly_micros_unit_price(1, true).is_none()
        && production::monthly_micros_unit_price(0, true).is_none()
        && production::monthly_micros_unit_price(i128::MAX, true).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn iops_nonintegral_and_missing_prices_are_rejected() -> bool {
    production::monthly_micros_unit_price(30_001, false).is_none()
        && production::monthly_micros_unit_price(0, false).is_none()
}

fn excess_is_exact_when_representable_and_none_on_overflow(
    observed: i128,
    configured: i128,
    _threshold: i128,
) -> bool {
    match production::checked_excess(
        production::CheckId::OversizedServerlessMinimum,
        observed,
        configured,
        production::policy_threshold(production::CheckId::OversizedServerlessMinimum),
    ) {
        Some(excess) => {
            let required = if observed % 8 == 0 {
                observed / 8
            } else {
                observed / 8 + 1
            };
            i128::MIN <= configured - required
                && configured - required <= i128::MAX
                && excess == (configured - required).max(0)
        }
        None => observed < 0 || configured != 16 || observed / 8 > i128::MAX - 1,
    }
}

fn savings_is_exact_when_representable_and_none_on_overflow(units: i128, rate: i128) -> bool {
    match production::checked_savings(units, rate) {
        Some(savings) => {
            i128::MIN <= units * rate && units * rate <= i128::MAX && savings == units * rate
        }
        None => units * rate < i128::MIN || units * rate > i128::MAX,
    }
}
