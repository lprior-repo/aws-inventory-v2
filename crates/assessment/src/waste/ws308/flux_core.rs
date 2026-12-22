const GIB_BYTES: u64 = 1_u64 << 30;
const SCALED_THIRD_GIB_MONTH: i128 = 1_000_000_000;
#[cfg_attr(flux, flux::sig(fn(check_matches: bool, period_matches: bool, region_matches: bool, unit_is_gb_month: bool, currency_matches: bool) -> bool{v: v == (check_matches && period_matches && region_matches && unit_is_gb_month && currency_matches)}))]
pub fn rate_is_compatible(
    check_matches: bool,
    period_matches: bool,
    region_matches: bool,
    unit_is_gb_month: bool,
    currency_matches: bool,
) -> bool {
    check_matches && period_matches && region_matches && unit_is_gb_month && currency_matches
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(object_size_bytes: u64{object_size_bytes <= 9223372036854775807 && object_size_bytes % 1073741824 == 0}, days_short: i64{0 < days_short && days_short <= 180 && (days_short % 3 == 0 || (object_size_bytes / 1073741824) % 3 == 0)}) -> i128[(object_size_bytes / 1073741824) * days_short / 3 * 1000000000]))]
#[cfg(flux)]
pub fn scaled_exact_gib_thirds(object_size_bytes: u64, days_short: i64) -> i128 {
    let gib = i128::from(object_size_bytes / GIB_BYTES);
    let days = i128::from(days_short);
    let gib_days = gib * days;
    let thirds = gib_days / 3;
    thirds * SCALED_THIRD_GIB_MONTH
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(object_size_bytes: i128, days_short: i128) -> Option<i128>))]
pub fn scaled_gb_month(object_size_bytes: i128, days_short: i128) -> Option<i128> {
    if object_size_bytes < 0
        || object_size_bytes > 9223372036854775807
        || days_short < 1
        || days_short > 180
    {
        return None;
    }
    let gib_bytes = i128::from(GIB_BYTES);
    if object_size_bytes.checked_rem(gib_bytes)? != 0 {
        return None;
    }
    let gib = object_size_bytes.checked_div(gib_bytes)?;
    if days_short.checked_rem(3)? != 0 && gib.checked_rem(3)? != 0 {
        return None;
    }
    let gib_days = gib.checked_mul(days_short)?;
    gib_days.checked_div(3)?.checked_mul(SCALED_THIRD_GIB_MONTH)
}
