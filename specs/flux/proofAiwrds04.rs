#[path = "../../crates/assessment/src/waste/wrds04/flux_core.rs"]
mod production;

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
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
fn serverless_exact_monthly_unit_conversion() -> bool {
    production::monthly_micros_unit_price(10_000, true) == Some(744)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn serverless_nonintegral_missing_and_overflowed_prices_are_rejected() -> bool {
    production::monthly_micros_unit_price(1, true).is_none()
        && production::monthly_micros_unit_price(0, true).is_none()
        && production::monthly_micros_unit_price(i128::MAX, true).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn iops_conversion_is_not_hour_scaled() -> bool {
    production::monthly_micros_unit_price(30_000, false) == Some(3)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn serverless_modeled_indexed_price_converts_to_hourly_rate() -> bool {
    production::monthly_micros_unit_price(10_000_000, true) == Some(744_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn iops_modeled_indexed_price_converts_to_monthly_rate() -> bool {
    production::monthly_micros_unit_price(10_000_000, false) == Some(1_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn iops_nonintegral_and_missing_prices_are_rejected() -> bool {
    production::monthly_micros_unit_price(30_001, false).is_none()
        && production::monthly_micros_unit_price(0, false).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn serverless_policy_threshold_and_boundary() -> bool {
    production::checked_excess(4, 8, 2) == Some(0) && production::checked_excess(4, 9, 2) == Some(1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn iops_policy_threshold_and_boundary() -> bool {
    production::checked_excess(4, 8, 2) == Some(0) && production::checked_excess(4, 9, 2) == Some(1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn both_policy_threshold_product_overflow_is_unavailable() -> bool {
    match production::checked_excess(i128::MAX, i128::MAX, 2) {
        None => true,
        Some(_) => false,
    }
}

fn excess_is_exact_when_representable_and_none_on_overflow(
    observed: i128,
    configured: i128,
    threshold: i128,
) -> bool {
    match production::checked_excess(observed, configured, threshold) {
        Some(excess) => {
            i128::MIN <= observed * threshold
                && observed * threshold <= i128::MAX
                && i128::MIN <= configured - observed * threshold
                && configured - observed * threshold <= i128::MAX
                && excess == configured - observed * threshold
        }
        None => {
            observed * threshold < i128::MIN
                || observed * threshold > i128::MAX
                || configured - observed * threshold < i128::MIN
                || configured - observed * threshold > i128::MAX
        }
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
