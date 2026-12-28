#![forbid(unsafe_code)]

#[cfg(flux)]
extern crate flux_core;

#[path = "../../crates/assessment/src/waste/wdynamodb02/flux_core.rs"]
mod deployed;
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;

#[flux::sig(fn() -> bool[true])]
pub fn excess_read_accepts_read_units() -> bool {
    deployed::check_dimension_matches(true, true)
}

#[flux::sig(fn() -> bool[false])]
pub fn excess_read_rejects_write_units() -> bool {
    deployed::check_dimension_matches(true, false)
}

#[flux::sig(fn() -> bool[true])]
pub fn excess_write_accepts_write_units() -> bool {
    deployed::check_dimension_matches(false, false)
}

#[flux::sig(fn() -> bool[false])]
pub fn excess_write_rejects_read_units() -> bool {
    deployed::check_dimension_matches(false, true)
}

#[flux::sig(fn(provisioned: i128, consumed: i128, rate: i128) -> Option<i128>)]
pub fn production_monthly_price(provisioned: i128, consumed: i128, rate: i128) -> Option<i128> {
    deployed::checked_monthly_cost(provisioned, consumed, rate)
}

#[flux::sig(fn() -> bool[true])]
pub fn read_price_meets_threshold() -> bool {
    micros::meets_threshold(2, 2)
}

#[flux::sig(fn() -> bool[false])]
pub fn read_price_below_adjacent_threshold() -> bool {
    micros::meets_threshold(2, 3)
}

#[flux::sig(fn() -> bool[true])]
pub fn write_price_meets_threshold() -> bool {
    micros::meets_threshold(2, 2)
}

#[flux::sig(fn() -> bool[false])]
pub fn write_price_below_adjacent_threshold() -> bool {
    micros::meets_threshold(2, 3)
}

#[flux::sig(fn() -> bool[true])]
pub fn negative_rate_rejected_by_production_gate() -> bool {
    !deployed::rate_is_nonnegative(-1)
}

#[flux::sig(fn() -> bool[true])]
pub fn zero_cost_never_crosses_zero_threshold() -> bool {
    !micros::meets_threshold(0, 0)
}
