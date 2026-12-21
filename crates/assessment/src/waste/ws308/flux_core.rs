//! Exact GB-month quantity arithmetic shared with the assessment path.

const GIB_BYTES: u64 = 1_u64 << 30;
const SCALED_THIRD_GIB_MONTH: i128 = 1_000_000_000;

/// Price only a policy-matched, current-period GB-month rate in the requested currency.
#[cfg_attr(flux, flux::sig(fn(check_matches: bool, period_matches: bool, unit_is_gb_month: bool, currency_matches: bool) -> bool[v: v == (check_matches && period_matches && unit_is_gb_month && currency_matches)]))]
pub fn rate_is_compatible(
    check_matches: bool,
    period_matches: bool,
    unit_is_gb_month: bool,
    currency_matches: bool,
) -> bool {
    check_matches && period_matches && unit_is_gb_month && currency_matches
}

/// Convert whole GiB and third-month intervals to scaled GB-month units.
/// WS308 bounds all eligible shortfalls to at most 180 days.
#[cfg_attr(flux, flux::sig(fn(object_size_bytes: u64{object_size_bytes % 1073741824 == 0}, days_short: i64{0 < days_short && days_short <= 180 && days_short % 3 == 0}) -> i128[(object_size_bytes / 1073741824) * (days_short / 3) * 1000000000]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg(not(inventory_verus))]
pub fn scaled_exact_gib_thirds(object_size_bytes: u64, days_short: i64) -> i128 {
    i128::from(object_size_bytes / GIB_BYTES) * i128::from(days_short / 3) * SCALED_THIRD_GIB_MONTH
}

/// Return the production quantity when its exact decimal representation fits.
/// GB-month is GiB × days / 30; the decimal scale is 10^10.
#[cfg_attr(flux, flux::sig(fn(object_size_bytes: u64, days_short: i64) -> Option<i128>))]
#[cfg(not(inventory_verus))]
pub fn scaled_gb_month(object_size_bytes: u64, days_short: i64) -> Option<i128> {
    if 0 < days_short
        && days_short <= 180
        && object_size_bytes % GIB_BYTES == 0
        && days_short % 3 == 0
    {
        return Some(scaled_exact_gib_thirds(object_size_bytes, days_short));
    }
    if days_short <= 0 || days_short > 180 {
        return None;
    }
    let days_short_u128 = u128::try_from(days_short).ok()?;
    let numerator = u128::from(object_size_bytes)
        .checked_mul(days_short_u128)?
        .checked_mul(10_u128.pow(10))?;
    let denominator = (1_u128 << 30) * 30;
    if numerator % denominator != 0 {
        return None;
    }
    i128::try_from(numerator / denominator).ok()
}
