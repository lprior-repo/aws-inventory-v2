//! Small pure kernels used by the production Lambda evidence gates.

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(share: i128) -> bool{valid: valid == (share >= 0 && share <= 10_000)})
)]
pub(super) fn architecture_share_valid(share: i128) -> bool {
    share >= 0 && share <= 10_000
}

#[cfg_attr(
    flux,
    flux::sig(fn(age: i128, threshold: i128, retention: i128) -> bool{eligible: eligible == (age >= threshold && age >= retention)})
)]
pub(super) fn alias_retention_satisfied(age: i128, threshold: i128, retention: i128) -> bool {
    age >= threshold && age >= retention
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128[left * right]>[i128::MIN <= left * right && left * right <= i128::MAX]))]
fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128[left - right]>[i128::MIN <= left - right && left - right <= i128::MAX]))]
fn checked_difference(left: i128, right: i128) -> Option<i128> {
    left.checked_sub(right)
}

/// Convert proven GB-seconds and basis-point share into a micro-USD delta.
/// Any unrepresentable intermediate is explicitly returned as `None`.
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(
        duration: i128{duration >= 0},
        share: i128{share >= 0 && share <= 10_000 && duration * share <= i128::MAX},
        x86: i128{x86 >= 0},
        arm: i128{arm >= 0
            && i128::MIN <= (duration * share) * (x86 - arm)
            && (duration * share) * (x86 - arm) <= i128::MAX}
    ) -> Option<i128[
        if duration * share * (x86 - arm) >= 0 {
            duration * share * (x86 - arm) / 10_000
        } else {
            0 - ((0 - (duration * share * (x86 - arm))) / 10_000)
        }
    ]>[true])
)]
pub(super) fn architecture_delta_micros(
    duration: i128,
    share: i128,
    x86: i128,
    arm: i128,
) -> Option<i128> {
    let partial = checked_product(duration, share)?;
    let spread = checked_difference(x86, arm)?;
    let raw = checked_product(partial, spread)?;
    let micros = if raw >= 0 {
        raw / 10_000
    } else if raw == i128::MIN {
        // (-i128::MIN) is unrepresentable; divide MAX and account for the
        // one-unit magnitude difference without overflowing.
        let quotient = i128::MAX / 10_000;
        let increment = if i128::MAX % 10_000 == 9_999 { 1 } else { 0 };
        -(quotient + increment)
    } else {
        -((-raw) / 10_000)
    };
    Some(micros)
}
