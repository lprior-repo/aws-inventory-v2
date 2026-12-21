//! Pure production price-unit conversions shared with the RDS Flux proof.

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    scaled_rate: i128, basis_multiplier: i128
) -> Option<i128[scaled_rate * basis_multiplier / 10_000]>[
    i128::MIN <= scaled_rate * basis_multiplier
        && scaled_rate * basis_multiplier <= i128::MAX
        && scaled_rate * basis_multiplier % 10_000 == 0
]))]
pub fn per_instance_rate_micros(scaled_rate: i128, basis_multiplier: i128) -> Option<i128> {
    let per_instance = scaled_rate.checked_mul(basis_multiplier)?;
    if per_instance % 10_000 != 0 {
        return None;
    }
    Some(per_instance / 10_000)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    lookback_hours: i128, basis_multiplier: i128
) -> Option<i128[lookback_hours * 10_000_000_000 * basis_multiplier]>[
    i128::MIN <= lookback_hours * 10_000_000_000
        && lookback_hours * 10_000_000_000 <= i128::MAX
        && i128::MIN <= lookback_hours * 10_000_000_000 * basis_multiplier
        && lookback_hours * 10_000_000_000 * basis_multiplier <= i128::MAX
]))]
pub fn quote_usage_hours_scaled(lookback_hours: i128, basis_multiplier: i128) -> Option<i128> {
    lookback_hours
        .checked_mul(10_000_000_000)?
        .checked_mul(basis_multiplier)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    rate_scaled: i128, usage_hours_scaled: i128, amount_scaled: i128
) -> bool{v: if i128::MIN <= rate_scaled * usage_hours_scaled
    && rate_scaled * usage_hours_scaled <= i128::MAX {
        v == (rate_scaled * usage_hours_scaled % 10_000_000_000 == 0
            && rate_scaled * usage_hours_scaled / 10_000_000_000 == amount_scaled)
    } else { !v }}))]
pub fn quote_amount_matches(
    rate_scaled: i128,
    usage_hours_scaled: i128,
    amount_scaled: i128,
) -> bool {
    rate_scaled
        .checked_mul(usage_hours_scaled)
        .and_then(|value| (value % 10_000_000_000 == 0).then_some(value / 10_000_000_000))
        == Some(amount_scaled)
}
