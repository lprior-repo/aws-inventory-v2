#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

#[path = "support/required_parent.rs"]
mod fixture;
use fixture::{Case, TestResult};

#[test]
fn given_flywheels_when_collecting_datasets_then_the_parent_arn_is_bound() -> TestResult {
    fixture::verify(Case {
        service: "comprehend",
        date: "2017-11-27",
        operation: "ListDatasets",
        parent: "ListFlywheels",
        input: "FlywheelArn",
        output: "FlywheelArn",
    })
}
