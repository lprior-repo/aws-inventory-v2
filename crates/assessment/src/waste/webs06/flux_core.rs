//! Arithmetic decisions shared by EBS production classification and Flux obligations.

/// Whether the selected check matches its volume class.
#[cfg_attr(
    flux,
    flux::sig(fn(legacy_check: bool, standard: bool, gp3: bool) -> bool[v: v == ((legacy_check && standard) || (!legacy_check && gp3))])
)]
pub(crate) fn check_volume_admissible(legacy_check: bool, standard: bool, gp3: bool) -> bool {
    (legacy_check && standard) || (!legacy_check && gp3)
}

/// Whether the evidence covers at least one hour of observation.
#[cfg_attr(flux, flux::sig(fn(lookback_hours: i128) -> bool[lookback_hours >= 1]))]
pub(crate) fn observation_interval_admissible(lookback_hours: i128) -> bool {
    lookback_hours >= 1
}

/// Positive and inclusive savings threshold, shared by the actual classifier.
#[cfg_attr(
    flux,
    flux::sig(fn(delta: i128, threshold: i128) -> bool[v: v == (delta > 0 && delta >= threshold)])
)]
pub(crate) fn threshold_reached(delta: i128, threshold: i128) -> bool {
    delta > 0 && delta >= threshold
}

/// Signed subtraction retaining the classifier's explicit overflow outcome.
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(left: i128, right: i128) -> Option<i128[left - right]>[i128::MIN <= left - right && left - right <= i128::MAX])
)]
pub(crate) fn checked_rate_gap(left: i128, right: i128) -> Option<i128> {
    left.checked_sub(right)
}

/// Signed multiplication retaining the classifier's explicit overflow outcome.
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(quantity: i128, rate: i128) -> Option<i128[quantity * rate]>[i128::MIN <= quantity * rate && quantity * rate <= i128::MAX])
)]
pub(crate) fn checked_monthly_delta(quantity: i128, rate: i128) -> Option<i128> {
    quantity.checked_mul(rate)
}

/// Ceil `(115 * used + 99) / 100`, retaining checked intermediate overflow.
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(used: i128) -> Option<i128{v: v == (used * 115 + 99) / 100}>[i128::MIN <= used * 115 && used * 115 <= i128::MAX && i128::MIN <= used * 115 + 99 && used * 115 + 99 <= i128::MAX])
)]
pub(crate) fn checked_oversized_target(used: i128) -> Option<i128> {
    let scaled = used.checked_mul(115)?;
    let numerator = scaled.checked_add(99)?;
    Some(numerator / 100)
}

/// Clamp removable capacity at zero, as the oversized check does.
#[cfg_attr(
    flux,
    flux::sig(fn(provisioned: i128{provisioned >= 0}, target: i128{target >= 0}) -> i128{v: v == (if provisioned > target { provisioned - target } else { 0 })})
)]
pub(crate) fn oversized_removable(provisioned: i128, target: i128) -> i128 {
    if provisioned > target {
        provisioned - target
    } else {
        0
    }
}

/// Whether the source rate is available.
#[cfg_attr(flux, flux::sig(fn(present: bool) -> bool[present]))]
pub(crate) fn source_rate_present(present: bool) -> bool {
    present
}

/// Whether the target rate is available.
#[cfg_attr(flux, flux::sig(fn(present: bool) -> bool[present]))]
pub(crate) fn target_rate_present(present: bool) -> bool {
    present
}

/// Nonnegative resolved rate value.
#[cfg_attr(flux, flux::sig(fn(rate: i128) -> bool[rate >= 0]))]
pub(crate) fn rate_admissible(rate: i128) -> bool {
    rate >= 0
}

/// Nonnegative provisioned or observed GiB quantity.
#[cfg_attr(flux, flux::sig(fn(quantity: i128) -> bool[quantity >= 0]))]
pub(crate) fn quantity_admissible(quantity: i128) -> bool {
    quantity >= 0
}

/// Whether guest filesystem evidence is present and complete.
#[cfg_attr(
    flux,
    flux::sig(fn(present: bool, complete: bool) -> bool[v: v == (present && complete)])
)]
pub(crate) fn guest_observation_admissible(present: bool, complete: bool) -> bool {
    present && complete
}
