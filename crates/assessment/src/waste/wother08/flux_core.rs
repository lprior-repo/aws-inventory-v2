//! Pure arithmetic and evidence gates shared by the wother08 policy and its Flux proof root.

#[cfg_attr(
    flux,
    flux::sig(fn(age_days: i128[@age], lookback_days: i128[@lookback]) -> bool[age >= lookback])
)]
pub const fn age_reaches_lookback(age_days: i128, lookback_days: i128) -> bool {
    age_days >= lookback_days
}

#[cfg_attr(
    flux,
    flux::sig(fn(cost_cents: i128[@cost], threshold_cents: i128[@threshold]) -> bool[cost >= threshold && cost > 0])
)]
pub const fn savings_reaches_threshold(cost_cents: i128, threshold_cents: i128) -> bool {
    cost_cents > 0 && cost_cents >= threshold_cents
}

#[cfg_attr(
    flux,
    flux::sig(fn(protected: bool[@is_protected]) -> bool[!is_protected])
)]
pub const fn cleanup_is_allowed(protected: bool) -> bool {
    !protected
}

#[cfg_attr(
    flux,
    flux::sig(fn(amount: i128[@scaled_amount]{0 <= scaled_amount && scaled_amount % 100000000 == 0}) -> i128[scaled_amount / 100000000])
)]
pub const fn scaled_amount_to_cents(amount: i128) -> i128 {
    amount / 100_000_000
}

#[cfg_attr(
    flux,
    flux::sig(fn(amount: i128[@scaled_amount]) -> bool[scaled_amount % 100000000 == 0])
)]
pub const fn scaled_amount_is_exact_cents(amount: i128) -> bool {
    amount % 100_000_000 == 0
}

#[cfg_attr(
    flux,
    flux::sig(fn(end_day: i128[@end_day], end_second: i128[@end_second], assessment_day: i128[@assessment_day], assessment_second: i128[@assessment_second]) -> bool[end_day < assessment_day || (end_day == assessment_day && end_second <= assessment_second)])
)]
pub const fn interval_end_not_after_assessment(
    end_day: i128,
    end_second: i128,
    assessment_day: i128,
    assessment_second: i128,
) -> bool {
    end_day < assessment_day || (end_day == assessment_day && end_second <= assessment_second)
}

