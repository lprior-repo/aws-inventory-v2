#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
#[path = "../../crates/assessment/src/waste/wec202/flux_core.rs"]
mod wec202_flux_core;

#[cfg_attr(flux, flux::sig(fn() -> Option<i128[2500]>[true]))]
fn memory_product_preserves_exact_scaled_units() -> Option<i128> {
    wec202_flux_core::checked_memory_product(25, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<i128>[false]))]
fn memory_product_rejects_overflow() -> Option<i128> {
    wec202_flux_core::checked_memory_product(i128::MAX, 2)
}

#[cfg_attr(flux, flux::sig(
    fn(
        peak: i128,
        provisioned_memory_gib: i128,
        memory_max_peak_pct: i128,
    ) -> bool{result: result == (
        i128::MIN <= peak * 100 && peak * 100 <= i128::MAX
            && i128::MIN <= memory_max_peak_pct * provisioned_memory_gib
            && memory_max_peak_pct * provisioned_memory_gib <= i128::MAX
            && peak * 100 <= memory_max_peak_pct * provisioned_memory_gib
    )}
))]
fn oversized_memory_validated_signal_matches_cross_multiplication(
    peak: i128,
    provisioned_memory_gib: i128,
    memory_max_peak_pct: i128,
) -> bool {
    wec202_flux_core::memory_signal_ok_for_peak(peak, provisioned_memory_gib, memory_max_peak_pct)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn oversized_memory_exact_and_adjacent_thresholds() -> bool {
    wec202_flux_core::memory_signal_ok_for_peak(25, 100, 25)
        && !wec202_flux_core::memory_signal_ok_for_peak(26, 100, 25)
        && wec202_flux_core::memory_signal_ok_for_peak(24, 100, 25)
}

#[cfg_attr(flux, flux::sig(
    fn(
        peak_pct: i128{0 <= peak_pct && peak_pct <= 100},
        accelerator_max_peak_pct: i128{0 <= accelerator_max_peak_pct && accelerator_max_peak_pct <= 100},
    ) -> bool{result: result == (peak_pct <= accelerator_max_peak_pct)}
))]
fn underused_accelerator_validated_signal_matches_percentage_bound(
    peak_pct: i128,
    accelerator_max_peak_pct: i128,
) -> bool {
    wec202_flux_core::accelerator_signal_ok_for_peak(peak_pct, accelerator_max_peak_pct)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn underused_accelerator_exact_and_adjacent_thresholds() -> bool {
    wec202_flux_core::accelerator_signal_ok_for_peak(10, 10)
        && !wec202_flux_core::accelerator_signal_ok_for_peak(11, 10)
        && wec202_flux_core::accelerator_signal_ok_for_peak(9, 10)
}

#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> bool{v: v == (delta > 0 && delta >= threshold)}))]
fn savings_threshold_requires_positive_inclusive_delta(delta: i128, threshold: i128) -> bool {
    wec202_flux_core::threshold_exceeded(delta, threshold)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn savings_threshold_exact_and_adjacent_boundaries() -> bool {
    wec202_flux_core::threshold_exceeded(1000, 1000)
        && !wec202_flux_core::threshold_exceeded(999, 1000)
        && wec202_flux_core::threshold_exceeded(1001, 1000)
        && !wec202_flux_core::threshold_exceeded(0, 0)
}
