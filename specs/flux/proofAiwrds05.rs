#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wrds05/flux_core.rs"]
mod kernel;

// The deployed-policy witnesses, including both stable finding IDs, missing
// evidence, active counterexamples, overflow and recovery, remain in
// specs/verus/proofAiwrds05.rs. These witnesses prove the shared Cargo kernel
// used by the production consumer at its pricing and threshold boundaries.

#[flux::sig(fn() -> kernel::Classification[1, 100])]
pub fn threshold_at_boundary_is_priced() -> kernel::Classification {
    kernel::threshold_classification(100, 100)
}

#[flux::sig(fn() -> kernel::Classification[2, 99])]
pub fn threshold_one_below_is_not_priced() -> kernel::Classification {
    kernel::threshold_classification(99, 100)
}

#[flux::sig(fn() -> kernel::Classification[2, 0])]
pub fn zero_delta_cannot_be_priced() -> kernel::Classification {
    kernel::threshold_classification(0, 0)
}

#[flux::sig(fn() -> Option<i128[1]>[true])]
pub fn scaled_rate_converts_to_micros() -> Option<i128> {
    kernel::monthly_rate_micros(10_000)
}

#[flux::sig(fn() -> Option<i128[25000]>[true])]
pub fn larger_scaled_rate_converts_without_losing_authority() -> Option<i128> {
    kernel::monthly_rate_micros(250_000_000)
}

#[flux::sig(fn() -> Option<i128[0]>[false])]
pub fn negative_scaled_rate_is_unresolved() -> Option<i128> {
    kernel::monthly_rate_micros(-10_000)
}

#[flux::sig(fn() -> Option<i128[0]>[false])]
pub fn fractional_scaled_rate_is_unresolved() -> Option<i128> {
    kernel::monthly_rate_micros(1)
}
