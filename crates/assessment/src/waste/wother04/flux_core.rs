//! Small, pure gates shared by deployed Other classifiers and their Flux contracts.

#[cfg_attr(flux, flux::sig(fn(days: i128) -> bool{v: v == (days >= 30)}))]
pub(crate) fn threshold_met(days: i128) -> bool {
    days >= 30
}

#[cfg_attr(flux, flux::sig(fn(hours: i128, rate: i128) -> bool{v: v == (hours >= 0 && rate >= 0)}))]
pub(crate) fn workspace_rates_admissible(hours: i128, rate: i128) -> bool {
    hours >= 0 && rate >= 0
}

/// Status: 0 missing quantity, 1 missing rate, 2 inadmissible values, 3 proven inputs.
#[cfg_attr(flux, flux::sig(fn(hours: Option<i128>, rate: Option<i128>) -> u8[if hours.is_none() { 0 } else if rate.is_none() { 1 } else if hours.unwrap() < 0 || rate.unwrap() < 0 { 2 } else { 3 }]))]
pub(crate) fn workspace_rate_state(hours: Option<i128>, rate: Option<i128>) -> u8 {
    match (hours, rate) {
        (None, _) => 0,
        (Some(_), None) => 1,
        (Some(hours), Some(rate)) if !workspace_rates_admissible(hours, rate) => 2,
        (Some(_), Some(_)) => 3,
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(left: i128, right: i128) -> Option<i128[left * right]>[
        i128::MIN <= left * right && left * right <= i128::MAX
    ])
)]
pub(crate) fn checked_mul(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

/// Status: 0 missing scope, 1 invalid count, 2 has dependencies, 3 no dependencies.
#[cfg_attr(flux, flux::sig(fn(dependencies: Option<i128>) -> u8[if dependencies.is_none() { 0 } else if dependencies.unwrap() < 0 { 1 } else if dependencies.unwrap() > 0 { 2 } else { 3 }]))]
pub(crate) fn directory_dependency_state(dependencies: Option<i128>) -> u8 {
    match dependencies {
        None => 0,
        Some(count) if count < 0 => 1,
        Some(count) if count > 0 => 2,
        Some(_) => 3,
    }
}

#[cfg_attr(flux, flux::sig(fn(fee_micros_per_directory_month: i128) -> bool{v: v == (fee_micros_per_directory_month >= 0)}))]
pub(crate) fn directory_fee_admissible(fee_micros_per_directory_month: i128) -> bool {
    fee_micros_per_directory_month >= 0
}

#[cfg_attr(flux, flux::sig(fn(days: i128, fee_micros_per_directory_month: i128, dependencies: i128, edition_matches: bool) -> bool{v: v == (days >= 30 && fee_micros_per_directory_month > 0 && dependencies <= 0 && edition_matches)}))]
pub(crate) fn directory_priceable(
    days: i128,
    fee_micros_per_directory_month: i128,
    dependencies: i128,
    edition_matches: bool,
) -> bool {
    days >= 30 && fee_micros_per_directory_month > 0 && dependencies <= 0 && edition_matches
}
