#[path = "../../crates/assessment/src/waste/ws308/flux_core.rs"]
mod flux_core;

#[cfg_attr(flux, flux::sig(fn() -> u64{v: v == 10}))]
fn ten_day_age_is_exact() -> u64 {
    flux_core::age_days(90, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> u64{v: v == 30}))]
fn thirty_day_age_is_exact() -> u64 {
    flux_core::age_days(70, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v}))]
fn ten_days_is_before_thirty_day_minimum() -> bool {
    flux_core::before_minimum_age(10, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: !v}))]
fn thirty_days_is_not_before_minimum() -> bool {
    flux_core::before_minimum_age(30, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<u64[10000]>))]
fn one_cent_is_ten_thousand_usd_micros() -> Option<u64> {
    flux_core::charge_usd_micros(1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v}))]
fn negative_cur_charge_is_not_convertible() -> bool {
    flux_core::charge_usd_micros(-1).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v}))]
fn overflowing_cur_charge_is_not_convertible() -> bool {
    flux_core::charge_usd_micros(i128::MAX).is_none()
}
