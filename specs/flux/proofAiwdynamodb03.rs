//! Flux checks for the production DynamoDB arithmetic and evidence gates.

#[path = "../../crates/assessment/src/waste/wdynamodb03/flux_core.rs"]
mod decision;

#[flux::sig(fn() -> bool[true])]
pub fn threshold_exact_minimum_is_priced() -> bool {
    decision::threshold_reached(10, 10)
}

#[flux::sig(fn() -> bool[false])]
pub fn positive_amount_below_minimum_is_rejected() -> bool {
    decision::threshold_reached(9, 10)
}

#[flux::sig(fn() -> bool[false])]
pub fn zero_or_negative_amount_is_never_priced() -> bool {
    !decision::threshold_reached(0, 0) && !decision::threshold_reached(-1, -1)
}

#[flux::sig(fn() -> bool[true])]
pub fn premium_shape_accepts_exact_nonnegative_boundary() -> bool {
    decision::premium_shape_valid(1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
}

#[flux::sig(fn() -> bool[false])]
pub fn premium_shape_rejects_negative_capacity_evidence() -> bool {
    !decision::premium_shape_valid(1, 1, -1, 0, 0, 0, 0, 0, 0, 0, 0, 0)
}

#[flux::sig(fn() -> bool[true])]
pub fn billing_shape_accepts_positive_interval_and_scope() -> bool {
    decision::billing_shape_valid(1, 1, 0, 0)
}

#[flux::sig(fn() -> bool[false])]
pub fn billing_shape_rejects_missing_interval() -> bool {
    !decision::billing_shape_valid(0, 1, 0, 0)
}

#[flux::sig(fn() -> bool[true])]
pub fn premium_exact_fixed_month_amount() -> bool {
    decision::monthly_capacity_premium(1, 1) == Some(720)
}

#[flux::sig(fn() -> bool[true])]
pub fn premium_adjacent_excess_amount() -> bool {
    decision::monthly_capacity_premium(2, 1) == Some(1440)
}

#[flux::sig(fn() -> bool[true])]
pub fn premium_rejects_monthly_capacity_overflow() -> bool {
    decision::monthly_capacity_premium(i128::MAX, 1).is_none()
}

#[flux::sig(fn() -> bool[true])]
pub fn provisioned_rate_delta_is_exact() -> bool {
    decision::rate_delta(5, 2) == Some(3)
}

#[flux::sig(fn() -> bool[true])]
pub fn equal_rates_produce_zero_delta() -> bool {
    decision::rate_delta(2, 2) == Some(0)
}

#[flux::sig(fn() -> bool[true])]
pub fn lower_provisioned_rate_has_negative_signed_delta() -> bool {
    decision::rate_delta(2, 5) == Some(-3)
}

#[flux::sig(fn() -> bool[true])]
pub fn comparable_request_cost_is_exact() -> bool {
    decision::billing_interval_cost(3, 4) == Some(12)
}

#[flux::sig(fn() -> bool[true])]
pub fn billing_rejects_interval_product_overflow() -> bool {
    decision::billing_interval_cost(i128::MAX, 2).is_none()
}

#[flux::sig(fn() -> bool[true])]
pub fn billing_exact_interval_projection() -> bool {
    decision::monthly_billing_delta(2, 1) == Some(1440)
}

#[flux::sig(fn() -> bool[true])]
pub fn billing_truncates_fractional_micros_down() -> bool {
    decision::monthly_billing_delta(1, 2) == Some(360)
}

#[flux::sig(fn() -> bool[true])]
pub fn billing_rejects_unrepresentable_monthly_numerator() -> bool {
    decision::monthly_billing_delta(i128::MAX, 1).is_none()
}
